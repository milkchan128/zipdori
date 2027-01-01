// Drives the real app through WebView2's debugging port. Needs a build: npx tauri build --debug --no-bundle
// Usage: node scripts/e2e.mjs [screenshot folder]
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const exe = process.env.ZIPDORI_EXE ?? path.join(root, "target/debug/zipdori.exe");
const shots = process.argv[2];
const work = fs.mkdtempSync(path.join(os.tmpdir(), "zipdori-e2e-"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const running = new Set();
const open = new Set();
let port = 9400 + Math.floor(Math.random() * 400);

class App {
  static async start(args = [], { theme = "light", settings } = {}) {
    const app = new App();
    app.port = port++;
    // Separate settings and browser profile, so the user's own data is never touched.
    const data = fs.mkdtempSync(path.join(work, "data-"));
    fs.mkdirSync(path.join(data, "zipdori"));
    fs.writeFileSync(path.join(data, "zipdori/settings.json"), JSON.stringify({ language: "ko", autoUpdate: false, ...settings }));
    const env = {
      ...process.env,
      APPDATA: data,
      WEBVIEW2_USER_DATA_FOLDER: path.join(data, "webview"),
      ZIPDORI_DEBUG_PORT: String(app.port),
    };
    app.process = spawn(exe, args, { env, stdio: "ignore" });
    running.add(app.process);
    app.exited = new Promise((r) => app.process.once("exit", () => (running.delete(app.process), r())));
    const began = Date.now();
    while (!app.ws && Date.now() - began < 30000) {
      await sleep(100);
      const pages = await fetch(`http://127.0.0.1:${app.port}/json`).then((r) => r.json()).catch(() => []);
      const page = pages.find((p) => p.type === "page" && p.url.includes("tauri"));
      if (page) app.ws = new WebSocket(page.webSocketDebuggerUrl);
    }
    assert(app.ws, "window did not open");
    await new Promise((r) => (app.ws.onopen = r));
    app.pending = new Map();
    app.errors = [];
    app.id = 0;
    app.ws.onmessage = (m) => {
      const d = JSON.parse(m.data);
      if (d.method === "Runtime.exceptionThrown") app.errors.push(d.params.exceptionDetails.exception?.description);
      app.pending.get(d.id)?.(d);
    };
    open.add(app);
    app.ws.onclose = () => open.delete(app) && app.pending.forEach((f) => f({ result: {} }));
    await app.send("Runtime.enable");
    await app.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
    // The first start of WebView2 is slow on CI machines.
    await app.until(`document.querySelector(".page")?.childElementCount > 0`, "first screen", 30000);
    console.log(`first screen after ${Date.now() - began} ms: ${args[0] ?? "home"}`);
    return app;
  }
  send(method, params = {}) {
    if (this.ws.readyState !== WebSocket.OPEN) return Promise.reject(new Error("window is closed"));
    const id = ++this.id;
    return new Promise((r) => {
      this.pending.set(id, (d) => (this.pending.delete(id), r(d)));
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expression) {
    const { result } = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (result?.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description);
    return result?.result?.value;
  }
  async until(expression, what = expression, ms = 15000) {
    let error;
    for (const end = Date.now() + ms; Date.now() < end; ) {
      // The page or an element may not exist yet, so an exception also means "not ready".
      try {
        if (await this.eval(expression)) return;
        error = undefined;
      } catch (e) {
        error = e;
      }
      await sleep(50);
    }
    throw new Error(`timeout: ${what}\n${await this.eval("document.body?.innerText")}`, { cause: error });
  }
  text(s) {
    return this.until(`document.body.innerText.includes(${JSON.stringify(s)})`, s);
  }
  click(label) {
    return this.eval(`(() => { const b = [...document.querySelectorAll("button, [role=radiogroup] label")].filter(x => x.innerText.trim() === ${JSON.stringify(label)} || x.getAttribute("aria-label") === ${JSON.stringify(label)}).pop(); if (!b) throw new Error("no button ${label}"); b.click(); })()`);
  }
  type(selector, value) {
    return this.eval(`(() => { const i = document.querySelector(${JSON.stringify(selector)}); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  }
  async mouse(selector, clicks = 1) {
    await this.until(`!!document.querySelector(${JSON.stringify(selector)})`, selector);
    const p = await this.eval(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return { x: r.x + 40, y: r.y + r.height / 2 }; })()`);
    for (let n = 1; n <= clicks; n++)
      for (const type of ["mousePressed", "mouseReleased"]) await this.send("Input.dispatchMouseEvent", { type, ...p, button: "left", clickCount: n });
  }
  async shot(name) {
    if (!shots) return;
    await sleep(350);
    // Twice the size, because the Store needs at least 1366x768.
    const [width, height] = await this.eval("[innerWidth, innerHeight]");
    const clip = { x: 0, y: 0, width, height, scale: 2 };
    const { result } = await this.send("Page.captureScreenshot", { format: "png", clip });
    fs.mkdirSync(shots, { recursive: true });
    fs.writeFileSync(path.join(shots, `${name}.png`), Buffer.from(result.data, "base64"));
  }
  async close() {
    assert.deepEqual(this.errors, []);
    await this.eval(`window.__TAURI_INTERNALS__.invoke("plugin:window|close", { label: "main" })`).catch(() => {});
    await Promise.race([this.exited, sleep(5000).then(() => { throw new Error("did not exit"); })]);
  }
}

const seen = { askedDefaultApp: true };
const dir = (name) => {
  const d = path.join(work, name);
  fs.mkdirSync(d, { recursive: true });
  return d;
};
const run = (...args) => spawnSync(exe, args, { env: { ...process.env, APPDATA: dir("quiet") }, timeout: 20000 });
const zd = (...args) => {
  const r = spawnSync(path.join(root, "target/debug/examples/zd.exe"), args, { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
};

function sample(where) {
  const d = path.join(where, "여행 사진");
  fs.mkdirSync(path.join(d, "제주도"), { recursive: true });
  for (let i = 1; i <= 24; i++) fs.writeFileSync(path.join(d, `사진 ${i}.jpg`), Buffer.alloc(i * 41000, i));
  fs.writeFileSync(path.join(d, "제주도/일정표.txt"), "첫째 날");
  fs.writeFileSync(path.join(d, "실행.exe"), "MZ");
  return d;
}

const tests = {
  async "quiet jobs show no window"() {
    const d = dir("quiet-job");
    const src = sample(d);
    assert.equal(run("compress", src).status, 0);
    assert(fs.existsSync(path.join(d, "여행 사진.zip")));
    assert.equal(run("extract-folder", path.join(d, "여행 사진.zip")).status, 0);
    assert(fs.existsSync(path.join(d, "여행 사진 (2)/여행 사진/제주도/일정표.txt")));
  },
  async "home and settings"() {
    const app = await App.start([], { settings: { recent: ["C:\\Users\\me\\Downloads\\여행 사진.zip", "D:\\자료\\보고서 모음.7z"] } });
    await app.text("파일이나 폴더를 여기에 놓으세요");
    await app.shot("home");
    await app.click("괜찮아요");
    await app.until(`!document.body.innerText.includes("집도리로 열까요")`);
    await app.click("설정");
    await app.text("파일을 더블클릭하면");
    await app.shot("settings");
    await app.click("바로 풀기");
    await app.until(`window.__TAURI_INTERNALS__.invoke("startup").then(s => s.settings.extractOnOpen)`);
    await app.close();
  },
  async "browse, search, extract, open"() {
    const d = dir("browse");
    const zip = path.join(d, "여행 사진.zip");
    zd("a", zip, "-", sample(dir("browse-src")));
    const app = await App.start(["open", zip], { settings: seen });
    await app.text("여행 사진.zip");
    await app.mouse(".row", 2);
    await app.text("사진 10.jpg");
    assert.deepEqual(await app.eval(`[...document.querySelectorAll(".row .name .ellipsis:not(small)")].slice(0, 4).map(x => x.innerText)`), ["제주도", "사진 1.jpg", "사진 2.jpg", "사진 3.jpg"]);
    await app.mouse(".row:nth-child(3)");
    await app.text("선택한 1개 풀기");
    await app.shot("browse");
    await app.click("선택한 1개 풀기");
    await app.text("압축을 풀었어요");
    await app.shot("toast");
    assert.equal(fs.statSync(path.join(d, "사진 2.jpg")).size, 82000);
    // Same file again: the conflict question appears.
    await app.click("선택한 1개 풀기");
    await app.text("같은 이름의 파일이 있어요");
    await app.shot("conflict");
    await app.click("둘 다 보관");
    await app.until(`!document.querySelector("dialog")`, "dialog closes");
    assert(fs.existsSync(path.join(d, "사진 2 (2).jpg")));
    await app.type(".search input", "일정");
    await app.text("일정표.txt");
    await app.type(".search input", "실행");
    await app.until(`document.querySelector(".row .name").innerText.includes("실행.exe")`);
    await app.mouse(".row", 2);
    await app.text("이 파일을 실행할까요?");
    await app.shot("run-warning");
    await app.click("취소");
    await app.type(".search input", "");
    await app.text("모두 풀기");
    await app.click("모두 풀기");
    await app.until(`!document.querySelector("dialog")`);
    for (let i = 0; i < 50 && !fs.existsSync(path.join(d, "여행 사진/제주도/일정표.txt")); i++) await sleep(50);
    assert(fs.existsSync(path.join(d, "여행 사진/제주도/일정표.txt")));
    await app.close();
  },
  async "password in browse"() {
    const d = dir("password");
    const seven = path.join(d, "비밀.7z");
    zd("a", seven, "열쇠", sample(dir("password-src")));
    const app = await App.start(["open", seven], { settings: seen, theme: "dark" });
    await app.text("암호를 입력하세요");
    await app.type("dialog input", "틀림");
    await app.click("잠금 풀기");
    await app.text("암호가 맞지 않아요");
    await app.shot("password-dark");
    await app.type("dialog input", "열쇠");
    await app.click("잠금 풀기");
    await app.until(`!!document.querySelector(".row")`);
    await app.shot("browse-dark");
    await app.close();
  },
  async "zip password asked by a job"() {
    const d = dir("job-password");
    const zip = path.join(d, "잠김.zip");
    zd("a", zip, "pw", sample(dir("job-password-src")));
    const app = await App.start(["extract-here", zip], { settings: seen });
    await app.text("암호를 입력하세요");
    await app.shot("job-password");
    await app.type("input", "pw");
    await app.click("잠금 풀기");
    await app.exited;
    assert(fs.existsSync(path.join(d, "여행 사진/제주도/일정표.txt")));
  },
  async "compress window"() {
    const d = dir("compress");
    const src = sample(d);
    const app = await App.start(["compress-options", src], { settings: seen });
    await app.until(`document.querySelector("#name")?.value === "여행 사진"`);
    await app.type("#password", "한글");
    await app.text("한글 암호를 쓰려면 7Z를 고르세요");
    await app.shot("compress");
    await app.click("7Z");
    await app.text("파일 이름까지 함께 숨겨요");
    await app.click("압축하기");
    await app.exited;
    assert(fs.existsSync(path.join(d, "여행 사진.7z")));
  },
  async "progress, done, cancel on close"() {
    const d = dir("progress");
    const src = dir("progress/큰 폴더");
    // Hard links make a big job without filling the disk.
    fs.writeFileSync(path.join(src, "영상 0.bin"), crypto.randomBytes(64 << 20));
    for (let i = 1; i < 40; i++) fs.linkSync(path.join(src, "영상 0.bin"), path.join(src, `영상 ${i}.bin`));
    const app = await App.start(["compress", src], { settings: seen });
    await app.text("압축하는 중");
    await app.until(`parseInt(document.querySelector(".percent")?.innerText) >= 15`, "progress");
    await app.shot("progress");
    await app.close();
    assert(!fs.existsSync(path.join(d, "큰 폴더.zip")), "partial archive must be removed");
    const bad = path.join(d, "깨진 파일.zip");
    fs.writeFileSync(bad, "nope");
    const zip = path.join(d, "정상.zip");
    zd("a", zip, "-", sample(dir("progress-src")));
    const queue = await App.start(["extract-here", bad, zip], { settings: seen, theme: "dark" });
    await queue.text("일부를 끝내지 못했어요");
    await queue.shot("queue-dark");
    await queue.close();
  },
  async "drop animation"() {
    const app = await App.start([], { settings: seen, theme: "dark" });
    await app.text("파일이나 폴더를 여기에 놓으세요");
    await app.eval(`window.__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "tauri://drag-enter", payload: { paths: [], position: { x: 1, y: 1 } } })`);
    await app.text("놓으면 바로 시작해요");
    await app.shot("drop-dark");
    await app.close();
  },
};

const only = process.env.ONLY;
const names = Object.keys(tests).filter((n) => !only || n.includes(only));
const limit = (n) =>
  sleep(90000).then(async () => {
    const texts = await Promise.all([...open].map((a) => a.eval("document.body.innerText").catch(() => "")));
    throw new Error(`${n} took too long. Open windows:\n${texts.join("\n---\n")}`);
  });
const runAll = (list) => Promise.allSettled(list.map((n) => Promise.race([tests[n](), limit(n)])));
// Independent windows, so they can run side by side. The big compress job runs alone, because it takes every CPU core.
const heavy = names.filter((n) => n.startsWith("progress"));
const order = [...names.filter((n) => !heavy.includes(n)), ...heavy];
const results = [...(await runAll(order.slice(0, order.length - heavy.length))), ...(await runAll(heavy))];
results.forEach((r, i) => console.log(r.status === "fulfilled" ? "ok  " : "FAIL", order[i], r.reason?.stack ?? "", r.reason?.cause ?? ""));
running.forEach((p) => p.kill());
await sleep(1000);
try {
  fs.rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
} catch {
  console.log("left behind:", work);
}
process.exit(results.some((r) => r.status === "rejected") ? 1 : 0);

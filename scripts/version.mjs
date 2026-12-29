// node scripts/version.mjs set 1.2.3     writes the version everywhere
// node scripts/version.mjs check v1.2.3  fails when any file disagrees
import fs from "node:fs";

const [mode, input = ""] = process.argv.slice(2);
const version = input.replace(/^v/, "");
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`not a version: ${input}`);

const cargo = /(\[workspace\.package\]\r?\nversion = ")([^"]+)/;
const read = (f) => fs.readFileSync(f, "utf8");
const pkg = JSON.parse(read("package.json"));
const lock = JSON.parse(read("package-lock.json"));

if (mode === "set") {
  pkg.version = lock.version = lock.packages[""].version = version;
  fs.writeFileSync("package.json", JSON.stringify(pkg, null, 2) + "\n");
  fs.writeFileSync("package-lock.json", JSON.stringify(lock, null, 2) + "\n");
  fs.writeFileSync("Cargo.toml", read("Cargo.toml").replace(cargo, `$1${version}`));
  console.log("Run `cargo check` to update Cargo.lock.");
} else {
  const found = { "package.json": pkg.version, "package-lock.json": lock.version, "Cargo.toml": read("Cargo.toml").match(cargo)?.[2] };
  const wrong = Object.entries(found).filter(([, v]) => v !== version);
  if (wrong.length) throw new Error(`expected ${version}: ${JSON.stringify(Object.fromEntries(wrong))}`);
}

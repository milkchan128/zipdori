// Copies the installer to release/ under an ASCII name and writes latest.json for the updater.
import fs from "node:fs";
import path from "node:path";

const { version } = JSON.parse(fs.readFileSync("package.json", "utf8"));
const dir = "target/release/bundle/nsis";
const built = fs.readdirSync(dir).find((f) => f.endsWith(`_${version}_x64-setup.exe`));
if (!built) throw new Error(`installer for ${version} not found`);

const name = `Zipdori_${version}_x64-setup.exe`;
fs.mkdirSync("release", { recursive: true });
fs.copyFileSync(path.join(dir, built), path.join("release", name));
const latest = {
  version,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature: fs.readFileSync(path.join(dir, `${built}.sig`), "utf8"),
      url: `https://github.com/milkchan128/zipdori/releases/download/v${version}/${name}`,
    },
  },
};
fs.writeFileSync("release/latest.json", JSON.stringify(latest, null, 2));

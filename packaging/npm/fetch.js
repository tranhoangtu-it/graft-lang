// Downloads the compiler of this version from the GitHub release, checks it against the
// SHA256SUMS of that release, and unpacks it into `vendor/`.
//
// GRAFT_BASE_URL names another address or a folder with the files, for mirrors and tests.
"use strict";

const { createHash } = require("node:crypto");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const { version } = require("./package.json");

const windows = process.platform === "win32";
const vendor = path.join(__dirname, "vendor");
const exe = path.join(vendor, "graft", windows ? "graft.exe" : "graft");
const archive = windows ? "graft-windows-x86_64.zip" : "graft-linux-x86_64.tar.gz";

async function read(file) {
  const base =
    process.env.GRAFT_BASE_URL ||
    `https://github.com/tranhoangtu-it/graft-lang/releases/download/v${version}`;
  if (!/^https?:/.test(base)) return fs.readFileSync(path.join(base, file));
  const answer = await fetch(`${base.replace(/\/+$/, "")}/${file}`);
  if (!answer.ok) throw new Error(`${answer.url}: ${answer.status} ${answer.statusText}`);
  return Buffer.from(await answer.arrayBuffer());
}

async function install() {
  const [bytes, sums] = [await read(archive), (await read("SHA256SUMS")).toString("utf8")];
  const line = sums.split("\n").map((l) => l.trim().split(/\s+/))
    .find(([, name]) => name && name.replace(/^\*/, "") === archive);
  if (!line) throw new Error(`SHA256SUMS has no line for ${archive}`);
  const got = createHash("sha256").update(bytes).digest("hex");
  if (got !== line[0].toLowerCase()) {
    throw new Error(`the checksum of ${archive} is ${got}, SHA256SUMS says ${line[0]}`);
  }
  fs.mkdirSync(vendor, { recursive: true });
  const saved = path.join(vendor, archive);
  fs.writeFileSync(saved, bytes);
  // The tar that comes with Windows reads zip files, the one of Git for Windows does not.
  const tar = windows ? path.join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
  execFileSync(tar, ["-xf", archive], { cwd: vendor, stdio: "inherit" });
  fs.rmSync(saved);
  if (!windows) fs.chmodSync(exe, 0o755);
}

module.exports = { exe, install };

if (require.main === module) {
  install().catch((error) => {
    console.error(`graft-lang: ${error.message}`);
    process.exit(1);
  });
}

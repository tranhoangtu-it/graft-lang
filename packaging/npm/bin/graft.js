#!/usr/bin/env node
// Runs the compiler that was downloaded at installation, or downloads it now where
// installation scripts are switched off.
"use strict";

const { spawnSync } = require("node:child_process");
const { existsSync } = require("node:fs");

const { exe, install } = require("../fetch.js");

async function main() {
  if (!existsSync(exe)) await install();
  const done = spawnSync(exe, process.argv.slice(2), { stdio: "inherit" });
  if (done.error) throw done.error;
  process.exit(done.status === null ? 1 : done.status);
}

main().catch((error) => {
  console.error(`graft-lang: ${error.message}`);
  process.exit(1);
});

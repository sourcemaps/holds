#!/usr/bin/env node
"use strict";
// Starts the program for this system. Everything else is in there. `cargo-holds.js` does the same with the other one.
const { spawn } = require("node:child_process"), fs = require("node:fs"), path = require("node:path");

const system = `${process.platform}-${process.arch}`, program = path.join(__dirname, "..", system, path.basename(__filename, ".js"));
if (!fs.existsSync(program)) {
  console.error(`holds: there's no version for ${system} yet, only for linux-x64.`);
  process.exit(3);
}
const child = spawn(program, process.argv.slice(2), { stdio: "inherit" });
child.on("error", (why) => {
  console.error(`holds: can't start: ${why.message}`);
  process.exit(3);
});
for (const one of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(one, () => child.kill(one));
child.on("exit", (number, signal) => process.exit(signal ? 3 : number));

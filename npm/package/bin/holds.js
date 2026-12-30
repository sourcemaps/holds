#!/usr/bin/env node
"use strict";
// Starts the program for this system, and turns its answers (one JSON object per line) into text for people.
const { spawn, spawnSync } = require("node:child_process"), fs = require("node:fs"), path = require("node:path");

const HELP = `holds ${require("../package.json").version}: checks the \`holds:\` comments in your code. Experimental, for Rust on Linux.

  holds check FILE...          check files, and show what's wrong
  holds check --all FILE...    also show each function and what it uses
  holds check --json FILE...   one JSON object per line, for editors and agents
  holds serve PROJECT          stay in memory and answer on standard input and output

In your code:
  // holds: uses nothing                 the function below touches nothing outside of itself
  // holds: uses files, clock            it may use these and nothing else
  // holds: gives 1..=12                 what it returns
  month: u8 /* holds: 1..=12 */          which values may come in

It ends with 0 if everything holds, 1 if something is wrong, 2 if something is open, 3 if it can't check.`;
const USES = {
  prints: "prints", files: "uses files", network: "uses the network", clock: "asks for the time", random: "uses random numbers", environment: "reads environment variables", folder: "asks for the current folder", waits: "waits",
  programs: "starts programs", arguments: "reads the program's arguments", user: "asks who the user is", threads: "starts threads", computer: "asks about the computer", terminal: "uses the terminal", keyboard: "reads the keyboard",
  process: "changes something for the whole process", exit: "ends the program", open: "works with something that somebody else has opened",
};

const args = process.argv.slice(2), flags = new Set(args.filter((one) => /^--(all|json|help|version)$/.test(one))), rest = args.filter((one) => !flags.has(one));
if (flags.has("--version") || rest[0] === "version") { console.log(require("../package.json").version); process.exit(0); }
if (flags.has("--help") || rest.length === 0 || ["help", "-h"].includes(rest[0])) { console.log(HELP); process.exit(rest.length || flags.has("--help") ? 0 : 3); }

const system = `${process.platform}-${process.arch}`, program = path.join(__dirname, "..", system, "holds");
if (!fs.existsSync(program)) { console.error(`holds: there's no version for ${system} yet, only for linux-x64.`); process.exit(3); }
if (rest[0] !== "check" || flags.has("--json")) {
  const child = spawn(program, rest, { stdio: "inherit" });
  child.on("error", (why) => { console.error(`holds: can't start: ${why.message}`); process.exit(3); });
  for (const one of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(one, () => child.kill(one));
  child.on("exit", (number, signal) => process.exit(signal ? 3 : number));
} else {
  if (rest.length < 2) { console.error("holds: which files? For example: holds check src/lib.rs"); process.exit(3); }
  const run = spawnSync(program, rest, { stdio: ["ignore", "pipe", "inherit"], encoding: "utf8", maxBuffer: 1 << 30 });
  if (run.error) { console.error(`holds: can't start: ${run.error.message}`); process.exit(3); }
  process.exitCode = show(run.stdout, run.status ?? 3);
}

function show(text, number) {
  const colors = process.stdout.isTTY && !process.env.NO_COLOR, paint = (code, one) => (colors ? `\x1b[${code}m${one}\x1b[0m` : one);
  const marks = { fine: paint(32, "ok     "), wrong: paint(31, "WRONG  "), open: paint(33, "open   "), info: paint(2, "       ") };
  const files = new Map(), count = { fine: 0, wrong: 0, open: 0 };
  const add = (file, line, kind, what) => { if (!files.has(file)) files.set(file, []); files.get(file).push([line, kind, what]); if (kind in count) count[kind]++; };
  const uses = (needs) => needs.map((one) => USES[one] || `uses ${one}`).join(", ");
  for (const line of text.split("\n").filter(Boolean)) {
    let one;
    try { one = JSON.parse(line); } catch { add("", 0, "wrong", `can't read this answer: ${line}`); number = 3; continue; }
    const at = (what) => (what === "whatever it gets" ? "always" : `for example with ${what}`), name = one.function;
    if (name == null) {
      if (one.note) add(one.file, one.line || 0, "info", one.note);
      else if (one.verdict === "ok") add(one.file, one.line || 0, "fine", `${one.name ? one.name + " " : ""}${one.what}`);
      else add(one.file, one.line || 0, one.verdict === "unsure" ? "open" : "wrong", one.error || `${one.name || ""} ${one.what}`.trim());
      continue;
    }
    if (one.promise === "kept") add(one.file, one.first, "fine", `${name} keeps its promise`);
    if (one.promise === "broken") add(one.file, one.first, "wrong", `${name} breaks its promise${one.needs.length ? `: it ${uses(one.needs)}` : ""}`);
    if (one.promise === "open") add(one.file, one.first, "open", `${name}: nobody can say whether it keeps its promise: ${one.open || one.why || ""}`);
    for (const each of one.types || []) {
      if (each.verdict === "ok") add(one.file, each.line, "fine", `${name} ${each.what}`);
      if (each.verdict === "mistake") add(one.file, each.line, "wrong", `${name} ${each.what}: that doesn't fit, ${at(each.at)}`);
      if (each.verdict === "unsure") add(one.file, each.line, "open", `${name} ${each.what}: not proved, ${each.why}`);
    }
    if (flags.has("--all")) add(one.file, one.first, "info", `${name}: ${one.needs.length ? uses(one.needs) : one.open ? "nothing else that's known" : "uses nothing"}${one.open ? `, and it's open: ${one.open}` : ""}`);
  }
  const shown = (kind) => flags.has("--all") || kind !== "fine";
  for (const [file, all] of files) {
    const some = all.filter((one) => shown(one[1])).sort((a, b) => a[0] - b[0]);
    if (some.length) console.log(paint(1, file || "holds"));
    for (const [line, kind, what] of some) console.log(`  ${marks[kind]}${line ? `line ${line}: ` : ""}${what}`);
    if (some.length) console.log("");
  }
  const total = count.fine + count.wrong + count.open;
  if (total) console.log(`${total} ${total === 1 ? "thing" : "things"} checked: ${count.fine} ok, ${count.wrong} wrong, ${count.open} open`);
  else if (number === 0) console.log("No `holds:` comments in these files. `holds --help` shows how to write one, and --all what each function uses.");
  return number;
}

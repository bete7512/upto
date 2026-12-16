// Build the recorder (the `upto` program) and put it where Tauri looks for
// programs to bundle, under the name it expects: upto-<target triple>.
//   node scripts/build-recorder.mjs [--debug]
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";

const run = (cmd, args, stdio) => {
  const r = spawnSync(cmd, args, { stdio, encoding: "utf8" });
  if (r.status !== 0) process.exit(r.status ?? 1);
  return r.stdout;
};

const host = run("rustc", ["-vV"], "pipe").match(/^host: (.+)$/m)[1];
// Set by `tauri build`, and different from the host when cross-compiling.
const target = process.env.TAURI_ENV_TARGET_TRIPLE || host;
const debug = process.argv.includes("--debug");

const args = ["build", "-p", "upto-recorder"];
if (!debug) args.push("--release");
if (target !== host) args.push("--target", target);
run("cargo", args, "inherit");

const exe = target.includes("windows") ? ".exe" : "";
const dir = ["target", target !== host && target, debug ? "debug" : "release"].filter(Boolean).join("/");
mkdirSync("src-tauri/binaries", { recursive: true });
copyFileSync(`${dir}/upto${exe}`, `src-tauri/binaries/upto-${target}${exe}`);

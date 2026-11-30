#!/usr/bin/env node
"use strict";

const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFileSync } = require("node:child_process");

function setup() {
  const args = process.argv.slice(2);
  if (args.length > 1 || (args.length && args[0] !== "setup")) {
    throw new Error("Usage: relic-setup [setup]");
  }
  if (process.platform !== "win32" || process.arch !== "x64") {
    throw new Error("This Relic build supports Windows x64.");
  }
  const root = path.join(__dirname, "..");
  const exe = path.join(__dirname, "relic-opener.exe");
  if (!fs.existsSync(exe)) throw new Error("The prebuilt Windows host is missing from this installer.");
  const powershell = path.join(process.env.SystemRoot, "System32", "WindowsPowerShell", "v1.0", "powershell.exe");
  execFileSync(powershell, ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
    "-File", path.join(root, "host", "install-windows.ps1"), "-Executable", exe], { stdio: "inherit" });
  for (const dir of [process.env.CLAUDE_CONFIG_DIR || path.join(os.homedir(), ".claude"), path.join(os.homedir(), ".agents")]) {
    const target = path.join(dir, "skills", "relic");
    fs.mkdirSync(target, { recursive: true });
    fs.cpSync(path.join(root, "skills", "relic"), target, { recursive: true });
    console.log("Installed skill at " + target);
  }
  console.log("Relic is ready. Open a .relic file, or use /relic in Claude Code or $relic in Codex.");
}

try { setup(); } catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}

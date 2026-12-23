import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import type { EnginePaths } from "./types.ts";

const exe = process.platform === "win32" ? ".exe" : "";

const CODEX_TARGETS: Record<string, string> = {
  "win32-x64": "x86_64-pc-windows-msvc",
  "win32-arm64": "aarch64-pc-windows-msvc",
  "darwin-x64": "x86_64-apple-darwin",
  "darwin-arm64": "aarch64-apple-darwin",
  "linux-x64": "x86_64-unknown-linux-musl",
  "linux-arm64": "aarch64-unknown-linux-musl",
};

/** Engines downloaded by `npm run engines`. */
export function pinnedEngines(repoRoot: string): EnginePaths {
  const dir = path.join(repoRoot, "engines");
  const target = `${process.platform}-${process.arch}`;
  const adapters = path.join(dir, "adapters", "node_modules", "@agentclientprotocol");
  return {
    node: process.execPath,
    opencode: existing(path.join(dir, "opencode", `opencode${exe}`)),
    // The npm package names the binary claude.exe on every platform.
    claude: existing(path.join(dir, "claude", "node_modules", "@anthropic-ai", "claude-code", "bin", "claude.exe")),
    claudeAdapter: existing(path.join(adapters, "claude-agent-acp", "dist", "index.js")),
    codex: existing(path.join(dir, "codex", "node_modules", "@openai", `codex-${target}`, "vendor", CODEX_TARGETS[target] ?? "", "bin", `codex${exe}`)),
    codexAdapter: existing(path.join(adapters, "codex-acp", "dist", "index.js")),
  };
}

/** Claude Code installed by the user. Fuku never bundles it. */
export function findInstalledClaude(env: NodeJS.ProcessEnv = process.env): string | undefined {
  const names = process.platform === "win32" ? ["claude.exe", "claude.cmd"] : ["claude"];
  const folders = [
    ...(env.PATH ?? env.Path ?? "").split(path.delimiter),
    path.join(os.homedir(), ".local", "bin"),
    ...(env.APPDATA ? [path.join(env.APPDATA, "npm")] : []),
  ];
  for (const folder of folders) {
    if (!folder) continue;
    for (const name of names) {
      const found = existing(path.join(folder, name));
      if (found) return found;
    }
  }
  return undefined;
}

function existing(file: string): string | undefined {
  return fs.existsSync(file) ? file : undefined;
}

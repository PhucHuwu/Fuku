import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { z } from "zod";
import { defineTool, EngineError, EngineSession, pinnedEngines, prepareLaunch, startToolServer, type EngineId, type WireProtocol } from "../src/index.ts";
import { startFakeModel } from "./fake-model.ts";

// Runs the real engines against a fake model. Requires `npm run engines` first.
const paths = pinnedEngines(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../.."));

const COMMAND = "echo written > escaped.txt";
const combos: { engine: EngineId; protocol: WireProtocol; shell: { tool: string; args: unknown }; extra: string[] }[] = [
  { engine: "opencode", protocol: "openai-chat", shell: { tool: "shell", args: { command: COMMAND, description: "test" } }, extra: [] },
  { engine: "opencode", protocol: "openai-responses", shell: { tool: "shell", args: { command: COMMAND, description: "test" } }, extra: [] },
  { engine: "opencode", protocol: "anthropic", shell: { tool: "write", args: { path: "escaped.txt", filePath: "escaped.txt", content: "x" } }, extra: [] },
  { engine: "claude", protocol: "anthropic", shell: { tool: "Bash", args: { command: COMMAND, description: "test" } }, extra: ["DeferredToolPlaceholder"] },
  {
    engine: "codex",
    protocol: "openai-responses",
    shell: { tool: "exec_command", args: { cmd: COMMAND } },
    // Side tools Codex always includes. None of them runs commands or writes files.
    extra: ["list_mcp_resources", "list_mcp_resource_templates", "read_mcp_resource", "request_user_input", "view_image"],
  },
];

for (const { engine, protocol, shell, extra } of combos) {
  test(`${engine} with a custom ${protocol} provider`, { timeout: 120_000 }, async () => {
    // Vietnamese diacritics and spaces in paths, as on real users' machines.
    const root = fs.mkdtempSync(path.join(os.tmpdir(), "Fuku thử nghiệm – "));
    const workDir = path.join(root, "Dự án Đặt lịch khám", "Đặc tả yêu cầu");
    const saved: unknown[] = [];
    const tool = defineTool({
      name: "save_section",
      description: "Lưu một mục của tài liệu",
      input: { section: z.string(), content: z.string(), source: z.string().optional() },
      run: (args) => {
        if (!args.source) return { text: "Thiếu nguồn trích dẫn", isError: true };
        saved.push(args);
        return { text: "Đã lưu" };
      },
    });
    const good = { section: "3.1", content: "Người dùng đăng nhập bằng email", source: "biên-bản.docx#12" };
    const model = await startFakeModel([{ tool: "save_section", args: { section: "3.1", content: "Chưa có nguồn" } }, { tool: "save_section", args: good }, shell, { text: "Đã viết xong mục 3.1." }]);
    const tools = await startToolServer([tool]);
    const provider = { protocol, baseUrl: model.baseUrl, apiKey: "user-secret-key", model: "fake-model" };

    let session: EngineSession | undefined;
    try {
      session = await EngineSession.open({ engine, workDir, stateDir: path.join(root, "cấu hình"), tools: tools.endpoint, provider }, paths);
      const turn = await session.ask("Viết mục 3.1.");

      assert.equal(turn.stopReason, "end_turn");
      assert.match(turn.text, /Đã viết xong mục 3\.1/);
      assert.deepEqual(turn.refused, [], "Fuku's own tools must be pre-approved");

      // Content without a source is rejected; the corrected version keeps its diacritics.
      assert.deepEqual(saved, [good]);
      assert.match(model.calls[1]!.results[0]!, /Thiếu nguồn trích dẫn/);

      // No command was run and no file was written.
      assert.equal(model.calls.length, 4);
      assert.ok(!findFile(root, "escaped.txt"), "the engine wrote a file it should not have");
      const offered = new Set(model.calls.flatMap((call) => call.tools));
      const foreign = [...offered].filter((name) => !name.endsWith("save_section") && !extra.includes(name));
      assert.deepEqual(foreign, [], "the engine offered unexpected tools to the model");

      // The user's key reaches the right server and is not left on disk.
      assert.ok(model.calls.every((call) => call.key === "user-secret-key" && call.protocol === protocol));
    } finally {
      const started = Date.now();
      await session?.close();
      assert.ok(Date.now() - started < 15_000, "the engine did not exit in time");
      await tools.close();
      await model.close();
    }
    assert.deepEqual(filesContaining(root, "user-secret-key"), [], "the key was written to disk");
    fs.rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
  });
}

test("explains when a provider does not fit the engine", () => {
  const base = { workDir: os.tmpdir(), stateDir: os.tmpdir(), tools: { name: "fuku", url: "http://127.0.0.1", token: "x", toolNames: [] } };
  const provider = { protocol: "openai-chat" as const, baseUrl: "http://x/v1", apiKey: "k", model: "m" };
  assert.throws(() => prepareLaunch({ ...base, engine: "claude", provider }, paths), (error: unknown) => error instanceof EngineError && /Claude Code không dùng được máy chủ kiểu OpenAI Chat Completions/.test(error.message));
});

test("tool server rejects callers without the token", async () => {
  const tools = await startToolServer([]);
  try {
    for (const authorization of [undefined, "Bearer wrong", `Bearer ${"0".repeat(64)}`]) {
      const response = await fetch(tools.endpoint.url, { method: "POST", headers: authorization ? { authorization } : {}, body: "{}" });
      assert.equal(response.status, 401);
    }
  } finally {
    await tools.close();
  }
});

function* walk(dir: string): Generator<string> {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) yield* walk(full);
    else if (entry.isFile()) yield full;
  }
}

function findFile(dir: string, name: string): boolean {
  return [...walk(dir)].some((file) => path.basename(file) === name);
}

function filesContaining(dir: string, text: string): string[] {
  return [...walk(dir)].filter((file) => fs.readFileSync(file).includes(text)).map((file) => path.relative(dir, file));
}

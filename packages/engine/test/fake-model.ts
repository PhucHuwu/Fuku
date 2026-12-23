import http from "node:http";
import type { AddressInfo } from "node:net";
import zlib from "node:zlib";
import type { WireProtocol } from "../src/index.ts";

/** What the fake model does in one turn: call a tool or answer. */
export type FakeStep = { tool: string; args: unknown } | { text: string };

export interface FakeCall {
  protocol: WireProtocol;
  /** Tools the engine offered to the model. */
  tools: string[];
  key: string | undefined;
  /** Results of earlier tool calls, in order. */
  results: string[];
}

export interface FakeModel {
  baseUrl: string;
  calls: FakeCall[];
  close(): Promise<void>;
}

type Json = Record<string, any>;

/**
 * A scripted model server that speaks all three API formats. The step to play is the number of
 * tool results already in the conversation. This tests real engines without an account.
 */
export async function startFakeModel(script: FakeStep[]): Promise<FakeModel> {
  const calls: FakeCall[] = [];

  const decide = (call: FakeCall): { tool: string; args: unknown } | { text: string } => {
    // Engines also call the model to name the session. Those calls carry no tools.
    if (call.tools.length === 0) return { text: "Test session" };
    calls.push(call);
    const step = script[call.results.length] ?? { text: "Xong." };
    if (!("tool" in step)) return step;
    // Each engine adds its own prefix to the app's tool names.
    const name = call.tools.find((tool) => tool === step.tool) ?? call.tools.find((tool) => tool.endsWith(`_${step.tool}`)) ?? step.tool;
    return { tool: name, args: step.args };
  };

  const server = http.createServer(async (req, res) => {
    const chunks: Buffer[] = [];
    for await (const chunk of req) chunks.push(chunk as Buffer);
    const body = parseBody(Buffer.concat(chunks), req.headers["content-encoding"]);
    const path = new URL(req.url ?? "/", "http://x").pathname;
    const key = (req.headers.authorization?.replace(/^Bearer /, "") ?? req.headers["x-api-key"]) as string | undefined;

    if (req.method === "GET" && path.endsWith("/models")) return json(res, { object: "list", data: [{ id: "fake-model", object: "model", type: "model", display_name: "Fake model" }] });
    if (path.endsWith("/chat/completions")) return chat(res, body, key);
    if (path.endsWith("/messages")) return messages(res, body, key);
    if (path.endsWith("/responses")) return responses(res, body, key);
    res.writeHead(404).end("{}");
  });

  function chat(res: http.ServerResponse, body: Json, key: string | undefined): void {
    const results = (body.messages ?? []).filter((m: Json) => m.role === "tool").map((m: Json) => textOf(m.content));
    const step = decide({ protocol: "openai-chat", tools: (body.tools ?? []).map((t: Json) => t.function.name), key, results });
    const send = stream(res);
    const base = { id: "c", object: "chat.completion.chunk", created: 1, model: body.model };
    const delta = "tool" in step ? { role: "assistant", tool_calls: [{ index: 0, id: `call_${results.length}`, type: "function", function: { name: step.tool, arguments: JSON.stringify(step.args) } }] } : { role: "assistant", content: step.text };
    send({ ...base, choices: [{ index: 0, delta, finish_reason: null }] });
    send({ ...base, choices: [{ index: 0, delta: {}, finish_reason: "tool" in step ? "tool_calls" : "stop" }], usage: { prompt_tokens: 10, completion_tokens: 5, total_tokens: 15 } });
    send("[DONE]");
    res.end();
  }

  function messages(res: http.ServerResponse, body: Json, key: string | undefined): void {
    const blocks: Json[] = (body.messages ?? []).flatMap((m: Json) => (Array.isArray(m.content) ? m.content : []));
    const results = blocks.filter((b) => b.type === "tool_result").map((b) => textOf(b.content));
    const step = decide({ protocol: "anthropic", tools: (body.tools ?? []).map((t: Json) => t.name), key, results });
    const message = { id: "m", type: "message", role: "assistant", model: body.model, content: [] as Json[], stop_reason: null as string | null, stop_sequence: null, usage: { input_tokens: 10, output_tokens: 1 } };
    if (!body.stream) return json(res, { ...message, content: [{ type: "text", text: "text" in step ? step.text : "" }], stop_reason: "end_turn" });
    const send = stream(res, true);
    send({ type: "message_start", message });
    if ("tool" in step) {
      send({ type: "content_block_start", index: 0, content_block: { type: "tool_use", id: `toolu_${results.length}`, name: step.tool, input: {} } });
      send({ type: "content_block_delta", index: 0, delta: { type: "input_json_delta", partial_json: JSON.stringify(step.args) } });
    } else {
      send({ type: "content_block_start", index: 0, content_block: { type: "text", text: "" } });
      send({ type: "content_block_delta", index: 0, delta: { type: "text_delta", text: step.text } });
    }
    send({ type: "content_block_stop", index: 0 });
    send({ type: "message_delta", delta: { stop_reason: "tool" in step ? "tool_use" : "end_turn", stop_sequence: null }, usage: { output_tokens: 5 } });
    send({ type: "message_stop" });
    res.end();
  }

  function responses(res: http.ServerResponse, body: Json, key: string | undefined): void {
    // Codex groups the app's tools in a namespace that must be sent back with each call.
    const flat: { name: string; namespace?: string }[] = (body.tools ?? []).flatMap((t: Json) => (t.type === "namespace" ? t.tools.map((x: Json) => ({ name: x.name, namespace: t.name })) : [{ name: t.name ?? t.type }]));
    const results = (body.input ?? []).filter((i: Json) => /_call_output$/.test(i.type ?? "")).map((i: Json) => textOf(i.output));
    const step = decide({ protocol: "openai-responses", tools: flat.map((t) => t.name), key, results });
    const id = results.length;
    let item: Json;
    if ("tool" in step) {
      const namespace = flat.find((t) => t.name === step.tool)?.namespace;
      item = { type: "function_call", id: `fc_${id}`, call_id: `call_${id}`, name: step.tool, ...(namespace ? { namespace } : {}), arguments: JSON.stringify(step.args), status: "completed" };
    } else item = { type: "message", id: `msg_${id}`, role: "assistant", status: "completed", content: [{ type: "output_text", text: step.text, annotations: [] }] };
    const send = stream(res, true);
    const usage = { input_tokens: 10, output_tokens: 5, total_tokens: 15, input_tokens_details: { cached_tokens: 0 }, output_tokens_details: { reasoning_tokens: 0 } };
    const response = { id: `r_${id}`, object: "response", created_at: 1, model: body.model, status: "in_progress", output: [] as Json[] };
    send({ type: "response.created", response });
    send({ type: "response.output_item.added", output_index: 0, item: item.type === "message" ? { ...item, status: "in_progress", content: [] } : { ...item, arguments: "", status: "in_progress" } });
    if (item.type === "message") {
      send({ type: "response.content_part.added", item_id: item.id, output_index: 0, content_index: 0, part: { type: "output_text", text: "", annotations: [] } });
      send({ type: "response.output_text.delta", item_id: item.id, output_index: 0, content_index: 0, delta: item.content[0].text });
      send({ type: "response.output_text.done", item_id: item.id, output_index: 0, content_index: 0, text: item.content[0].text });
      send({ type: "response.content_part.done", item_id: item.id, output_index: 0, content_index: 0, part: item.content[0] });
    } else {
      send({ type: "response.function_call_arguments.delta", item_id: item.id, output_index: 0, delta: item.arguments });
      send({ type: "response.function_call_arguments.done", item_id: item.id, output_index: 0, arguments: item.arguments });
    }
    send({ type: "response.output_item.done", output_index: 0, item });
    send({ type: "response.completed", response: { ...response, status: "completed", output: [item], usage } });
    res.end();
  }

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return {
    baseUrl: `http://127.0.0.1:${port}/v1`,
    calls,
    close: () =>
      new Promise((resolve) => {
        server.close(() => resolve());
        server.closeAllConnections();
      }),
  };
}

function parseBody(data: Buffer, encoding: string | undefined): Json {
  const plain = encoding === "gzip" ? zlib.gunzipSync(data) : encoding === "zstd" ? zlib.zstdDecompressSync(data) : data;
  try {
    return JSON.parse(plain.toString("utf8")) as Json;
  } catch {
    return {};
  }
}

function textOf(content: unknown): string {
  if (typeof content === "string") return content;
  if (Array.isArray(content)) return content.map((part: Json) => part.text ?? "").join("");
  return JSON.stringify(content ?? "");
}

function json(res: http.ServerResponse, value: unknown): void {
  res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(value));
}

function stream(res: http.ServerResponse, named = false): (data: Json | string) => void {
  res.writeHead(200, { "content-type": "text/event-stream" });
  return (data) => {
    if (typeof data === "string") res.write(`data: ${data}\n\n`);
    else res.write(`${named ? `event: ${data.type}\n` : ""}data: ${JSON.stringify(data)}\n\n`);
  };
}

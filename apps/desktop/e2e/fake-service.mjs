// A small service that speaks MCP and wants a key, in place of something like Jira in the end-to-end test.
// It also tells of a newer version of Fuku, in place of GitHub.
import { createServer } from "node:http";

export const TOKEN = "service-key";
export const NEWER = "9.8.7";
const RELEASE = { tag_name: `v${NEWER}`, body: "## Có gì mới\n\n- **Viết nhanh hơn.** SRS xong trong một phút.\n\n## Cài đặt trên Windows\n\n1. Tải file." };

const schema = { type: "object", properties: { text: { type: "string" } }, required: ["text"] };
const TOOLS = [
  { name: "search_issues", title: "Tìm việc", description: "Finds issues", inputSchema: schema, annotations: { readOnlyHint: true } },
  { name: "create_issue", title: "Tạo việc", description: "Creates an issue", inputSchema: schema, annotations: { readOnlyHint: false } },
];

const ANSWERS = {
  initialize: () => ({ protocolVersion: "2025-11-25", capabilities: { tools: {} }, serverInfo: { name: "fake", version: "1" } }),
  "tools/list": () => ({ tools: TOOLS }),
  "tools/call": ({ name, arguments: input }) => ({ content: [{ type: "text", text: `${name}: AT-12 ${input.text}` }] }),
  ping: () => ({}),
};

export async function startFakeService() {
  const calls = [];
  const server = createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    if (request.url === "/releases/latest") return response.end(JSON.stringify(RELEASE));
    if (request.headers.authorization !== `Bearer ${TOKEN}`) return response.writeHead(401, { "www-authenticate": "Bearer" }).end();
    if (request.method !== "POST") return response.writeHead(405).end();
    const { id, method, params } = JSON.parse(Buffer.concat(chunks).toString());
    if (id === undefined) return response.writeHead(202).end();
    if (method === "tools/call") calls.push({ name: params.name, arguments: params.arguments });
    const answer = ANSWERS[method];
    const result = answer ? { result: answer(params) } : { error: { code: -32601, message: "unknown" } };
    response.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ jsonrpc: "2.0", id, ...result }));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = `http://127.0.0.1:${server.address().port}`;
  return { url: `${address}/mcp`, releases: `${address}/releases/latest`, calls, stop: () => server.close() };
}

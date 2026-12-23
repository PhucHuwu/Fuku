import { randomBytes, timingSafeEqual } from "node:crypto";
import http from "node:http";
import type { AddressInfo } from "node:net";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/streamableHttp.js";
import type { z } from "zod";
import type { ToolEndpoint } from "./types.ts";

export interface ToolResult {
  text: string;
  /** Tells the agent to fix its input and call again. */
  isError?: boolean;
}

export interface AppTool<Shape extends z.ZodRawShape = z.ZodRawShape> {
  name: string;
  description: string;
  input: Shape;
  run(args: z.infer<z.ZodObject<Shape>>): ToolResult | Promise<ToolResult>;
}

/** Keeps argument types when declaring a tool. */
export function defineTool<Shape extends z.ZodRawShape>(tool: AppTool<Shape>): AppTool {
  return tool as unknown as AppTool;
}

export interface ToolServer {
  endpoint: ToolEndpoint;
  close(): Promise<void>;
}

const SERVER_NAME = "fuku";

/**
 * Starts the MCP tool server inside the app process, listening on this machine only.
 * Each server has its own token so that other programs on the machine cannot call it.
 */
export async function startToolServer(tools: AppTool[]): Promise<ToolServer> {
  const token = randomBytes(32).toString("hex");
  const server = http.createServer((req, res) => {
    void handle(req, res).catch(() => {
      if (!res.headersSent) res.writeHead(500);
      res.end();
    });
  });

  async function handle(req: http.IncomingMessage, res: http.ServerResponse): Promise<void> {
    if (!sameText(req.headers.authorization ?? "", `Bearer ${token}`)) {
      res.writeHead(401).end();
      return;
    }
    if (req.method !== "POST") {
      // The server is stateless, so there is no GET stream to open.
      res.writeHead(405, { allow: "POST" }).end();
      return;
    }
    const mcp = new McpServer({ name: SERVER_NAME, version: "0.0.0" });
    for (const tool of tools) {
      mcp.registerTool(tool.name, { description: tool.description, inputSchema: tool.input }, async (args: unknown) => {
        const result = await tool.run(args as never);
        return { content: [{ type: "text" as const, text: result.text }], isError: result.isError ?? false };
      });
    }
    const transport = new StreamableHTTPServerTransport({ sessionIdGenerator: undefined, enableJsonResponse: true });
    res.on("close", () => {
      void transport.close();
      void mcp.close();
    });
    await mcp.connect(transport);
    await transport.handleRequest(req, res);
  }

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const { port } = server.address() as AddressInfo;

  return {
    endpoint: { name: SERVER_NAME, url: `http://127.0.0.1:${port}/mcp`, token, toolNames: tools.map((tool) => tool.name) },
    close: () =>
      new Promise((resolve) => {
        server.close(() => resolve());
        server.closeAllConnections();
      }),
  };
}

function sameText(a: string, b: string): boolean {
  const left = Buffer.from(a);
  const right = Buffer.from(b);
  return left.length === right.length && timingSafeEqual(left, right);
}

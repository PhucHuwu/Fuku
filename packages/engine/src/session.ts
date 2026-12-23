import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { Readable, Writable } from "node:stream";
import * as acp from "@agentclientprotocol/sdk";
import { prepareLaunch } from "./launch.ts";
import { EngineError, type EnginePaths, type EngineRequest } from "./types.ts";

export interface EngineInfo {
  name: string;
  version: string;
}

export interface TurnResult {
  stopReason: string;
  text: string;
  /** Permission requests that were refused. Normally empty. */
  refused: string[];
}

const START_TIMEOUT = 60_000;
const EXIT_TIMEOUT = 5_000;

/** A session with an engine: open, ask, close. Shared by every engine. */
export class EngineSession {
  readonly info: EngineInfo;
  readonly #child: ChildProcess;
  readonly #connection: acp.ClientConnection;
  readonly #sessionId: string;
  readonly #turn: { text: string; refused: string[] };

  private constructor(child: ChildProcess, connection: acp.ClientConnection, sessionId: string, info: EngineInfo, turn: { text: string; refused: string[] }) {
    this.#child = child;
    this.#connection = connection;
    this.#sessionId = sessionId;
    this.#turn = turn;
    this.info = info;
  }

  static async open(request: EngineRequest, paths: EnginePaths): Promise<EngineSession> {
    const launch = prepareLaunch(request, paths);
    const child = spawn(launch.command, launch.args, {
      cwd: request.workDir,
      env: launch.env,
      stdio: ["pipe", "pipe", "pipe"],
      windowsHide: true,
      // On macOS and Linux, a separate process group lets us stop child processes too.
      detached: process.platform !== "win32",
    });
    let errors = "";
    child.stderr!.on("data", (chunk: Buffer) => (errors = (errors + chunk.toString("utf8")).slice(-4000)));
    // An early exit surfaces through the ACP connection; an unhandled "error" event would crash the app.
    child.on("error", (error) => (errors += `\n${error.message}`));
    child.stdin!.on("error", () => {});

    const turn = { text: "", refused: [] as string[] };
    const connection = acp
      .client({ name: "fuku" })
      .onNotification(acp.methods.client.session.update, ({ params }) => {
        const { update } = params;
        if (update.sessionUpdate === "agent_message_chunk" && update.content.type === "text") turn.text += update.content.text;
      })
      // Fuku's tools are pre-approved, so any permission request is for something out of scope.
      .onRequest(acp.methods.client.session.requestPermission, ({ params }) => {
        turn.refused.push(params.toolCall.title ?? params.toolCall.toolCallId);
        const reject = params.options.find((o) => o.kind === "reject_once") ?? params.options.find((o) => o.kind === "reject_always");
        return { outcome: reject ? { outcome: "selected", optionId: reject.optionId } : { outcome: "cancelled" } };
      })
      .connect(acp.ndJsonStream(Writable.toWeb(child.stdin!) as WritableStream<Uint8Array>, Readable.toWeb(child.stdout!) as ReadableStream<Uint8Array>));

    try {
      const signal = AbortSignal.timeout(START_TIMEOUT);
      const init = await within(signal, connection.agent.request(acp.methods.agent.initialize, {
        protocolVersion: acp.PROTOCOL_VERSION,
        clientInfo: { name: "fuku", version: "0.0.0" },
        clientCapabilities: {},
      }));
      const session = await within(signal, connection.agent.request(acp.methods.agent.session.new, { cwd: request.workDir, ...launch.session }));
      const info = { name: init.agentInfo?.title ?? init.agentInfo?.name ?? request.engine, version: init.agentInfo?.version ?? "?" };
      return new EngineSession(child, connection, session.sessionId, info, turn);
    } catch (cause) {
      connection.close();
      await stop(child);
      const detail = errors.trim() ? `\n${errors.trim()}` : "";
      throw new EngineError(`Không khởi động được engine: ${message(cause)}${detail}`, { cause });
    }
  }

  async ask(text: string): Promise<TurnResult> {
    this.#turn.text = "";
    this.#turn.refused = [];
    const response = await this.#connection.agent.request(acp.methods.agent.session.prompt, {
      sessionId: this.#sessionId,
      prompt: [{ type: "text", text }],
    });
    return { stopReason: response.stopReason, text: this.#turn.text, refused: this.#turn.refused };
  }

  /** Stops the current turn. */
  async cancel(): Promise<void> {
    await this.#connection.agent.notify(acp.methods.agent.session.cancel, { sessionId: this.#sessionId });
  }

  async close(): Promise<void> {
    this.#connection.close();
    await stop(this.#child);
  }
}

/** Closes stdin so the engine can exit; after a timeout, kills the whole tree because adapters spawn the engine. */
async function stop(child: ChildProcess): Promise<void> {
  if (child.exitCode !== null || child.signalCode !== null || child.pid === undefined) return;
  const exited = new Promise<boolean>((resolve) => {
    const timer = setTimeout(() => resolve(false), EXIT_TIMEOUT);
    child.once("exit", () => {
      clearTimeout(timer);
      resolve(true);
    });
  });
  child.stdin?.end();
  if (await exited) return;
  if (process.platform === "win32") spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], { windowsHide: true });
  else {
    try {
      process.kill(-child.pid, "SIGKILL");
    } catch {
      // It exited just as the timeout expired.
    }
  }
}

function within<T>(signal: AbortSignal, work: Promise<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    signal.addEventListener("abort", () => reject(new Error("quá thời gian chờ")), { once: true });
    work.then(resolve, reject);
  });
}

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

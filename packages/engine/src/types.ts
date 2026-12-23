export type EngineId = "opencode" | "claude" | "codex";

/** API format spoken by the user's model server. */
export type WireProtocol = "openai-chat" | "openai-responses" | "anthropic";

/** A model server configured by the user, used instead of the account signed in to the engine. */
export interface CustomProvider {
  protocol: WireProtocol;
  baseUrl: string;
  apiKey: string;
  model: string;
}

/** Fuku's tool server: the only way an agent can read documents and save results. */
export interface ToolEndpoint {
  name: string;
  url: string;
  token: string;
  toolNames: string[];
}

export interface EngineRequest {
  engine: EngineId;
  /** Working directory of the session. Always a folder owned by Fuku, never the user's documents. */
  workDir: string;
  /** Where Fuku keeps its own engine config, separate from the user's personal config. */
  stateDir: string;
  tools: ToolEndpoint;
  /** When omitted, the account signed in to the engine is used. */
  provider?: CustomProvider;
}

/** Where the programs are on this machine. */
export interface EnginePaths {
  node: string;
  opencode?: string;
  claude?: string;
  claudeAdapter?: string;
  codex?: string;
  codexAdapter?: string;
}

/** An error whose message can be shown to the user as is. */
export class EngineError extends Error {
  override name = "EngineError";
}

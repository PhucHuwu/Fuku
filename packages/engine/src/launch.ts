import fs from "node:fs";
import path from "node:path";
import type { NewSessionRequest } from "@agentclientprotocol/sdk";
import { EngineError, type EnginePaths, type EngineRequest, type EngineId, type WireProtocol } from "./types.ts";

export interface Launch {
  command: string;
  args: string[];
  env: Record<string, string>;
  session: Pick<NewSessionRequest, "mcpServers" | "_meta">;
}

const SUPPORTED: Record<EngineId, { name: string; protocols: WireProtocol[] }> = {
  opencode: { name: "OpenCode", protocols: ["openai-chat", "openai-responses", "anthropic"] },
  claude: { name: "Claude Code", protocols: ["anthropic"] },
  codex: { name: "Codex", protocols: ["openai-responses"] },
};

const PROTOCOL_NAMES: Record<WireProtocol, string> = {
  "openai-chat": "OpenAI Chat Completions",
  "openai-responses": "OpenAI Responses",
  anthropic: "Anthropic Messages",
};

const OPENCODE_PACKAGES: Record<WireProtocol, string> = {
  "openai-chat": "@opencode/ai/providers/openai-compatible",
  "openai-responses": "@opencode/ai/providers/openai-compatible/responses",
  anthropic: "@opencode/ai/providers/anthropic-compatible",
};

// Secrets only travel through the environment and are never written to config files.
const KEY_VAR = "FUKU_PROVIDER_KEY";
const TOOL_TOKEN_VAR = "FUKU_TOOL_TOKEN";

/**
 * Prepares how to start an engine. All engines are locked down the same way:
 * they only see Fuku's tools, those tools are pre-approved, and everything else is denied.
 */
export function prepareLaunch(request: EngineRequest, paths: EnginePaths): Launch {
  const { engine, provider } = request;
  const support = SUPPORTED[engine];
  if (provider && !support.protocols.includes(provider.protocol)) {
    const usable = support.protocols.map((p) => PROTOCOL_NAMES[p]).join(" hoặc ");
    throw new EngineError(`${support.name} không dùng được máy chủ kiểu ${PROTOCOL_NAMES[provider.protocol]}, chỉ dùng được ${usable}.`);
  }
  fs.mkdirSync(request.workDir, { recursive: true });
  fs.mkdirSync(request.stateDir, { recursive: true });
  return { opencode, claude, codex }[engine](request, paths);
}

function opencode(request: EngineRequest, paths: EnginePaths): Launch {
  const { provider, tools, stateDir } = request;
  const configHome = path.join(stateDir, "config");
  const config: Record<string, unknown> = {
    $schema: "https://opencode.ai/config.json",
    update: "disable",
    snapshots: false,
    // The last matching rule wins: deny everything, then allow Fuku's tools.
    permissions: [
      { action: "*", resource: "*", effect: "deny" },
      ...tools.toolNames.map((tool) => ({ action: `${tools.name}_${tool}`, resource: "*", effect: "allow" })),
    ],
  };
  if (provider) {
    config.model = `fuku-custom/${provider.model}`;
    config.providers = {
      "fuku-custom": {
        name: "Custom provider",
        package: OPENCODE_PACKAGES[provider.protocol],
        settings: { baseURL: trimSlash(provider.baseUrl), apiKey: `{env:${KEY_VAR}}` },
        models: { [provider.model]: { name: provider.model } },
      },
    };
  }
  writeJson(path.join(configHome, "opencode", "opencode.json"), config);
  return {
    command: need(paths.opencode, "OpenCode"),
    args: ["acp"],
    env: {
      ...baseEnv(),
      XDG_CONFIG_HOME: configHome,
      XDG_DATA_HOME: path.join(stateDir, "data"),
      XDG_STATE_HOME: path.join(stateDir, "state"),
      XDG_CACHE_HOME: path.join(stateDir, "cache"),
      ...(provider ? { [KEY_VAR]: provider.apiKey } : {}),
    },
    session: { mcpServers: [httpToolServer(request)] },
  };
}

function claude(request: EngineRequest, paths: EnginePaths): Launch {
  const { provider, tools, stateDir } = request;
  const env = { ...baseEnv(), CLAUDE_CODE_EXECUTABLE: need(paths.claude, "Claude Code") };
  if (provider) {
    // Claude Code appends /v1/messages itself.
    const baseUrl = trimSlash(provider.baseUrl).replace(/\/v1$/, "");
    Object.assign(env, {
      CLAUDE_CONFIG_DIR: path.join(stateDir, "claude"),
      ANTHROPIC_BASE_URL: baseUrl,
      ANTHROPIC_API_KEY: provider.apiKey,
      ANTHROPIC_MODEL: provider.model,
      ANTHROPIC_DEFAULT_HAIKU_MODEL: provider.model,
      CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: "1",
    });
  }
  return {
    command: paths.node,
    args: [need(paths.claudeAdapter, "adapter của Claude Code")],
    env,
    session: {
      mcpServers: [httpToolServer(request)],
      _meta: {
        claudeCode: {
          options: {
            tools: [],
            allowedTools: tools.toolNames.map((tool) => `mcp__${tools.name}__${tool}`),
            settingSources: [],
            strictMcpConfig: true,
          },
        },
      },
    },
  };
}

function codex(request: EngineRequest, paths: EnginePaths): Launch {
  const { provider, tools, stateDir } = request;
  const config: Record<string, unknown> = {
    web_search: "disabled",
    // Turn off command execution and side tools. Read-only mode below is the second line of defence.
    features: { shell_tool: false, unified_exec: false, multi_agent: false, goals: false, apps: false, image_generation: false, view_image: false },
    mcp_servers: {
      [tools.name]: {
        url: tools.url,
        bearer_token_env_var: TOOL_TOKEN_VAR,
        enabled_tools: tools.toolNames,
        default_tools_approval_mode: "approve",
        required: true,
      },
    },
  };
  const env: Record<string, string> = {
    ...baseEnv(),
    CODEX_PATH: need(paths.codex, "Codex"),
    INITIAL_AGENT_MODE: "read-only",
    [TOOL_TOKEN_VAR]: tools.token,
  };
  if (provider) {
    env.CODEX_HOME = path.join(stateDir, "codex");
    fs.mkdirSync(env.CODEX_HOME, { recursive: true });
    env.MODEL_PROVIDER = "fuku-custom";
    env[KEY_VAR] = provider.apiKey;
    config.model = provider.model;
    config.model_provider = "fuku-custom";
    config.model_providers = {
      "fuku-custom": { name: "Custom provider", base_url: trimSlash(provider.baseUrl), env_key: KEY_VAR, wire_api: "responses" },
    };
  }
  env.CODEX_CONFIG = JSON.stringify(config);
  return { command: paths.node, args: [need(paths.codexAdapter, "adapter của Codex")], env, session: { mcpServers: [] } };
}

function httpToolServer({ tools }: EngineRequest): NewSessionRequest["mcpServers"][number] {
  return { type: "http", name: tools.name, url: tools.url, headers: [{ name: "Authorization", value: `Bearer ${tools.token}` }] };
}

/**
 * The user's environment minus anything that could change engine behaviour or leak a secret.
 * The rest stays, because engines need PATH, Windows system variables and company proxy settings.
 */
export function baseEnv(source: NodeJS.ProcessEnv = process.env): Record<string, string> {
  const env: Record<string, string> = {};
  for (const [name, value] of Object.entries(source)) {
    if (value === undefined) continue;
    if (/^(ANTHROPIC|CLAUDE|OPENAI|CODEX|OPENCODE|XDG|FUKU)/i.test(name)) continue;
    if (/(KEY|TOKEN|SECRET|PASSWORD|CREDENTIALS?)$/i.test(name)) continue;
    env[name] = value;
  }
  // The tool server runs on this machine and must not go through a company proxy.
  const noProxy = [source.NO_PROXY ?? source.no_proxy, "127.0.0.1", "localhost"].filter(Boolean).join(",");
  for (const name of Object.keys(env)) if (/^no_proxy$/i.test(name)) delete env[name];
  env.NO_PROXY = noProxy;
  if (process.platform !== "win32") env.no_proxy = noProxy;
  return env;
}

function need(value: string | undefined, name: string): string {
  if (!value) throw new EngineError(`Chưa tìm thấy ${name} trên máy này.`);
  return value;
}

function trimSlash(url: string): string {
  return url.replace(/\/+$/, "");
}

function writeJson(file: string, value: unknown): void {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(value, null, 2));
}

import anthropic from "@lobehub/icons-static-svg/icons/anthropic.svg";
import claude from "@lobehub/icons-static-svg/icons/claude-color.svg";
import deepseek from "@lobehub/icons-static-svg/icons/deepseek-color.svg";
import gemini from "@lobehub/icons-static-svg/icons/gemini-color.svg";
import groq from "@lobehub/icons-static-svg/icons/groq.svg";
import lmstudio from "@lobehub/icons-static-svg/icons/lmstudio.svg";
import mistral from "@lobehub/icons-static-svg/icons/mistral-color.svg";
import ollama from "@lobehub/icons-static-svg/icons/ollama.svg";
import openai from "@lobehub/icons-static-svg/icons/openai.svg";
import opencode from "@lobehub/icons-static-svg/icons/opencode.svg";
import openrouter from "@lobehub/icons-static-svg/icons/openrouter-color.svg";
import xai from "@lobehub/icons-static-svg/icons/xai.svg";
import { Icon } from "./ui";

/** The logos by the names that `accountName` gives. Those in one colour take the colour of the text, so that they show in the dark too. */
const COLOURED: Record<string, string> = { Claude: claude, OpenRouter: openrouter, DeepSeek: deepseek, "Google Gemini": gemini, Mistral: mistral };
const PLAIN: Record<string, string> = {
  Anthropic: anthropic,
  ChatGPT: openai,
  OpenAI: openai,
  "OpenCode miễn phí": opencode,
  Groq: groq,
  xAI: xai,
  Ollama: ollama,
  "LM Studio": lmstudio,
};

/** The logo of an AI provider. It always stands next to the name. */
export function Brand({ name }: { name: string }) {
  if (COLOURED[name]) return <img className="brand" src={COLOURED[name]} alt="" />;
  if (PLAIN[name]) return <span className="brand plain" aria-hidden="true" style={{ maskImage: `url("${PLAIN[name]}")` }} />;
  return <Icon name="computer" />;
}

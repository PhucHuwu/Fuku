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
import cognition from "@lobehub/icons-static-svg/icons/devin-color.svg";
import github from "@lobehub/icons-static-svg/icons/github.svg";
import mcp from "@lobehub/icons-static-svg/icons/mcp.svg";
import microsoft from "@lobehub/icons-static-svg/icons/microsoft-color.svg";
import notion from "@lobehub/icons-static-svg/icons/notion.svg";
import type { Extension } from "./api";
import atlassian from "./logos/atlassian.svg";
import canva from "./logos/canva.svg";
import clickup from "./logos/clickup.svg";
import context7 from "./logos/context7.svg";
import googleDocs from "./logos/google-docs.svg";
import googleDrive from "./logos/google-drive.svg";
import jira from "./logos/jira.svg";
import linear from "./logos/linear.svg";
import monday from "./logos/monday.svg";
import trello from "./logos/trello.svg";
import { Icon, SkillIcon } from "./ui";

/** The logos by the names that `accountName` gives. Those in one colour take the colour of the text, so that they show in the dark too. */
const COLOURED: Record<string, string> = { Claude: claude, OpenRouter: openrouter, DeepSeek: deepseek, "Google Gemini": gemini, Mistral: mistral };
const PLAIN: Record<string, string> = {
  Anthropic: anthropic,
  ChatGPT: openai,
  OpenAI: openai,
  "OpenCode miễn phí": opencode,
  "OpenCode free": opencode,
  Groq: groq,
  xAI: xai,
  Ollama: ollama,
  "LM Studio": lmstudio,
};

/** The logo of an AI provider. It always stands next to the name. */
export function Brand({ name }: { name: string }) {
  if (COLOURED[name]) return <Coloured logo={COLOURED[name]} />;
  if (PLAIN[name]) return <Plain logo={PLAIN[name]} />;
  return <Icon name="computer" />;
}

const Coloured = ({ logo }: { logo: string }) => <img className="brand" src={logo} alt="" />;
const Plain = ({ logo }: { logo: string }) => <span className="brand plain" aria-hidden="true" style={{ maskImage: `url("${logo}")` }} />;

/** The logos of services by a part of their address, so that those the user adds by address have them too. */
const SERVICES: [string, React.JSX.Element][] = [
  ["trello.com", <Coloured logo={trello} />],
  ["atlassian.com", <Coloured logo={atlassian} />],
  ["linear.app", <Plain logo={linear} />],
  ["clickup.com", <Coloured logo={clickup} />],
  ["monday.com", <Coloured logo={monday} />],
  ["notion.com", <Plain logo={notion} />],
  ["canva.com", <Coloured logo={canva} />],
  ["docsmcp.googleapis.com", <Coloured logo={googleDocs} />],
  ["drivemcp.googleapis.com", <Coloured logo={googleDrive} />],
  ["microsoft.com", <Coloured logo={microsoft} />],
  ["context7.com", <Coloured logo={context7} />],
  // DeepWiki is made by Cognition and shows the mark of their Devin.
  ["deepwiki.com", <Coloured logo={cognition} />],
  ["github", <Plain logo={github} />],
];

/** Kits around one service. */
const KITS: Record<string, string> = { "jira-kit": jira, "google-kit": googleDrive };

/** What stands for something in the shop: the logo of the service, or a picture of what the skill does with the logo of who made it. */
export function Face({ one }: { one: Extension }) {
  const id = one.key.slice(one.key.indexOf("/") + 1);
  if (one.service?.way === "library")
    return (
      <span className="tile">
        <Icon name="library" />
      </span>
    );
  if (one.service || KITS[id]) {
    const logo = one.service ? SERVICES.find(([address]) => one.service!.place.includes(address))?.[1] : <Coloured logo={KITS[id]!} />;
    return <span className="tile branded">{logo ?? <Plain logo={mcp} />}</span>;
  }
  return (
    <span className="face">
      <SkillIcon id={id} title={one.title} />
      {one.author === "Anthropic" && (
        <span className="maker">
          <Plain logo={anthropic} />
        </span>
      )}
    </span>
  );
}

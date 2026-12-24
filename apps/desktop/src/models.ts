// The models of a connection, asked for once and remembered until Fuku closes.
import { api, type Connection, type Effort, type Model } from "./api";
import { modelName, tokens, withModel } from "./logic";
import { loadSettings } from "./settings";
import type { Item } from "./ui";

const known = new Map<string, Promise<Model[]>>();
/** Names a connection in what the user has chosen for it. */
export const place = (connection: Connection) => (connection.kind === "server" ? connection.url : connection.kind);

/** Empty when the server has no list or cannot be reached. */
export function loadModels(connection: Connection): Promise<Model[]> {
  const found = known.get(place(connection));
  if (found) return found;
  const loading = api.models(connection, null).catch(() => {
    known.delete(place(connection));
    return [];
  });
  known.set(place(connection), loading);
  return loading;
}

/** The account has changed, and perhaps the models with it. */
export const forgetModels = (connection: Connection) => known.delete(place(connection));

const NOTES: Record<string, string> = {
  fable: "Mạnh nhất và tốn nhất, tùy gói",
  opus: "Kỹ, cho tài liệu khó",
  sonnet: "Cân bằng",
  haiku: "Nhanh nhất, cho việc nhỏ",
};

export const EFFORT_NAMES: Record<Effort, [string, string]> = {
  low: ["Nhanh", "Việc đơn giản, ít tốn"],
  medium: ["Vừa", "Việc thường ngày"],
  high: ["Kỹ", "Việc khó, lâu và tốn hơn"],
  xhigh: ["Rất kỹ", "Tài liệu dài, nhiều nguồn"],
  max: ["Tối đa", "Lâu nhất và tốn nhất"],
};

/** What tells a model from others. */
export const noteOf = (connection: Connection, model: Model) =>
  connection.kind === "claude"
    ? NOTES[model.id]
    : [model.name === model.id ? "" : model.id, model.context && `nhớ ${tokens(model.context)} token`].filter(Boolean).join(", ");

/** What the user can choose from for a connection. */
export async function modelItems(connection: Connection, onPick: (connection: Connection) => void): Promise<Item[]> {
  const all = await loadModels(connection);
  const hidden = loadSettings().hidden[place(connection)] ?? [];
  // The one in use is never missing.
  const models = all.filter((model) => model.id === connection.model || !hidden.includes(model.id));
  const item = (model: Model): Item => ({
    group: "Model",
    text: model.name,
    note: noteOf(connection, model),
    chosen: model.id === connection.model,
    act: () => onPick(withModel(connection, model)),
  });
  const items = models.map(item);
  if (connection.kind !== "server") {
    items.unshift({
      group: "Model",
      text: "Tự chọn",
      note: connection.kind === "free" ? "OpenCode chọn model hợp nhất đang miễn phí" : "Theo gói của bạn",
      chosen: connection.model === null,
      act: () => onPick(withModel(connection, null)),
    });
  } else if (!models.some((model) => model.id === connection.model)) {
    items.unshift({ group: "Model", text: modelName(connection)!, chosen: true, act: () => undefined });
  }
  return items;
}

// The models of a connection, asked for once and remembered until Fuku closes.
import { t } from "./i18n";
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
  fable: t("Mạnh nhất và tốn nhất, tùy gói"),
  opus: t("Kỹ, cho tài liệu khó"),
  sonnet: t("Cân bằng"),
  haiku: t("Nhanh nhất, cho việc nhỏ"),
};

export const EFFORT_NAMES: Record<Effort, [string, string]> = {
  low: [t("Nhanh"), t("Việc đơn giản, ít tốn")],
  medium: [t("Vừa"), t("Việc thường ngày")],
  high: [t("Kỹ"), t("Việc khó, lâu và tốn hơn")],
  xhigh: [t("Rất kỹ"), t("Tài liệu dài, nhiều nguồn")],
  max: [t("Tối đa"), t("Lâu nhất và tốn nhất")],
};

/** What tells a model from others. */
export const noteOf = (connection: Connection, model: Model) =>
  connection.kind === "claude"
    ? NOTES[model.id]
    : [model.name === model.id ? "" : model.id, model.context && t("nhớ {0} token", tokens(model.context))].filter(Boolean).join(", ");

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
      text: t("Tự chọn"),
      note: connection.kind === "free" ? t("OpenCode chọn model hợp nhất đang miễn phí") : t("Theo gói của bạn"),
      chosen: connection.model === null,
      act: () => onPick(withModel(connection, null)),
    });
  } else if (!models.some((model) => model.id === connection.model)) {
    items.unshift({ group: "Model", text: modelName(connection)!, chosen: true, act: () => undefined });
  }
  return items;
}

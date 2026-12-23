import { useEffect, useRef, useState } from "react";
import { api, type Api, type Connection, type ConnectionView } from "../api";
import { Problem, Spinner } from "../ui";

type Kind = Connection["kind"];

const PRESETS: { name: string; api: Api; url: string; model: string }[] = [
  { name: "OpenAI", api: "openai-responses", url: "https://api.openai.com/v1", model: "" },
  { name: "Anthropic", api: "anthropic", url: "https://api.anthropic.com/v1", model: "" },
  { name: "Google Gemini", api: "openai-chat", url: "https://generativelanguage.googleapis.com/v1beta/openai", model: "" },
  { name: "OpenRouter", api: "openai-chat", url: "https://openrouter.ai/api/v1", model: "" },
  { name: "Máy chủ khác", api: "openai-chat", url: "", model: "" },
];

/** Names that Claude Code knows for the newest model of each size. */
export const MODELS: [string | null, string, string][] = [
  [null, "Tự chọn", "Claude tự chọn theo gói của bạn"],
  ["opus", "Opus", "Kỹ nhất, tốn hạn mức nhất"],
  ["sonnet", "Sonnet", "Cân bằng"],
  ["haiku", "Haiku", "Nhanh nhất, cho việc nhỏ"],
];

const CHOICES: { kind: Kind; title: string; text: string }[] = [
  { kind: "claude", title: "Tài khoản Claude", text: "Dùng gói Claude bạn đã đăng nhập trong Claude Code." },
  { kind: "chatgpt", title: "Tài khoản ChatGPT", text: "Đăng nhập trên trang của OpenAI. Fuku không thấy mật khẩu." },
  { kind: "server", title: "Khóa API hoặc máy chủ riêng", text: "OpenAI, Anthropic, Gemini, OpenRouter hoặc máy chủ của công ty." },
];

export function connectionName(connection: Connection): string {
  if (connection.kind === "claude") return ["Claude", MODELS.find(([model]) => model && model === connection.model)?.[1]].filter(Boolean).join(" ");
  if (connection.kind === "chatgpt") return "ChatGPT";
  const preset = PRESETS.find((one) => one.url && one.url === connection.url);
  return preset?.name ?? URL.parse(connection.url)?.host ?? connection.url;
}

export function ConnectionScreen({ view, onChange, onDone }: { view: ConnectionView; onChange: () => Promise<void>; onDone?: () => void }) {
  const saved = view.connection;
  const server = saved?.kind === "server" ? saved : null;
  const [kind, setKind] = useState<Kind | null>(saved?.kind ?? null);
  const [form, setForm] = useState(server ?? { kind: "server" as const, api: PRESETS[0]!.api, url: PRESETS[0]!.url, model: "" });
  const [key, setKey] = useState("");
  const [state, setState] = useState<{ busy?: string; problem?: string; good?: boolean }>({});
  const preset = PRESETS.find((one) => one.url === form.url) ?? PRESETS.at(-1)!;

  // The form is longer than a small window.
  const next = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (state.good) next.current?.scrollIntoView({ block: "end" });
  }, [state.good]);

  async function connect() {
    setState({ busy: "Đang lưu…" });
    try {
      if (kind === "chatgpt") {
        setState({ busy: "Hãy đăng nhập trên trang vừa mở trong trình duyệt." });
        if (!(await api.signIn())) return setState({});
      } else if (kind === "claude") {
        await api.saveConnection({ kind, model: saved?.kind === "claude" ? saved.model : null }, null);
      } else {
        await api.saveConnection({ ...form, url: form.url.trim(), model: form.model.trim() }, key.trim() || null);
        setKey("");
      }
      setState({ busy: "Đang hỏi thử AI một câu ngắn…" });
      const done = await api.checkConnection();
      setState(done ? { good: true } : {});
    } catch (error) {
      setState({ problem: String(error) });
    } finally {
      await onChange();
    }
  }

  async function signOut() {
    try {
      await api.signOut();
      setState({});
    } catch (error) {
      setState({ problem: String(error) });
    }
  }

  const choose = (next: Kind) => {
    setKind(next);
    setState({});
  };
  const ready = kind === "server" ? form.url && form.model && (key || (view.has_key && form.url === server?.url)) : kind;

  return (
    <main className="page narrow">
      <header>
        <h1>Kết nối AI</h1>
        <p className="lead">Fuku dùng tài khoản AI của chính bạn. Tài liệu bạn đưa vào chỉ được gửi tới dịch vụ bạn chọn ở đây.</p>
      </header>
      <fieldset className="choices" disabled={Boolean(state.busy)}>
        <legend className="hidden">Loại tài khoản</legend>
        {CHOICES.map((choice) => (
          <label key={choice.kind} className={kind === choice.kind ? "choice chosen" : "choice"}>
            <input type="radio" name="kind" checked={kind === choice.kind} onChange={() => choose(choice.kind)} />
            <span>
              <strong>{choice.title}</strong>
              <span className="muted">{choice.text}</span>
            </span>
          </label>
        ))}
      </fieldset>

      {kind === "claude" && !view.has_claude && (
        <div className="notice">
          <div>
            Chưa thấy Claude Code trên máy này. Mở PowerShell, chạy lệnh dưới đây, rồi gõ <code>claude</code> để đăng nhập. Xong thì quay lại đây.
            <pre>irm https://claude.ai/install.ps1 | iex</pre>
          </div>
        </div>
      )}
      {kind === "server" && (
        <fieldset className="card form" disabled={Boolean(state.busy)}>
          <label>
            Dịch vụ
            <select
              value={preset.name}
              onChange={(event) => {
                const next = PRESETS.find((one) => one.name === event.target.value)!;
                setForm({ ...form, api: next.api, url: next.url, model: next.model });
              }}
            >
              {PRESETS.map((one) => (
                <option key={one.name}>{one.name}</option>
              ))}
            </select>
          </label>
          {preset.url === "" && (
            <>
              <label>
                Địa chỉ máy chủ
                <input value={form.url} placeholder="https://ai.congty.vn/v1" onChange={(event) => setForm({ ...form, url: event.target.value })} />
              </label>
              <label>
                Chuẩn API
                <select value={form.api} onChange={(event) => setForm({ ...form, api: event.target.value as Api })}>
                  <option value="openai-chat">OpenAI Chat Completions (phổ biến nhất)</option>
                  <option value="openai-responses">OpenAI Responses</option>
                  <option value="anthropic">Anthropic Messages</option>
                </select>
              </label>
            </>
          )}
          <label>
            Tên model
            <input value={form.model} placeholder="Chép đúng tên từ trang của dịch vụ" onChange={(event) => setForm({ ...form, model: event.target.value })} />
          </label>
          <label>
            Khóa API
            <input
              type="password"
              autoComplete="off"
              value={key}
              placeholder={view.has_key && form.url === server?.url ? "Đã lưu. Chỉ nhập khi muốn đổi" : ""}
              onChange={(event) => setKey(event.target.value)}
            />
            <span className="muted">Khóa được cất trong kho khóa của hệ điều hành.</span>
          </label>
        </fieldset>
      )}

      {state.problem && <Problem>{state.problem}</Problem>}
      {state.good && <div className="notice good">Kết nối tốt. Bạn có thể bắt đầu.</div>}
      <div className="actions" ref={next}>
        {state.busy ? (
          <>
            <Spinner /> <span>{state.busy}</span>
            <button onClick={() => void api.cancel()}>Hủy</button>
          </>
        ) : (
          <>
            {kind && (
              <button className={state.good ? "" : "primary"} disabled={!ready} onClick={() => void connect()}>
                {kind === "chatgpt" ? "Đăng nhập ChatGPT" : "Lưu và kiểm tra kết nối"}
              </button>
            )}
            {kind === "chatgpt" && saved?.kind === "chatgpt" && <button onClick={() => void signOut()}>Đăng xuất</button>}
            {onDone && (
              <button className={state.good ? "primary" : ""} onClick={onDone}>
                {state.good ? "Bắt đầu" : "Quay lại"}
              </button>
            )}
          </>
        )}
      </div>
    </main>
  );
}

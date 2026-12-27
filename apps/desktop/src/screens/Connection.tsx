import { t } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { api, type Api, type Connection, type Detected, type Service } from "../api";
import { accountName, GIFTS, givenModel, isSameAccount, modelName, type Gift, serviceOf, UNKNOWN, withModel } from "../logic";
import { forgetModels, modelItems } from "../models";
import { Brand } from "../brands";
import { Delete, Icon, Logo, Menu, Problem, Speech, Spinner } from "../ui";

const OTHER = "Custom provider";
const CLAUDE: Connection = { kind: "claude", model: null };
const CHATGPT: Connection = { kind: "chatgpt", model: null, limits: UNKNOWN };
const POLL = 2500;

type Props = {
  connections: Connection[];
  services: Service[];
  /** It is what the user sees first, and not a page of the settings. */
  first?: boolean;
  onChange: () => Promise<void>;
  onDone?: () => void;
};

export function ConnectionScreen({ connections, services, first, onChange, onDone }: Props) {
  const [found, setFound] = useState<Detected | null>(null);
  /** What Fuku is doing. */
  const [work, setWork] = useState("");
  const [problem, setProblem] = useState("");
  const [good, setGood] = useState<Connection | null>(null);
  /** Whether the user is signing in in the window of Claude Code. */
  const [signing, setSigning] = useState(false);
  /** Whose free key the user wants to get. */
  const [gift, setGift] = useState<Gift | null>(null);
  const known = (connection: Connection) => connections.find((one) => isSameAccount(one, connection));

  useEffect(() => {
    api.detect().then(setFound, () => setFound({ claude: "missing", servers: [] }));
  }, []);

  // The form is longer than a small window.
  const top = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (work || good || signing) top.current?.scrollIntoView({ block: "center" });
  }, [work, good, signing]);

  const attempt = async (name: string, act: () => Promise<unknown>) => {
    setWork(name);
    setProblem("");
    setGood(null);
    try {
      await act();
    } catch (error) {
      setProblem(String(error));
    } finally {
      setWork("");
    }
  };
  const connect = async (connection: Connection, key: string | null = null) => {
    setWork(t("Đang hỏi thử AI một câu ngắn…"));
    if (!(await api.connect(connection, key))) return false;
    forgetModels(connection);
    setGood(connection);
    await onChange();
    return true;
  };

  const connectClaude = () => connect(known(CLAUDE) ?? CLAUDE);

  const look = async () => {
    const claude = await api.claudeState();
    setFound((found) => found && { ...found, claude });
    return claude;
  };
  const signInToClaude = async () => {
    await api.openClaude();
    setSigning(true);
  };
  const install = () =>
    attempt(t("Đang tải và cài Claude Code, thường mất vài phút…"), async () => {
      if (!(await api.installClaude())) return;
      if ((await look()) === "ready") await connectClaude();
      else await signInToClaude();
    });
  const latest = useRef(connectClaude);
  latest.current = connectClaude;
  useEffect(() => {
    if (!signing) return;
    let current = true;
    const wait = async () => {
      while (current) {
        await new Promise((resolve) => setTimeout(resolve, POLL));
        if (!current || (await look().catch(() => "signed-out")) !== "ready" || !current) continue;
        setSigning(false);
        return attempt("", () => latest.current());
      }
    };
    void wait();
    return () => void (current = false);
  }, [signing]);

  const signInToChatGpt = () =>
    attempt(t("Hãy đăng nhập trên trang vừa mở trong trình duyệt…"), async () => {
      if (await api.signIn()) await connect(known(CHATGPT) ?? CHATGPT);
    });
  const change = (act: () => Promise<unknown>) => attempt(t("Đang lưu…"), () => act().then(onChange));

  const way = (brand: string, title: string, text: string, button: React.ReactNode) => (
    <li key={title}>
      <Brand name={brand} />
      <span>
        <strong>{title}</strong>
        <span className="muted">{text}</span>
      </span>
      {button}
    </li>
  );
  const claude = found?.claude;

  return (
    <div className="page narrow">
      <header>
        <Speech />
        {first && <Logo />}
        <h1>{t("Kết nối AI")}</h1>
        <p className="lead">{t("Fuku dùng tài khoản AI của chính bạn. Tài liệu bạn đưa vào chỉ được gửi tới provider bạn chọn ở đây.")}</p>
      </header>

      <div ref={top} className="state">
        {work && (
          <div className="notice busy" role="status">
            <Spinner />
            <div>{work}</div>
            <button onClick={() => void api.cancel()}>{t("Hủy")}</button>
          </div>
        )}
        {signing && (
          <div className="notice busy" role="status">
            <Spinner />
            <div>
              <strong>{t("Đăng nhập trong cửa sổ Claude Code vừa mở.")}</strong>{" "}
              {t("Bấm Enter ở từng bước, chọn tài khoản Claude, rồi đồng ý trên trang web hiện ra. Fuku tự biết khi bạn làm xong.")}
            </div>
            <button onClick={() => setSigning(false)}>{t("Hủy")}</button>
          </div>
        )}
        {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
        {good && (
          <div className="notice good" role="status">
            <Icon name="check" />
            <div>
              {t("Kết nối tốt với {0}", accountName(good, services))}
              {modelName(good) && `, model ${modelName(good)}`}.
            </div>
            {onDone && (
              <button className="primary" onClick={onDone}>
                {t("Bắt đầu")}
              </button>
            )}
          </div>
        )}
      </div>

      {connections.length > 0 && (
        <section className="group" aria-label={t("Đã kết nối")}>
          <h2>{t("Đã kết nối")}</h2>
          <ul className="list ways">
            {connections.map((one, index) => {
              const name = accountName(one, services);
              return (
                <li key={name}>
                  <Brand name={name} />
                  <span>
                    <strong>{name}</strong>
                    <Menu
                      label={t("Đổi model của {0}", name)}
                      className="quiet model"
                      items={() => modelItems(one, (next) => void change(() => (index === 0 ? api.switchConnection(next) : connect(next))))}
                    >
                      {modelName(one) ?? t("Model tự chọn")} <Icon name="down" />
                    </Menu>
                  </span>
                  {index === 0 ? (
                    <span className="muted">{t("Đang dùng")}</span>
                  ) : (
                    <button disabled={Boolean(work)} onClick={() => void change(() => api.switchConnection(one))}>
                      {t("Dùng")}
                    </button>
                  )}
                  <Delete label={t("Bỏ {0}", name)} onDelete={() => void change(() => api.deleteConnection(one))} />
                </li>
              );
            })}
          </ul>
        </section>
      )}

      <fieldset className="group" disabled={Boolean(work) || signing}>
        <h2>{connections.length > 0 ? t("Thêm AI khác") : t("Bạn đang có gì?")}</h2>
        <ul className="list ways">
          {/* Someone who has signed out since then needs the button again. */}
          {(!known(CLAUDE) || (claude && claude !== "ready")) &&
            way(
              "Claude",
              t("Gói Claude"),
              claude === "missing"
                ? t("Cần Claude Code của Anthropic. Fuku cài giúp, không cần quyền quản trị.")
                : t("Pro, Max, Team hoặc Enterprise, đăng nhập trong Claude Code."),
              !claude ? (
                <Spinner />
              ) : claude === "missing" ? (
                <button onClick={() => void install()}>{t("Cài Claude Code")}</button>
              ) : claude === "signed-out" ? (
                <button onClick={() => void attempt("", signInToClaude)}>{t("Đăng nhập")}</button>
              ) : (
                <button className="primary" onClick={() => void attempt("", connectClaude)}>
                  {t("Dùng Claude")}
                </button>
              ),
            )}
          {!known(CHATGPT) &&
            way(
              "ChatGPT",
              t("Gói ChatGPT"),
              t("Cần gói Plus hoặc Pro, tài khoản miễn phí không dùng được. Đăng nhập trên trang của OpenAI, Fuku không thấy mật khẩu."),
              <button onClick={() => void signInToChatGpt()}>{t("Đăng nhập")}</button>,
            )}
          {GIFTS.map((name) => {
            const url = services.find((one) => one.name === name)?.url;
            if (connections.some((one) => one.kind === "server" && one.url === url)) return null;
            return way(
              name,
              t("{0} miễn phí", name),
              name === "OpenRouter"
                ? t("Dùng các model miễn phí, khoảng 50 lượt gọi AI mỗi ngày. Viết một tài liệu dài có thể hết lượt.")
                : t("Dùng model Flash, chỉ cần tài khoản Google. Mỗi ngày có giới hạn lượt dùng."),
              <button onClick={() => setGift(name)}>{t("Hướng dẫn")}</button>,
            );
          })}
          {found?.servers.map((server) => {
            const local: Connection = { kind: "server", api: "openai-chat", url: server.url, model: "", limits: UNKNOWN };
            const model = server.models.find((model) => model.suggested) ?? server.models[0]!;
            if (known(local)) return null;
            return way(
              server.name,
              t("{0} trên máy này", server.name),
              t("Có {0} model. Tài liệu không ra khỏi máy, nhưng model nhỏ viết kém hơn.", server.models.length),
              <button onClick={() => void attempt("", () => connect(withModel(local, model)))}>{t("Dùng")}</button>,
            );
          })}
        </ul>
        <KeyForm key={`${connections.length} ${gift}`} gift={gift} services={services} onWork={setWork} onAttempt={attempt} onConnect={connect} />
      </fieldset>
      {onDone && !good && (
        <div className="actions">
          <button onClick={onDone}>{t("Quay lại")}</button>
        </div>
      )}
    </div>
  );
}

type FormProps = {
  /** Whose free key the user is getting. */
  gift: Gift | null;
  services: Service[];
  onWork: (name: string) => void;
  onAttempt: (name: string, act: () => Promise<unknown>) => Promise<void>;
  onConnect: (connection: Connection, key: string | null) => Promise<boolean>;
};

/** A key is all that is needed. Fuku finds out whose it is and which models there are. */
function KeyForm({ gift, services, onWork, onAttempt, onConnect }: FormProps) {
  const [key, setKey] = useState("");
  /** What the user has chosen. Until then the key tells. */
  const [chosen, setChosen] = useState<string | null>(gift);
  const [server, setServer] = useState<{ url: string; api: Api }>({ url: "", api: "openai-chat" });
  const [model, setModel] = useState("");
  const [context, setContext] = useState("");
  /** Whether the name of the model has to be typed, because the server has no list. */
  const [naming, setNaming] = useState(false);
  const name = chosen ?? serviceOf(key, services)?.name ?? "";
  const service = services.find((one) => one.name === name);
  const other = name === OTHER;

  /** Only as long as the user stays with that service. */
  const given = gift === name ? gift : null;
  const box = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (gift) box.current?.scrollIntoView({ block: "start" });
  }, [gift]);

  const connect = () =>
    onAttempt(t("Đang tải danh sách model…"), async () => {
      const { api: kind, url } = service ?? server;
      const base: Connection = { kind: "server", api: kind, url: url.trim(), model: "", limits: UNKNOWN };
      const typed = model.trim();
      const own = key.trim() || null;
      const models = await api.models(base, own).catch((error: unknown) => {
        if (typed) return [];
        throw error;
      });
      const free = given && !typed ? givenModel(given, models) : undefined;
      if (given && !typed && models.length > 0 && !free) throw t("{0} hiện không có model miễn phí nào dùng được. Hãy thử lại sau hoặc chọn cách kết nối khác.", given);
      const found = free ?? models.find((one) => (typed ? one.id === typed : one.suggested)) ?? (typed ? { ...UNKNOWN, id: typed, name: typed, suggested: false } : null);
      if (!found) {
        setNaming(true);
        throw t("Provider này không cho biết có model nào. Hãy nhập tên model ở dưới rồi thử lại.");
      }
      onWork(t("Đang hỏi thử AI một câu ngắn…"));
      const size = Number(context.replace(/\D/g, "")) || null;
      if (await onConnect(withModel(base, { ...found, context: found.context ?? size }), own)) {
        setKey("");
        setModel("");
      }
    });

  return (
    <form
      ref={box}
      className="card form"
      onSubmit={(event) => {
        event.preventDefault();
        void connect();
      }}
    >
      {given && (
        <div className="gift">
          <h3>{t("Lấy API key {0} miễn phí", given)}</h3>
          <ol className="steps">
            <li>{t("Mở trang của {0}, đăng nhập hoặc tạo tài khoản. Không cần thẻ ngân hàng.", given)}</li>
            <li>{t("Bấm {0}, đặt tên tùy ý, rồi chép API key vừa hiện ra.", given === "OpenRouter" ? "Create Key" : "Create API key")}</li>
            <li>{t("Dán vào ô API key ở dưới rồi bấm Kết nối. Fuku tự chọn model miễn phí.")}</li>
          </ol>
          <p className="muted">{t("Khi dùng miễn phí, nội dung bạn gửi có thể được lưu lại để cải thiện AI. Đừng dùng cho tài liệu mật.")}</p>
          <button type="button" onClick={() => void onAttempt("", () => api.openPage(given))}>
            {t("Mở trang của {0}", given)}
          </button>
        </div>
      )}
      <label>
        API key
        <input type="password" autoComplete="off" value={key} placeholder={t("Dán API key vào đây")} onChange={(event) => setKey(event.target.value)} />
        <span className="muted">{t("API key được cất trong kho khóa của hệ điều hành, không nằm trong file nào.")}</span>
      </label>
      <div className="field">
        <span id="service">
          Provider {!name && <span className="muted">{key ? t("Không nhận ra API key này, hãy chọn") : t("Fuku tự nhận ra khi bạn dán API key")}</span>}
        </span>
        <div className="brands" role="radiogroup" aria-labelledby="service">
          {[...services.map((one) => one.name), OTHER].map((one) => (
            <button key={one} type="button" role="radio" aria-checked={one === name} onClick={() => setChosen(one)}>
              <Brand name={one} /> {one}
            </button>
          ))}
        </div>
      </div>
      {other && (
        <>
          <label>
            Base URL
            <input value={server.url} placeholder="https://ai.congty.vn/v1" onChange={(event) => setServer({ ...server, url: event.target.value })} />
          </label>
          <label>
            {t("Chuẩn API")}
            <select value={server.api} onChange={(event) => setServer({ ...server, api: event.target.value as Api })}>
              <option value="openai-chat">{t("OpenAI Chat Completions (phổ biến nhất)")}</option>
              <option value="openai-responses">OpenAI Responses</option>
              <option value="anthropic">Anthropic Messages</option>
            </select>
          </label>
        </>
      )}
      {(other || naming) && (
        <div className="columns">
          <label>
            Model
            <input value={model} placeholder={naming ? t("Chép đúng tên từ provider") : t("Để trống, Fuku tự chọn")} onChange={(event) => setModel(event.target.value)} />
          </label>
          <label>
            {t("Nhớ được bao nhiêu token")}
            <input inputMode="numeric" value={context} placeholder={t("Để trống nếu không rõ")} onChange={(event) => setContext(event.target.value)} />
          </label>
        </div>
      )}
      <div className="actions">
        <button className="primary" disabled={!name || (other ? !server.url : !key.trim())}>
          {t("Kết nối")}
        </button>
        {service && !given && (
          <button type="button" className="quiet" onClick={() => void onAttempt("", () => api.openPage(service.name))}>
            <Brand name={service.name} /> {t("Lấy API key {0}", service.name)}
          </button>
        )}
      </div>
    </form>
  );
}

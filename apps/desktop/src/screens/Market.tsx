import { t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { Face } from "../brands";
import { api, type Added, type Extension, type Offered } from "../api";
import { fileName, findExtensions, membersOf } from "../logic";
import { Delete, Dialog, Icon, Menu, Problem, Spinner, type IconName } from "../ui";
import { Shelf, Tabs } from "../shelf";

type Kind = Extension["kind"];

export const KINDS: { kind: Kind; name: string; icon: IconName }[] = [
  { kind: "plugin", name: "Plugin", icon: "bundle" },
  { kind: "service", name: "MCP", icon: "connect" },
  { kind: "skill", name: t("Skill"), icon: "skill" },
];

type Way = "folder" | "zip" | "github" | "service" | "library";

type Props = {
  folder: string | null;
  /** A service to begin with. `onOffered` hears that it was opened. */
  offered: Offered | null;
  onOffered: () => void;
  /** Something that has been installed or switched. */
  onChange: () => Promise<unknown>;
};

/** Everything that can be added to Fuku, for the open project or for all of them. */
export function Market({ folder, offered, onOffered, onChange }: Props) {
  const [all, setAll] = useState<Extension[] | null>(null);
  const [mine, setMine] = useState(false);
  const [kind, setKind] = useState<Kind | null>(null);
  const [wanted, setWanted] = useState("");
  const [category, setCategory] = useState("");
  const [shown, setShown] = useState<string | null>(null);
  const [bringing, setBringing] = useState<Way | null>(null);
  /** What the form for an address begins with. */
  const [given, setGiven] = useState<Offered | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  const [done, setDone] = useState("");

  const load = useCallback(async () => setAll(await api.extensions(folder)), [folder]);
  useEffect(() => void load().catch((error) => setProblem(String(error))), [load]);

  useEffect(() => {
    if (!all || !offered) return;
    const known = all.find(({ service }) => service?.place === offered.address);
    if (known) setShown(known.key);
    else {
      setGiven(offered);
      setBringing("service");
    }
    onOffered();
  }, [all, offered, onOffered]);

  /** Does something with one thing, and shows what has become of it. */
  const act = async (key: string, work: () => Promise<unknown>) => {
    setProblem("");
    setDone("");
    setBusy(key);
    try {
      await work();
    } catch (error) {
      setProblem(String(error));
    }
    await Promise.all([load(), onChange()]).catch((error) => setProblem(String(error)));
    setBusy(null);
  };
  const add = (one: Extension, project: string | null) =>
    act(one.key, async () => {
      await api.addExtension(one.key, project);
      const services = [one, ...membersOf(one, all ?? [])].filter((one) => one.kind === "service");
      // Those that anybody may use work at once. The others need the user.
      await Promise.all(services.filter(({ service }) => service?.way === "open" && !service.ready).map(({ key }) => api.connectService(idOf(key), null)));
      if (services.some(({ service }) => service?.way !== "open")) setShown(one.key);
    });
  const added = ({ titles, left_out: left }: Added) => {
    setDone(t("Đã thêm: {0}.{1}", titles.join(", "), left.length > 0 ? t(" Fuku không nhận: {0}.", left.join(", ")) : ""));
    setMine(true);
    setKind(null);
    setWanted("");
  };

  const order = ({ kind }: Extension) => KINDS.findIndex((one) => one.kind === kind);
  const found = findExtensions(all ?? [], { mine, kind, wanted }).sort((a, b) => order(a) - order(b));
  const categories = [...new Set(findExtensions(all ?? [], { mine, kind, wanted: "" }).map((one) => one.category))]
    .filter(Boolean)
    .sort((a, b) => a.localeCompare(b, "vi"));
  // A group that is not in this part of the shop does not hide everything.
  const chosen = categories.includes(category) ? category : "";
  const items = found.filter((one) => !chosen || one.category === chosen);
  const many = (kind: Kind | null) => findExtensions(all ?? [], { mine, kind, wanted }).length;
  const detail = all?.find((one) => one.key === shown);
  const card = (one: Extension) => (
    <Card
      key={one.key}
      one={one}
      folder={folder}
      busy={busy === one.key}
      onOpen={() => setShown(one.key)}
      onAdd={(project) => void add(one, project)}
      onSwitch={(on) => void act(one.key, () => api.switchExtension(one.key, folder, on))}
    />
  );

  return (
    <div className="page fit market">
      <header className="top">
        <div>
          <h1>Marketplace</h1>
          <p className="muted">{t("Skill, MCP và plugin cho AI. Dùng cho riêng dự án này hoặc cho mọi dự án.")}</p>
        </div>
        <Menu
          label={t("Thêm từ nguồn khác")}
          className="other"
          items={[
            { text: t("Từ GitHub"), note: t("Repo công khai có skill hoặc plugin"), icon: "code", act: () => setBringing("github") },
            { text: t("Từ thư mục"), icon: "folder", act: () => setBringing("folder") },
            { text: t("Từ file .zip"), icon: "document", act: () => setBringing("zip") },
            { text: "MCP server", note: t("Kết nối bằng URL, ví dụ MCP server của công ty"), icon: "connect", act: () => setBringing("service") },
            { text: t("Thư mục tham khảo"), note: t("Một thư mục ngoài dự án mà AI được đọc"), icon: "library", act: () => setBringing("library") },
          ]}
        >
          <Icon name="attach" /> {t("Thêm từ nguồn khác")}
        </Menu>
      </header>
      <div className="filters">
        <Tabs
          label={t("Phần của Marketplace")}
          chosen={mine ? "mine" : "shop"}
          onChoose={(part) => setMine(part === "mine")}
          tabs={[
            { id: "shop", name: t("Khám phá") },
            { id: "mine", name: t("Đã cài"), count: all?.filter((one) => one.installed && one.origin !== "built-in").length },
          ]}
        />
        <Tabs
          label={t("Loại")}
          chosen={kind ?? "all"}
          onChoose={(kind) => setKind(kind === "all" ? null : kind)}
          tabs={[{ id: "all" as const, name: t("Tất cả"), count: many(null) }, ...KINDS.map(({ kind, name }) => ({ id: kind, name, count: many(kind) }))]}
        />
      </div>
      <div className="filters">
        <input
          type="search"
          aria-label={t("Tìm trong Marketplace")}
          placeholder={t("Tìm theo tên hoặc việc cần làm")}
          value={wanted}
          onChange={(event) => setWanted(event.target.value)}
        />
        <select aria-label={t("Nhóm")} value={chosen} onChange={(event) => setCategory(event.target.value)}>
          <option value="">{t("Mọi nhóm")}</option>
          {categories.map((one) => (
            <option key={one}>{one}</option>
          ))}
        </select>
      </div>
      {problem && !detail && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {done && (
        <div className="notice good" role="status">
          <div>{done}</div>
        </div>
      )}
      {!all ? (
        <p className="loading" role="status">
          <Spinner /> {t("Đang mở kho…")}
        </p>
      ) : items.length === 0 ? (
        <p className="muted">{mine && !wanted ? t("Chưa cài thêm gì. Chọn Khám phá để xem Marketplace.") : t("Không tìm thấy. Thử từ khác, hoặc thêm từ nguồn khác.")}</p>
      ) : (
        <Shelf key={[mine, kind, wanted, chosen].join("|")} label="Marketplace" items={items} keyOf={(one) => one.key} width={290} height={112}>
          {card}
        </Shelf>
      )}
      {detail && (
        <Detail
          key={detail.key}
          one={detail}
          all={all!}
          folder={folder}
          busy={busy !== null}
          problem={problem}
          onProblem={setProblem}
          onAct={(work) => act(detail.key, work)}
          onAdd={(project) => void add(detail, project)}
          onOpen={(key) => {
            setProblem("");
            setShown(key);
          }}
          onClose={() => {
            setProblem("");
            setShown(null);
          }}
        />
      )}
      {bringing && (
        <Bring
          way={bringing}
          folder={folder}
          given={given}
          onClose={() => {
            setBringing(null);
            setGiven(null);
          }}
          onDone={async (result) => {
            setBringing(null);
            setGiven(null);
            await Promise.all([load(), onChange()]);
            if (typeof result === "string") setShown(result);
            else added(result);
          }}
        />
      )}
    </div>
  );
}

const idOf = (key: string) => key.slice(key.indexOf("/") + 1);

/** Who made it, in a few words. */
const maker = ({ origin, author }: Extension) => (origin === "built-in" ? t("Có sẵn") : author || (origin === "fuku" ? "Fuku" : t("Bạn thêm")));

const needs = ({ installed, service }: Extension) => installed && service && !service.ready;

type AddProps = { one: Extension; folder: string | null; busy: boolean; onAdd: (project: string | null) => void };

/** Asks where it is to be used. */
function Add({ one, folder, busy, onAdd }: AddProps) {
  if (busy) return <Spinner />;
  const everywhere = { text: t("Mọi dự án"), note: t("Từng dự án vẫn tắt được"), act: () => onAdd(null) };
  const here = folder && { text: t("Chỉ dự án này"), note: fileName(folder), act: () => onAdd(folder) };
  return (
    <Menu label={t("Thêm {0}", one.title)} className="add" items={here ? [here, everywhere] : [everywhere]}>
      {t("Thêm")}
    </Menu>
  );
}

type CardProps = AddProps & { onOpen: () => void; onSwitch: (on: boolean) => void };

function Card({ one, folder, busy, onOpen, onAdd, onSwitch }: CardProps) {
  return (
    <article className="ware" aria-label={one.title}>
      <header>
        <button className="open" onClick={onOpen}>
          <Face one={one} />
          <span>
            <strong title={one.title}>{one.title}</strong>
            <span className="muted">{[maker(one), one.installed && !needs(one) ? where(one, folder) : one.category].filter(Boolean).join(" · ")}</span>
          </span>
        </button>
        {!one.installed ? (
          <Add one={one} folder={folder} busy={busy} onAdd={onAdd} />
        ) : busy ? (
          <Spinner />
        ) : needs(one) ? (
          <button onClick={onOpen}>{t("Kết nối")}</button>
        ) : (
          <label className="switch" title={folder ? t("Dùng trong dự án này") : t("Dùng ở mọi dự án")}>
            <input
              type="checkbox"
              role="switch"
              aria-label={t("Dùng {0}{1}", one.title, folder ? t(" trong dự án này") : t(" ở mọi dự án"))}
              checked={folder ? one.on : one.everywhere}
              onChange={(event) => onSwitch(event.target.checked)}
            />
          </label>
        )}
      </header>
      <p className="muted" title={one.description}>
        {one.description}
      </p>
    </article>
  );
}

/** Which projects use it. */
function where({ on, everywhere }: Extension, folder: string | null): string {
  if (!folder) return everywhere ? t("Mọi dự án") : t("Chỉ dự án đã chọn");
  if (on) return everywhere ? t("Mọi dự án") : t("Chỉ dự án này");
  return everywhere ? t("Tắt ở dự án này") : t("Đang tắt");
}

type DetailProps = AddProps & {
  all: Extension[];
  problem: string;
  onProblem: (problem: string) => void;
  onAct: (work: () => Promise<unknown>) => Promise<void>;
  onOpen: (key: string) => void;
  onClose: () => void;
};

function Detail({ one, all, folder, busy, problem, onProblem, onAct, onAdd, onOpen, onClose }: DetailProps) {
  const members = membersOf(one, all);
  const kind = KINDS.find(({ kind }) => kind === one.kind)!.name;
  return (
    <Dialog title={one.title} onClose={onClose}>
      <p className="muted">{[kind, maker(one), one.licence].filter(Boolean).join(" · ")}</p>
      {one.description && <p>{one.description}</p>}
      {problem && <Problem onClose={() => onProblem("")}>{problem}</Problem>}
      {one.service && <Service one={one} busy={busy} onAct={onAct} />}
      {members.length > 0 && (
        <ul className="list members">
          {members.map((member) => (
            <li key={member.key}>
              <button className="open" onClick={() => onOpen(member.key)}>
                <Face one={member} />
                <span>
                  <strong>{member.title}</strong>
                  <span className="muted">{member.description}</span>
                </span>
                {needs(member) && <span className="tag warn">{t("Cần kết nối")}</span>}
              </button>
            </li>
          ))}
        </ul>
      )}
      {one.installed && (
        <ul className="list options">
          {folder && (
            <li>
              <Toggle
                title={t("Dùng trong {0}", fileName(folder))}
                note={t("Chỉ đổi ở dự án đang mở.")}
                on={one.on}
                busy={busy}
                onChange={(on) => void onAct(() => api.switchExtension(one.key, folder, on))}
              />
            </li>
          )}
          <li>
            <Toggle
              title={t("Dùng ở mọi dự án")}
              note={t("Đổi ở đây thì áp dụng lại cho tất cả dự án.")}
              on={one.everywhere}
              busy={busy}
              onChange={(on) =>
                void onAct(async () => {
                  await api.switchExtension(one.key, null, on);
                  // The open project keeps what the user sees.
                  if (folder && !on && one.on) await api.switchExtension(one.key, folder, true);
                })
              }
            />
          </li>
        </ul>
      )}
      <div className="actions">
        {!one.installed && <Add one={one} folder={folder} busy={busy} onAdd={onAdd} />}
        {one.page && (
          <button onClick={() => void api.openExtension(one.key).catch((error) => onProblem(String(error)))}>
            <Icon name="read" /> {t("Xem trang gốc")}
          </button>
        )}
        {one.installed && one.origin !== "built-in" && (
          <Delete
            label={t("Gỡ {0}", one.title)}
            text={t("Gỡ")}
            sure={one.kind === "plugin" ? t("Gỡ cả bộ?") : t("Gỡ hẳn?")}
            onDelete={() => void onAct(() => api.removeExtension(one.key)).then(onClose)}
          />
        )}
        <button className="quiet end" onClick={onClose}>
          {t("Đóng")}
        </button>
      </div>
    </Dialog>
  );
}

type ToggleProps = { title: string; note: string; on: boolean; busy?: boolean; onChange: (on: boolean) => void };

function Toggle({ title, note, on, busy, onChange }: ToggleProps) {
  return (
    <label className="switch">
      <span className="said">
        <strong>{title}</strong>
        {note && <span className="muted">{note}</span>}
      </span>
      <input type="checkbox" role="switch" checked={on} disabled={busy} onChange={(event) => onChange(event.target.checked)} />
    </label>
  );
}

/** The connection of a service, and what the AI may do with it. */
function Service({ one, busy, onAct }: { one: Extension; busy: boolean; onAct: DetailProps["onAct"] }) {
  const { place, way, ready, abilities, allowed, client, writes } = one.service!;
  const id = idOf(one.key);
  const [key, setKey] = useState("");
  const [locked, setLocked] = useState(way !== "open");
  /** Whether the service has refused what worked before. */
  const [refused, setRefused] = useState(false);
  const [signing, setSigning] = useState(false);
  /** Whether the user has to bring a client, or wants to bring another. */
  const [bringing, setBringing] = useState(client?.kept === false);
  const waiting = useRef(false);
  // The first time it is opened, it may simply work.
  const tried = useRef(false);
  const connect = useCallback(
    (key: string | null) =>
      onAct(async () => {
        const locked = (await api.connectService(id, key)) === "locked";
        setLocked(locked);
        setRefused(locked);
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [id],
  );
  useEffect(() => {
    if (!one.installed || ready || way !== "open" || tried.current) return;
    tried.current = true;
    void connect(null);
  }, [connect, one.installed, ready, way]);
  // Nobody waits for the browser any more when this is closed.
  useEffect(() => () => void (waiting.current && api.cancel()), []);

  if (way === "library") {
    return (
      <p className="muted">
        <Icon name="folder" /> {place}
      </p>
    );
  }
  const host = new URL(place).host;
  const signIn = () => {
    waiting.current = true;
    setSigning(true);
    const work = async () => {
      const end = await api.signInService(id);
      if (end === "done") setRefused(false);
      if (end === "needs-client") setBringing(true);
    };
    void onAct(work).finally(() => {
      waiting.current = false;
      setSigning(false);
    });
  };
  return (
    <>
      <p className="notice">
        <span>
          {t("Điều AI tra cứu ở đây được gửi tới")} <strong>{host}</strong>
          {t(". Fuku dặn AI chỉ gửi từ khóa cần tìm, nhưng đừng bật cho dự án không được phép gửi thông tin ra ngoài.")}
        </span>
      </p>
      {one.installed && (!ready || refused) && (
        <div className="state">
          {signing ? (
            <p className="loading" role="status">
              <Spinner /> {t("Hãy đăng nhập trên trang vừa mở trong trình duyệt…")}
              <button className="quiet" onClick={() => void api.cancel()}>
                {t("Hủy")}
              </button>
            </p>
          ) : bringing && locked ? (
            <ClientForm
              one={one}
              busy={busy}
              onCancel={client?.kept ? () => setBringing(false) : undefined}
              onDone={(client, secret) =>
                onAct(async () => {
                  await api.bringClient(id, client, secret);
                  setBringing(false);
                })
              }
            />
          ) : (
            <div className="actions">
              {locked && (
                <button className="primary" disabled={busy} onClick={signIn}>
                  {t("Đăng nhập bằng trình duyệt")}
                </button>
              )}
              {locked && client?.kept && (
                <button className="quiet" disabled={busy} onClick={() => setBringing(true)}>
                  {t("Đổi Client ID")}
                </button>
              )}
              {!locked && (
                <button className="primary" disabled={busy} onClick={() => void connect(null)}>
                  {busy ? t("Đang kết nối…") : t("Kết nối")}
                </button>
              )}
            </div>
          )}
          {client?.shared && !signing && !bringing && (
            <Toggle
              title={t("Cho phép cả sửa và tạo")}
              note={t("Tắt thì Fuku chỉ xin quyền đọc. Bật thì AI được dặn hỏi bạn trước mỗi lần sửa.")}
              on={writes}
              busy={busy}
              onChange={(on) => void onAct(() => api.letServiceWrite(id, on))}
            />
          )}
          {locked && one.origin === "own" && !signing && (
            <form
              className="actions"
              onSubmit={(event) => {
                event.preventDefault();
                void connect(key);
              }}
            >
              <input type="password" aria-label="Access token" placeholder={t("Hoặc dán access token")} value={key} onChange={(event) => setKey(event.target.value)} />
              <button disabled={busy || !key.trim()}>{t("Dùng token")}</button>
            </form>
          )}
        </div>
      )}
      {one.installed && ready && (
        <section className="group" aria-label={t("AI được làm gì")}>
          <div className="title">
            <h2>{t("AI được làm gì ở đây")}</h2>
            {client && !refused && (
              <button
                className="quiet"
                disabled={busy}
                title={t("Đổi tài khoản, Client ID hoặc quyền")}
                onClick={() => {
                  setLocked(true);
                  setRefused(true);
                }}
              >
                {t("Đăng nhập lại")}
              </button>
            )}
            <button className="quiet" disabled={busy} title={t("Hỏi lại MCP server xem có gì mới")} onClick={() => void connect(null)}>
              <Icon name="retry" /> {t("Kiểm tra lại")}
            </button>
          </div>
          <ul className="list options abilities">
            {[...abilities]
              .sort((a, b) => Number(b.reads) - Number(a.reads))
              .map(({ name, title, description, reads }) => (
                <li key={name} title={description}>
                  <Toggle
                    title={title}
                    note={reads ? t("Chỉ đọc") : t("Có thể thay đổi dữ liệu trên dịch vụ. AI được dặn hỏi bạn trước.")}
                    on={allowed.includes(name)}
                    busy={busy}
                    onChange={(on) => void onAct(() => api.allowAbility(id, name, on))}
                  />
                </li>
              ))}
          </ul>
        </section>
      )}
    </>
  );
}

/** Where the browser comes back to, as in `sign_in.rs`. */
const COMES_BACK_TO = "http://127.0.0.1:41873/callback";

type ClientProps = { one: Extension; busy: boolean; onCancel?: () => void; onDone: (client: string, secret: string) => void };

/** Asks for the client that some services want to see. */
function ClientForm({ one, busy, onCancel, onDone }: ClientProps) {
  const [client, setClient] = useState("");
  const [secret, setSecret] = useState("");
  return (
    <form
      className="bring"
      onSubmit={(event) => {
        event.preventDefault();
        onDone(client, secret);
      }}
    >
      {one.service!.client?.shared ? (
        <>
          <p>{t("Google cần một Client ID (OAuth client) của riêng bạn. Chỉ làm một lần, dùng chung cho Google Docs và Google Drive.")}</p>
          <ol className="steps">
            <li>
              <button type="button" onClick={() => void api.openExtension(one.key)}>
                <Icon name="read" /> {t("Mở trang hướng dẫn của Google")}
              </button>{" "}
              {t("rồi chọn cách thiết lập nhanh cho cá nhân (Quick setup).")}
            </li>
            <li>
              {t("Chọn Google Docs và Google Drive, loại ứng dụng")} <strong>Desktop</strong>
              {t(". Nếu trang hỏi, bật “Use this client for an AI-powered agent”.")}
            </li>
            <li>{t("Chép Client ID và Client secret vào đây.")}</li>
          </ol>
          <p className="muted">{t("Tài khoản công ty có thể cần quản trị viên cho phép.")}</p>
        </>
      ) : (
        <p>
          {t("MCP server này không cho Fuku tự đăng ký. Hãy tạo OAuth client trên trang của dịch vụ hoặc xin quản trị viên, với redirect URI là")}{" "}
          <code>{COMES_BACK_TO}</code>.
        </p>
      )}
      <label>
        Client ID
        <input value={client} placeholder={t("Hoặc dán cả nội dung file JSON đã tải")} onChange={(event) => setClient(event.target.value)} />
      </label>
      <label>
        Client secret
        <input type="password" value={secret} onChange={(event) => setSecret(event.target.value)} />
      </label>
      <div className="actions">
        <button className="primary" disabled={busy || !client.trim()}>
          {t("Lưu và tiếp tục")}
        </button>
        {onCancel && (
          <button type="button" className="quiet" onClick={onCancel}>
            {t("Hủy")}
          </button>
        )}
      </div>
    </form>
  );
}

const TITLES: Record<Way, string> = {
  github: t("Thêm từ GitHub"),
  folder: t("Thêm từ thư mục"),
  zip: t("Thêm từ file .zip"),
  service: t("Thêm MCP server"),
  library: t("Thư mục tham khảo"),
};

const ABOUT: Record<Way, ReactNode> = {
  github: t("Dán URL một repo GitHub công khai, hoặc một thư mục trong repo đó."),
  folder: t("Chọn thư mục có file SKILL.md, hoặc một plugin theo dạng của Claude Code."),
  zip: t("Chọn file .zip có SKILL.md bên trong, ví dụ file đồng nghiệp chia sẻ từ Fuku."),
  service: t("Dành cho MCP server có URL riêng, ví dụ của công ty bạn."),
  library: t("AI được đọc, tìm và trích nguồn trong thư mục này ở những dự án bạn chọn, ví dụ quy định và mẫu tài liệu chung. AI không sửa được gì."),
};

type BringProps = { way: Way; folder: string | null; given: Offered | null; onClose: () => void; onDone: (result: Added | string) => Promise<void> };

/** Adds something that is not in the catalogue. */
function Bring({ way, folder, given, onClose, onDone }: BringProps) {
  const [here, setHere] = useState(Boolean(folder));
  const [address, setAddress] = useState(given?.address ?? "");
  const [title, setTitle] = useState(given?.title ?? "");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const picks = way === "folder" || way === "zip" || way === "library";
  const project = here ? folder : null;

  const add = async (): Promise<Added | string | null> => {
    if (way === "github") return api.addFromGithub(address, project);
    if (way === "service") return api.addService(title, address, project);
    const from = await open(way === "zip" ? { filters: [{ name: t("Bộ skill"), extensions: ["zip"] }] } : { directory: true });
    if (!from) return null;
    return way === "library" ? api.addLibrary(from, project) : api.addFiles(from, project);
  };
  const go = async () => {
    setProblem("");
    setBusy(true);
    try {
      const result = await add();
      if (result !== null) return await onDone(result);
    } catch (error) {
      setProblem(String(error));
    }
    setBusy(false);
  };
  return (
    <Dialog title={TITLES[way]} onClose={onClose}>
      <form
        className="bring"
        onSubmit={(event) => {
          event.preventDefault();
          void go();
        }}
      >
        <p className="muted">{ABOUT[way]}</p>
        {way === "service" && (
          <label>
            {t("Tên")}
            <input value={title} placeholder={t("Ví dụ: Tra cứu nội bộ")} onChange={(event) => setTitle(event.target.value)} />
          </label>
        )}
        {!picks && (
          <label>
            URL
            <input
              value={address}
              placeholder={way === "github" ? "https://github.com/tac-gia/ten-repo" : "https://mcp.congty.vn/mcp"}
              onChange={(event) => setAddress(event.target.value)}
            />
          </label>
        )}
        {folder && (
          <div className="roles" role="radiogroup" aria-label={t("Dùng ở đâu")}>
            <button type="button" role="radio" aria-checked={here} onClick={() => setHere(true)}>
              {t("Chỉ dự án này")}
            </button>
            <button type="button" role="radio" aria-checked={!here} onClick={() => setHere(false)}>
              {t("Mọi dự án")}
            </button>
          </div>
        )}
        {way !== "library" && (
          <p className="notice">
            <Icon name="warning" />
            <span>
              {t("Chỉ thêm từ nơi bạn tin. {0}", way === "service" ? t("MCP server sẽ nhận được điều AI tra cứu ở đó.") : t("Skill là lời hướng dẫn mà AI sẽ làm theo."))}
            </span>
          </p>
        )}
        {problem && <Problem>{problem}</Problem>}
        <div className="actions">
          <button className="primary" disabled={busy || (!picks && !address.trim()) || (way === "service" && !title.trim())}>
            {busy ? t("Đang thêm…") : picks ? (way === "zip" ? t("Chọn file") : t("Chọn thư mục")) : t("Thêm")}
          </button>
          <button type="button" className="quiet" onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

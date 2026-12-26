import { LOCALE, t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Taken, type Usage } from "../api";
import { costs, fileName, lasted, LIMITS, recent, resets, sharedBy, spans, tokens, total, usageTable, type Price, type Span } from "../logic";
import { askWhere, type Settings } from "../settings";
import { Delete, Icon } from "../ui";

const PERIODS: [number, string][] = [
  [1, t("Hôm nay")],
  [7, t("7 ngày")],
  [30, t("30 ngày")],
  [90, t("90 ngày")],
  [365, t("1 năm")],
];
const SERIES = [
  ["fresh", t("Input mới")],
  ["cached", t("Cache (rẻ hơn)")],
  ["output", "Output"],
] as const;
const BUDGETS: [number, string][] = [
  [0, t("Không cảnh báo")],
  ...[200_000, 500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000].map((one): [number, string] => [one, t("{0} token mỗi ngày", tokens(one))]),
];
const UNNAMED = t("Không rõ");
const money = (sum: number) => `$${sum.toLocaleString(LOCALE, { minimumFractionDigits: 2, maximumFractionDigits: sum < 1 ? 3 : 2 })}`;

type Props = {
  settings: Settings;
  onChange: (next: Partial<Settings>) => void;
  onProblem: (problem: string) => void;
  onDone: (done: string) => void;
};

/** What the AI has taken on this computer, by day, model and project. */
export function UsagePage({ settings, onChange, onProblem, onDone }: Props) {
  const [used, setUsed] = useState<Usage | null>(null);
  const [days, setDays] = useState(7);
  const load = () => void api.usage().then(setUsed, (error) => onProblem(String(error)));
  useEffect(load, []);
  if (!used) return null;
  const answers = recent(used.answers, days);
  const all = total(answers);
  const { sum, missing } = costs(answers, settings.prices);
  const models = sharedBy(answers, (one) => one.model || UNNAMED);
  const attempt = (work: () => Promise<unknown>) => work().catch((error: unknown) => onProblem(String(error)));

  const tile = (name: string, value: string, note: string) => (
    <div>
      <span className="muted">{name}</span>
      <strong>{value}</strong>
      <span className="muted">{note}</span>
    </div>
  );
  return (
    <>
      {used.limits.length > 0 && (
        <section className="group" aria-label={t("Hạn mức của gói")}>
          <h2>{t("Hạn mức của gói Claude")}</h2>
          <div className="card limits">
            {used.limits.map(({ period, used, resets: until }) => (
              <div key={period}>
                <span>
                  {t("Đã dùng")} <strong>{Math.round(used * 100)}%</strong> {LIMITS[period]}
                </span>
                <progress value={used} aria-label={LIMITS[period]} />
                <span className="muted">{t("Đặt lại {0}", resets(until))}</span>
              </div>
            ))}
          </div>
        </section>
      )}
      <section className="group" aria-label={t("Mức sử dụng AI")}>
        <div className="title">
          <div className="roles" role="radiogroup" aria-label={t("Khoảng thời gian")}>
            {PERIODS.map(([one, name]) => (
              <button key={one} role="radio" aria-checked={one === days} onClick={() => setDays(one)}>
                {name}
              </button>
            ))}
          </div>
          <button
            className="quiet"
            disabled={answers.length === 0}
            onClick={() =>
              void attempt(async () => {
                const file = await askWhere(t("Mức sử dụng AI.csv"), t("Bảng tính CSV"));
                if (!file) return;
                await api.saveTable(file, usageTable(answers));
                onDone(t("Đã lưu {0}.", fileName(file)));
              })
            }
          >
            <Icon name="export" /> {t("Xuất CSV")}
          </button>
        </div>
        {answers.length === 0 ? (
          <p className="muted">{t("Chưa có câu trả lời nào trong thời gian này.")}</p>
        ) : (
          <>
            <div className="card tiles">
              {tile(t("Tổng token"), tokens(all.input + all.output), t("{0} câu trả lời", answers.length))}
              {tile(
                "Input",
                tokens(all.input),
                all.cached > 0 ? t("{0}% từ cache, rẻ hơn", Math.round((all.cached / all.input) * 100)) : t("gồm hội thoại, file, hướng dẫn"),
              )}
              {tile("Output", tokens(all.output), t("gồm cả thinking"))}
              {tile(
                t("Chi phí ước tính"),
                missing.length === models.length ? "–" : money(sum),
                missing.length > 0
                  ? missing.length === models.length
                    ? t("nhập giá model ở dưới")
                    : t("chưa gồm {0} model chưa có giá", missing.length)
                  : t("theo giá bạn nhập"),
              )}
            </div>
            <Chart
              key={days}
              spans={days === 1 ? spans(used.answers, 7) : spans(used.answers, days)}
              title={days === 1 ? t("Token 7 ngày gần đây") : t("Token theo thời gian")}
            />
            <Shares title={t("Theo model")} rows={models} all={all.input + all.output} />
            <Shares title={t("Theo dự án")} rows={sharedBy(answers, (one) => one.project || UNNAMED)} all={all.input + all.output} />
            <Costly answers={answers} />
          </>
        )}
      </section>

      <Prices names={sharedBy(used.answers, (one) => one.model).map((one) => one.name)} prices={settings.prices} onChange={(prices) => onChange({ prices })} />

      <section className="group">
        <h2>{t("Theo dõi")}</h2>
        <ul className="list options">
          <li>
            <span className="said">
              <strong>{t("Cảnh báo khi dùng nhiều")}</strong>
              <span className="muted">{t("Báo dưới ô nhập khi tổng token trong ngày vượt mức này. Fuku không tự dừng AI.")}</span>
            </span>
            <select aria-label={t("Cảnh báo khi dùng nhiều")} value={settings.budget} onChange={(event) => onChange({ budget: Number(event.target.value) })}>
              {BUDGETS.map(([value, name]) => (
                <option key={value} value={value}>
                  {name}
                </option>
              ))}
            </select>
          </li>
          <li>
            <span className="said">
              <strong>{t("Lịch sử mức sử dụng")}</strong>
              <span className="muted">{t("Lưu trên máy này trong một năm.")}</span>
            </span>
            <Delete
              text={t("Xóa")}
              label={t("Xóa lịch sử mức sử dụng")}
              onDelete={() =>
                void attempt(async () => {
                  await api.forgetUsage();
                  load();
                  onDone(t("Đã xóa lịch sử mức sử dụng."));
                })
              }
            />
          </li>
        </ul>
      </section>
      <p className="muted">
        {t(
          "Token là đơn vị tính chữ của AI, một chữ tiếng Việt thường tốn 1 đến 3 token. Số liệu do AI báo về. Câu trả lời bị dừng giữa chừng chỉ được tính với gói Claude, vì các AI khác chỉ báo khi làm xong. Phần thu gọn hội thoại cũng được tính.",
        )}
      </p>
    </>
  );
}

/** A round number above the highest bar. */
function top(most: number): number {
  const power = 10 ** Math.floor(Math.log10(Math.max(most, 1)));
  return [1, 2, 5, 10].map((one) => one * power).find((one) => one >= most)!;
}

const parts = ({ spent }: Span) => ({ fresh: spent.input - spent.cached, cached: spent.cached, output: spent.output });

/** Bars of what was taken, one for each day, week or month. */
function Chart({ spans, title }: { spans: Span[]; title: string }) {
  const [at, setAt] = useState<number | null>(null);
  const high = top(Math.max(...spans.map(({ spent }) => spent.input + spent.output)));
  const every = Math.ceil(spans.length / 8);
  const marked = at === null ? null : spans[at]!;
  return (
    <figure className="card chart">
      <figcaption>
        <strong>{title}</strong>
        <span className="legend">
          {SERIES.map(([key, name]) => (
            <span key={key}>
              <i data-series={key} /> {name}
            </span>
          ))}
        </span>
      </figcaption>
      <div className="plot" onMouseLeave={() => setAt(null)}>
        {[1, 0.5, 0].map((share) => (
          <span key={share} className="grid-line" style={{ bottom: `${share * 100}%` }}>
            <span>{tokens(high * share)}</span>
          </span>
        ))}
        <div className="bars">
          {spans.map((span, index) => {
            const own = parts(span);
            const sum = span.spent.input + span.spent.output;
            return (
              <div
                key={index}
                className={index === at ? "bar-slot on" : "bar-slot"}
                tabIndex={sum > 0 ? 0 : undefined}
                aria-label={`${span.full}: ${tokens(sum)} token`}
                onMouseEnter={() => setAt(index)}
                onFocus={() => setAt(index)}
                onBlur={() => setAt(null)}
              >
                <div className="bar-stack" style={{ height: `${(sum / high) * 100}%` }}>
                  {[...SERIES].reverse().map(([key]) => own[key] > 0 && <i key={key} data-series={key} style={{ flexGrow: own[key] }} />)}
                </div>
              </div>
            );
          })}
        </div>
        {marked && at !== null && (
          <div
            className="tip"
            style={at < spans.length / 2 ? { left: `calc(44px + ${((at + 1) / spans.length) * 90}%)` } : { right: `${((spans.length - at) / spans.length) * 92}%` }}
          >
            <strong>{marked.full}</strong>
            {SERIES.map(([key, name]) => (
              <span key={key}>
                <i data-series={key} /> {name} <b>{tokens(parts(marked)[key])}</b>
              </span>
            ))}
            <span className="muted">{t("{0} câu trả lời", marked.answers)}</span>
          </div>
        )}
      </div>
      <div className="names">
        {spans.map((span, index) => (
          <span key={index}>{index % every === 0 && span.name}</span>
        ))}
      </div>
      <details>
        <summary>{t("Xem bảng số")}</summary>
        <table className="figures">
          <thead>
            <tr>
              <th>{t("Thời gian")}</th>
              <th>{t("Input mới")}</th>
              <th>Cache</th>
              <th>Output</th>
              <th>{t("Câu trả lời§many")}</th>
            </tr>
          </thead>
          <tbody>
            {spans
              .filter((span) => span.answers > 0)
              .map((span) => (
                <tr key={span.full}>
                  <th>{span.full}</th>
                  <td>{tokens(parts(span).fresh)}</td>
                  <td>{tokens(parts(span).cached)}</td>
                  <td>{tokens(parts(span).output)}</td>
                  <td>{span.answers}</td>
                </tr>
              ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}

const MOST_ROWS = 8;

function Shares({ title, rows, all }: { title: string; rows: ReturnType<typeof sharedBy>; all: number }) {
  return (
    <div className="card wide">
      <table className="figures">
        <thead>
          <tr>
            <th>{title}</th>
            <th>{t("Câu trả lời§many")}</th>
            <th>Input</th>
            <th>Output</th>
            <th>{t("Tỷ lệ")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.slice(0, MOST_ROWS).map(({ name, spent, answers }) => (
            <tr key={name}>
              <th title={name}>{name}</th>
              <td>{answers}</td>
              <td>{tokens(spent.input)}</td>
              <td>{tokens(spent.output)}</td>
              <td>{Math.round(((spent.input + spent.output) / Math.max(all, 1)) * 100)}%</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** The answers that took the most, which is where there is something to save. */
function Costly({ answers }: { answers: Taken[] }) {
  const most = [...answers].sort((a, b) => b.input + b.output - a.input - a.output).slice(0, 5);
  return (
    <div className="card wide">
      <table className="figures">
        <thead>
          <tr>
            <th>{t("Câu trả lời tốn nhất")}</th>
            <th>Input</th>
            <th>Output</th>
            <th>{t("Lượt gọi")}</th>
            <th>{t("Thời gian")}</th>
          </tr>
        </thead>
        <tbody>
          {most.map((one, index) => (
            <tr key={index}>
              <th>
                {new Date(one.time * 1000).toLocaleString(LOCALE, { day: "numeric", month: "numeric", hour: "2-digit", minute: "2-digit" })}
                <span className="muted"> {[one.project, one.model].filter(Boolean).join(", ")}</span>
              </th>
              <td>{tokens(one.input)}</td>
              <td>{tokens(one.output)}</td>
              <td>{one.calls || "–"}</td>
              <td>{one.seconds ? lasted(one.seconds) : "–"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** What the user pays for each model. Fuku does not know, as prices change and differ between services. */
function Prices({ names, prices, onChange }: { names: string[]; prices: Record<string, Price>; onChange: (prices: Record<string, Price>) => void }) {
  const known = names.filter(Boolean);
  if (known.length === 0) return null;
  const change = (name: string, part: keyof Price, text: string) => {
    const value = Number(text.replace(",", "."));
    if (!Number.isFinite(value) || value < 0) return;
    const next = { input: 0, cached: 0, output: 0, ...prices[name], [part]: value };
    const { [name]: _, ...rest } = prices;
    onChange(next.input || next.cached || next.output ? { ...prices, [name]: next } : rest);
  };
  return (
    <section className="group" aria-label={t("Giá model")}>
      <h2>{t("Giá model")}</h2>
      <p className="muted">
        {t(
          "Đô la cho 1M token, xem ở trang giá của provider bạn dùng. Gói trả theo tháng như Claude Pro không tính theo token nên có thể để trống. Ô Cache để trống thì tính bằng giá Input.",
        )}
      </p>
      <div className="card wide">
        <table className="figures prices">
          <thead>
            <tr>
              <th>Model</th>
              <th>Input</th>
              <th>Cache</th>
              <th>Output</th>
            </tr>
          </thead>
          <tbody>
            {known.map((name) => (
              <tr key={name}>
                <th title={name}>{name}</th>
                {(["input", "cached", "output"] as const).map((part) => (
                  <td key={part}>
                    <input
                      inputMode="decimal"
                      aria-label={`${name}: ${{ input: "input", cached: "cache", output: "output" }[part]}`}
                      placeholder="0"
                      defaultValue={prices[name]?.[part] || ""}
                      onBlur={(event) => change(name, part, event.target.value)}
                    />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

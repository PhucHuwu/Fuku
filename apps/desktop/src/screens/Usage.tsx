import { useEffect, useState } from "react";
import { api, type Taken, type Usage } from "../api";
import { costs, fileName, lasted, LIMITS, recent, resets, sharedBy, spans, tokens, total, usageTable, type Price, type Span } from "../logic";
import { askWhere, type Settings } from "../settings";
import { Delete, Icon } from "../ui";

const PERIODS: [number, string][] = [
  [1, "Hôm nay"],
  [7, "7 ngày"],
  [30, "30 ngày"],
  [90, "90 ngày"],
  [365, "1 năm"],
];
const SERIES = [
  ["fresh", "Đọc mới"],
  ["cached", "Đọc lại (rẻ hơn)"],
  ["output", "Viết ra"],
] as const;
const BUDGETS: [number, string][] = [
  [0, "Không cảnh báo"],
  ...[200_000, 500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000].map((one): [number, string] => [one, `${tokens(one)} token mỗi ngày`]),
];
const UNNAMED = "Không rõ";
const money = (sum: number) => `$${sum.toLocaleString("vi-VN", { minimumFractionDigits: 2, maximumFractionDigits: sum < 1 ? 3 : 2 })}`;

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
        <section className="group" aria-label="Hạn mức của gói">
          <h2>Hạn mức của gói Claude</h2>
          <div className="card limits">
            {used.limits.map(({ period, used, resets: until }) => (
              <div key={period}>
                <span>
                  Đã dùng <strong>{Math.round(used * 100)}%</strong> {LIMITS[period]}
                </span>
                <progress value={used} aria-label={LIMITS[period]} />
                <span className="muted">Đặt lại {resets(until)}</span>
              </div>
            ))}
          </div>
        </section>
      )}
      <section className="group" aria-label="Mức sử dụng AI">
        <div className="title">
          <div className="roles" role="radiogroup" aria-label="Khoảng thời gian">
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
                const file = await askWhere("Mức sử dụng AI.csv", "Bảng tính CSV");
                if (!file) return;
                await api.saveTable(file, usageTable(answers));
                onDone(`Đã lưu ${fileName(file)}.`);
              })
            }
          >
            <Icon name="export" /> Xuất CSV
          </button>
        </div>
        {answers.length === 0 ? (
          <p className="muted">Chưa có câu trả lời nào trong thời gian này.</p>
        ) : (
          <>
            <div className="card tiles">
              {tile("Tổng token", tokens(all.input + all.output), `${answers.length} câu trả lời`)}
              {tile(
                "Đọc vào",
                tokens(all.input),
                all.cached > 0 ? `${Math.round((all.cached / all.input) * 100)}% là đọc lại, rẻ hơn` : "gồm hội thoại, file, hướng dẫn",
              )}
              {tile("Viết ra", tokens(all.output), "gồm phần suy nghĩ")}
              {tile(
                "Chi phí ước tính",
                missing.length === models.length ? "–" : money(sum),
                missing.length > 0 ? (missing.length === models.length ? "nhập giá model ở dưới" : `chưa gồm ${missing.length} model chưa có giá`) : "theo giá bạn nhập",
              )}
            </div>
            <Chart
              key={days}
              spans={days === 1 ? spans(used.answers, 7) : spans(used.answers, days)}
              title={days === 1 ? "Token 7 ngày gần đây" : "Token theo thời gian"}
            />
            <Shares title="Theo model" rows={models} all={all.input + all.output} />
            <Shares title="Theo dự án" rows={sharedBy(answers, (one) => one.project || UNNAMED)} all={all.input + all.output} />
            <Costly answers={answers} />
          </>
        )}
      </section>

      <Prices names={sharedBy(used.answers, (one) => one.model).map((one) => one.name)} prices={settings.prices} onChange={(prices) => onChange({ prices })} />

      <section className="group">
        <h2>Theo dõi</h2>
        <ul className="list options">
          <li>
            <span className="said">
              <strong>Cảnh báo khi dùng nhiều</strong>
              <span className="muted">Báo dưới ô nhập khi tổng token trong ngày vượt mức này. Fuku không tự dừng AI.</span>
            </span>
            <select aria-label="Cảnh báo khi dùng nhiều" value={settings.budget} onChange={(event) => onChange({ budget: Number(event.target.value) })}>
              {BUDGETS.map(([value, name]) => (
                <option key={value} value={value}>
                  {name}
                </option>
              ))}
            </select>
          </li>
          <li>
            <span className="said">
              <strong>Lịch sử mức sử dụng</strong>
              <span className="muted">Lưu trên máy này trong một năm.</span>
            </span>
            <Delete
              text="Xóa"
              label="Xóa lịch sử mức sử dụng"
              onDelete={() =>
                void attempt(async () => {
                  await api.forgetUsage();
                  load();
                  onDone("Đã xóa lịch sử mức sử dụng.");
                })
              }
            />
          </li>
        </ul>
      </section>
      <p className="muted">
        Token là đơn vị tính chữ của AI, một chữ tiếng Việt thường tốn 1 đến 3 token. Số liệu do AI báo về. Câu trả lời bị dừng giữa chừng chỉ được tính với gói Claude,
        vì các AI khác chỉ báo khi làm xong. Phần thu gọn hội thoại cũng được tính.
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
            <span className="muted">{marked.answers} câu trả lời</span>
          </div>
        )}
      </div>
      <div className="names">
        {spans.map((span, index) => (
          <span key={index}>{index % every === 0 && span.name}</span>
        ))}
      </div>
      <details>
        <summary>Xem bảng số</summary>
        <table className="figures">
          <thead>
            <tr>
              <th>Thời gian</th>
              <th>Đọc mới</th>
              <th>Đọc lại</th>
              <th>Viết ra</th>
              <th>Câu trả lời</th>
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
            <th>Câu trả lời</th>
            <th>Đọc vào</th>
            <th>Viết ra</th>
            <th>Tỷ lệ</th>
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
            <th>Câu trả lời tốn nhất</th>
            <th>Đọc vào</th>
            <th>Viết ra</th>
            <th>Lượt gọi</th>
            <th>Thời gian</th>
          </tr>
        </thead>
        <tbody>
          {most.map((one, index) => (
            <tr key={index}>
              <th>
                {new Date(one.time * 1000).toLocaleString("vi-VN", { day: "numeric", month: "numeric", hour: "2-digit", minute: "2-digit" })}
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
    <section className="group" aria-label="Giá model">
      <h2>Giá model</h2>
      <p className="muted">
        Đô la cho 1M token, xem ở trang giá của dịch vụ bạn dùng. Gói trả theo tháng như Claude Pro không tính theo token nên có thể để trống. Ô Đọc lại để trống thì tính
        bằng giá Đọc vào.
      </p>
      <div className="card wide">
        <table className="figures prices">
          <thead>
            <tr>
              <th>Model</th>
              <th>Đọc vào</th>
              <th>Đọc lại</th>
              <th>Viết ra</th>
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
                      aria-label={`${name}: ${{ input: "đọc vào", cached: "đọc lại", output: "viết ra" }[part]}`}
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

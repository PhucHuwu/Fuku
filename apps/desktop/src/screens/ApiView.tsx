// The description of an API, for people who do not read JSON or YAML.
import { t } from "../i18n";
import { useCallback, useContext, useDeferredValue, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api as core, type ApiFile, type ApiAnswer, type ApiCall, type ApiContent, type ApiField, type Reading } from "../api";
import { callAt, found, limitsOf, stepOf } from "../apis";
import { flash, reveal } from "../find";
import { Icon, Problem, Rich, Spinner } from "../ui";
import { Finding } from "./Find";

type Lines = [first: number, last: number];

/** Fewer can be looked through without searching. */
const FEW = 12;

const nothing = () => {};

/** `lines` are those of the file that the user is brought to. */
export function ApiView({ folder, path, api, lines, reading }: { folder: string; path: string; api: ApiFile; lines: Lines | null; reading: Reading | null }) {
  const load = useCallback((call: ApiCall) => core.apiCall(folder, path, call), [folder, path]);
  const [words, setWords] = useState("");
  const wanted = useDeferredValue(words);
  const cited = useMemo(() => (lines ? callAt(api, lines) : -1), [api, lines?.[0], lines?.[1]]);
  const chosen = useMemo(() => found(api.calls, wanted), [api, wanted]);
  // What is filtered out could not be shown.
  useEffect(() => setWords(""), [cited]);
  const quoted = lines && cited < 0 ? reading?.passages.slice(lines[0] - 1, lines[1]).map(({ text }) => text) : null;
  const postman = api.form.startsWith("Postman");
  return (
    <div className="api">
      <header>
        <h1>{api.title || api.form}</h1>
        <p className="muted">
          {[api.form, api.version && t("phiên bản {0}", api.version), api.calls.length > 0 && t("{0} endpoint", api.calls.length)].filter(Boolean).join(" · ")}
        </p>
      </header>
      {quoted && quoted.length > 0 && (
        <blockquote>
          <small>{t("Chỗ được trích, dòng {0}", lines![0])}</small>
          {quoted.map((line, index) => (
            <span key={index}>{line.trim()}</span>
          ))}
        </blockquote>
      )}
      {api.about && (
        <div className="rich">
          <Rich text={api.about} onCite={nothing} />
        </div>
      )}
      {postman && <p className="muted">{t("Mật khẩu, khóa và token trong file được thay bằng •••, cả khi AI đọc.")}</p>}
      {api.elsewhere.length > 0 && <p className="muted">{t("Một phần nằm ở file khác nên không có ở đây: {0}", api.elsewhere.join(", "))}</p>}
      {api.missing.length > 0 && <p className="muted">{t("File nhắc tới nhưng không có: {0}", api.missing.join(", "))}</p>}
      <Facts title={t("Server")} facts={api.servers} />
      <Facts title={t("Cách đăng nhập")} facts={api.auth} />
      <Facts title={t("Biến")} facts={api.variables} />
      {api.calls.length > FEW && (
        <input
          type="search"
          aria-label={t("Lọc endpoint")}
          placeholder={t("Lọc theo đường dẫn, tên hoặc nhóm")}
          value={words}
          onChange={(event) => setWords(event.target.value)}
        />
      )}
      {api.groups.map(({ name, about }) => {
        const calls = chosen.filter(({ group }) => group === name);
        if (calls.length === 0) return null;
        return (
          <section key={name}>
            {name && <h2>{name}</h2>}
            {about && <p className="muted">{about}</p>}
            {calls.map((call) => (
              <Call key={`${call.file} ${call.first} ${call.method}`} head={call} load={load} lines={api.calls[cited] === call ? lines : null} />
            ))}
          </section>
        );
      })}
      {api.calls.length > 0 && chosen.length === 0 && <p className="muted">{t("Không có endpoint nào như vậy.")}</p>}
    </div>
  );
}

function Facts({ title, facts }: { title: string; facts: { name: string; about: string }[] }) {
  if (facts.length === 0) return null;
  return (
    <section>
      <h2>{title}</h2>
      <dl>
        {facts.map(({ name, about }, index) => (
          <div key={index}>
            <dt>{name}</dt>
            <dd>{about}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

function Call({ head, lines, load }: { head: ApiCall; lines: Lines | null; load: (call: ApiCall) => Promise<ApiCall> }) {
  const [call, setCall] = useState(head);
  const [problem, setProblem] = useState("");
  const [open, setOpen] = useState(lines !== null);
  const box = useRef<HTMLDetailsElement>(null);
  const finding = useContext(Finding);
  useEffect(() => {
    if (lines) setOpen(true);
  }, [lines]);
  // The file has changed.
  useEffect(() => setCall(head), [head]);
  useEffect(() => {
    if (!open || !call.partial) return;
    let current = true;
    load(call).then(
      (call) => current && setCall(call),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [open, call, load]);
  const [first, last] = lines ?? [0, 0];
  useLayoutEffect(() => {
    if (!first || !open) return;
    const rows = [...box.current!.querySelectorAll<HTMLElement>("[data-line]")];
    const row = rows.find(({ dataset }) => Number(dataset.line) >= first && Number(dataset.line) <= last);
    // Lines of the whole call lead to its name.
    const spot = row && first > call.first ? row : box.current!.querySelector("summary")!;
    reveal(spot);
    flash(spot);
  }, [first, last, open, call]);
  const { method, path, name, about, deprecated, auth, inputs, body, answers, checks } = call;
  return (
    <details ref={box} open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>
        <b className="method" data-method={method}>
          {method}
        </b>
        <span className={deprecated ? "path old" : "path"}>{path}</span>
        {name && <span className="name">{name}</span>}
        {auth.length > 0 && (
          <span className="lock" title={t("Cần đăng nhập: {0}", auth.join(", "))}>
            <Icon name="lock" />
          </span>
        )}
        <Icon name="forward" />
      </summary>
      {(open || finding) && (
        <div>
          {problem && <Problem>{problem}</Problem>}
          {call.partial && !problem && (
            <p className="loading">
              <Spinner /> {t("Đang mở…")}
            </p>
          )}
          {deprecated && <p className="muted">{t("Endpoint này sắp bị bỏ.")}</p>}
          {about && (
            <div className="rich">
              <Rich text={about} onCite={nothing} />
            </div>
          )}
          {inputs.length > 0 && (
            <>
              <h3>{t("Tham số")}</h3>
              <Fields fields={inputs} placed />
            </>
          )}
          {body.map((content, index) => (
            <Content key={index} title={t("Dữ liệu gửi lên")} content={content} />
          ))}
          {answers.length > 0 && <h3>{t("Kết quả trả về")}</h3>}
          {answers.map((answer, index) => (
            <Answer key={index} answer={answer} />
          ))}
          {checks.length > 0 && (
            <>
              <h3>{t("Script của Postman kiểm tra")}</h3>
              <ul>
                {checks.map((check) => (
                  <li key={check}>{check}</li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
    </details>
  );
}

function Answer({ answer: { status, about, headers, content, file, line } }: { answer: ApiAnswer }) {
  return (
    <div className="answer">
      <p data-line={file ? undefined : line}>
        <b className="status" data-status={status[0]}>
          {status === "default" ? t("Còn lại") : status}
        </b>
        {about}
      </p>
      {headers.length > 0 && <Fields fields={headers} placed />}
      {content.map((one, index) => (
        <Content key={index} content={one} />
      ))}
    </div>
  );
}

function Content({ title, content: { form, about, required, kind, fields, cut, example } }: { title?: string; content: ApiContent }) {
  const facts = [form, kind, required && t("bắt buộc")].filter(Boolean).join(" · ");
  return (
    <>
      {title && <h3>{title}</h3>}
      <p className="muted">{facts}</p>
      {about && <p>{about}</p>}
      {fields.length > 0 && <Fields fields={fields} />}
      {cut && <p className="muted">{t("Các trường nằm sâu hơn không hiện ở đây.")}</p>}
      {example && (
        <details className="example">
          <summary>
            <Icon name="forward" />
            {t("Ví dụ")}
          </summary>
          <pre>{example}</pre>
        </details>
      )}
    </>
  );
}

/** `placed` tells where each of them is sent. */
function Fields({ fields, placed = false }: { fields: ApiField[]; placed?: boolean }) {
  return (
    <table>
      <thead>
        <tr>
          <th>{t("Tên")}</th>
          <th>{t("Kiểu")}</th>
          <th>{t("Ý nghĩa và ràng buộc")}</th>
        </tr>
      </thead>
      <tbody>
        {fields.map((field, index) => {
          const { place, about, kind, required, rules, example, only, deprecated, file, line } = field;
          const { name, depth } = placed ? { name: field.name, depth: 0 } : stepOf(field.name);
          const limits = limitsOf(rules).join("; ");
          const more = [only && t("chỉ với {0}", only), deprecated && t("sắp bị bỏ")].filter(Boolean).join("; ");
          const short = example.length > 120 || example.includes("\n") ? "" : example;
          return (
            <tr key={index} data-line={file ? undefined : line}>
              <td style={{ paddingLeft: 10 + depth * 16 }}>
                <b title={field.name}>{name}</b>
                {required && <small className="needed">{t("bắt buộc")}</small>}
                {placed && <small>{place}</small>}
              </td>
              <td>{kind}</td>
              <td>
                {about && <p>{about}</p>}
                {limits && <p>{limits[0]!.toUpperCase() + limits.slice(1)}</p>}
                {more && <p>{more[0]!.toUpperCase() + more.slice(1)}</p>}
                {short && <p className="muted">{t("Ví dụ: {0}", short)}</p>}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

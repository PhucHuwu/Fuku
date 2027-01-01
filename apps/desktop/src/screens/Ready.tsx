// What to look at before a document leaves the team, on one page. It needs no AI, so it costs nothing.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Checked, type Finding, type Matter } from "../api";
import { fixable, fixText, MATTERS, openOf, sorted, verdict } from "../ready";
import { Icon, Problem } from "../ui";

/** More of a kind would push the others off the page. */
const MOST = 6;

type Props = {
  folder: string;
  name: string;
  /** Changes with the documents, and with what stands beside them. */
  change: unknown;
  onAsk: (text: string) => void;
  /** Leads to the place in the document. */
  onLead: (finding: Finding) => void;
  /** Opens the page where the user decides about these. */
  onOpen: (matter: Matter) => void;
  /** Lets the AI look for contradictions. */
  onSearch: () => void;
  onClose: () => void;
};

const TONES = { good: "approved", fair: "check", bad: "warning" } as const;

export function Ready({ folder, name, change, onAsk, onLead, onOpen, onSearch, onClose }: Props) {
  const [all, setAll] = useState<Checked[] | null>(null);
  const [problem, setProblem] = useState("");
  const [again, setAgain] = useState(0);
  /** What the user has opened or closed. At first, only what matters most is open. */
  const [turned, setTurned] = useState<Partial<Record<Matter, boolean>>>({});
  useEffect(() => {
    let current = true;
    const look = () =>
      void api.readiness(folder, name).then(
        (all) => current && setAll(all),
        (error) => current && setProblem(String(error)),
      );
    look();
    // The user comes back from another program, where sources may have changed.
    addEventListener("focus", look);
    return () => {
      current = false;
      removeEventListener("focus", look);
    };
  }, [folder, name, change, again]);
  const band = (fix: Checked[]) => (
    <div className="band">
      <span>{t("Kiểm tra trước khi bàn giao")}</span>
      {fix.length > 0 && (
        <button className="primary" onClick={() => onAsk(fixText(name, fix))}>
          <Icon name="skill" /> {t("Nhờ AI sửa")}
        </button>
      )}
      <button onClick={onClose}>{t("Xong")}</button>
    </div>
  );
  if (!all)
    return (
      <>
        {band([])}
        {problem && <Problem>{problem}</Problem>}
        <div className="body ready" />
      </>
    );

  const parts = sorted(all);
  const { must, should, fine, skipped, accepted } = parts;
  const { tone, title, about } = verdict(parts);
  const left = [...must, ...should];
  const kept = all.filter(({ findings }) => findings.some(({ accepted }) => accepted));
  const accept = async (matter: Matter, findings: Finding[], accepted: boolean) => {
    try {
      setProblem("");
      await api.acceptFindings(
        folder,
        name,
        matter,
        findings.map(({ said }) => said),
        accepted,
      );
      setAgain((count) => count + 1);
    } catch (error) {
      setProblem(String(error));
    }
  };
  const group = (label: string, some: Checked[]) =>
    some.length > 0 && (
      <section aria-label={label}>
        <h3>{label}</h3>
        {some.map((one) => (
          <Kind
            key={one.matter}
            one={one}
            open={turned[one.matter] ?? one === left[0]}
            onTurn={(open) => setTurned((turned) => ({ ...turned, [one.matter]: open }))}
            onAccept={(findings) => void accept(one.matter, findings, true)}
            onLead={onLead}
            onFix={fixable(one) ? () => onAsk(fixText(name, [one])) : undefined}
            onOpen={() => onOpen(one.matter)}
          />
        ))}
      </section>
    );

  return (
    <>
      {band(left.filter(fixable))}
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <div className="body ready">
        <header className={tone} role="status">
          <Icon name={TONES[tone]} />
          <div>
            <h2>{title}</h2>
            <p>{about}</p>
          </div>
        </header>
        {group(t("Cần xử lý"), must)}
        {group(t("Nên xem"), should)}
        {fine.length > 0 && (
          <section aria-label={t("Đã ổn")}>
            <h3>{t("Đã ổn")}</h3>
            <ul className="fine">
              {fine.map(({ matter }) => (
                <li key={matter}>
                  <Icon name="check" /> {MATTERS[matter].fine}
                </li>
              ))}
            </ul>
          </section>
        )}
        {skipped.length > 0 && (
          <section aria-label={t("Chưa kiểm được")}>
            <h3>{t("Chưa kiểm được")}</h3>
            <ul>
              {skipped.map(({ matter }) => (
                <li key={matter}>
                  <span>{t("{0}: {1}", MATTERS[matter].fine, MATTERS[matter].lacking ?? "")}</span>
                  {matter === "conflict" && (
                    <button className="quiet" onClick={onSearch}>
                      {t("Nhờ AI tìm")}
                    </button>
                  )}
                </li>
              ))}
            </ul>
          </section>
        )}
        {accepted > 0 && (
          <details className="kept">
            <summary>
              {t("{0} chỗ bạn đã chấp nhận", accepted)}
              <Icon name="forward" />
            </summary>
            <ul>
              {kept.flatMap(({ matter, findings }) =>
                findings
                  .filter(({ accepted }) => accepted)
                  .map((finding) => (
                    <li key={`${matter}|${finding.place}|${finding.said}`}>
                      <span title={MATTERS[matter].title}>{finding.text}</span>
                      <button className="quiet" aria-label={t("Xem xét lại: {0}", finding.text)} onClick={() => void accept(matter, [finding], false)}>
                        {t("Xem xét lại")}
                      </button>
                    </li>
                  )),
              )}
            </ul>
          </details>
        )}
      </div>
    </>
  );
}

type KindProps = {
  one: Checked;
  open: boolean;
  onTurn: (open: boolean) => void;
  onAccept: (findings: Finding[]) => void;
  onLead: (finding: Finding) => void;
  /** Nothing when only the user can decide. */
  onFix: (() => void) | undefined;
  onOpen: () => void;
};

const OPENS: Partial<Record<Matter, string>> = {
  question: t("Trả lời"),
  assumed: t("Xem và xác nhận"),
  comment: t("Xem nhận xét"),
  conflict: t("Mở trang Mâu thuẫn"),
  stale: t("Mở trang Traceability"),
  untested: t("Mở trang Traceability"),
};

function Kind({ one, open, onTurn, onAccept, onLead, onFix, onOpen }: KindProps) {
  const [whole, setWhole] = useState(false);
  const { title, about } = MATTERS[one.matter];
  const findings = openOf(one);
  const shown = whole ? findings : findings.slice(0, MOST);
  return (
    <div className="kind">
      <button className="quiet" aria-expanded={open} onClick={() => onTurn(!open)}>
        <Icon name="forward" />
        <strong>{title}</strong>
        <span className={one.serious ? "tag warn" : "tag"}>{findings.length}</span>
      </button>
      {open && (
        <>
          <p className="muted">{about}</p>
          <ul>
            {shown.map((finding) => (
              <li key={`${finding.place}|${finding.said}`}>
                <button
                  className="quiet"
                  title={finding.id || finding.quote ? t("Tới chỗ này") : undefined}
                  disabled={!finding.id && !finding.quote}
                  onClick={() => onLead(finding)}
                >
                  <span>{finding.text}</span>
                  {finding.place && <small>{finding.place}</small>}
                </button>
                <button className="icon" aria-label={t("Chấp nhận: {0}", finding.text)} title={t("Chấp nhận, không tính là lỗi nữa")} onClick={() => onAccept([finding])}>
                  <Icon name="check" />
                </button>
              </li>
            ))}
          </ul>
          <div className="actions">
            {findings.length > shown.length && <button onClick={() => setWhole(true)}>{t("Xem cả {0} chỗ", findings.length)}</button>}
            {onFix && (
              <button onClick={onFix}>
                <Icon name="skill" /> {t("Nhờ AI sửa phần này")}
              </button>
            )}
            {OPENS[one.matter] && <button onClick={onOpen}>{OPENS[one.matter]}</button>}
            {findings.length > 1 && (
              <button title={t("Chấp nhận, không tính là lỗi nữa")} onClick={() => onAccept(findings)}>
                {t("Chấp nhận hết")}
              </button>
            )}
          </div>
        </>
      )}
    </div>
  );
}

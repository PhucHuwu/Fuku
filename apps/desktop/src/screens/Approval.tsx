// What the AI wants to do and may not do without the user.
import { t } from "../i18n";
import { useState } from "react";
import type { Entry, Verdict } from "../api";
import { detailsOf } from "../logic";
import { FileIcon, Icon } from "../ui";

const SAID: Record<Verdict, string> = { waiting: "", accepted: t("Đã đồng ý"), rejected: t("Đã từ chối"), gone: t("Không còn nữa") };

function Said({ state }: { state: Verdict }) {
  return (
    <span className={state === "accepted" ? "tag approved" : "tag"}>
      {state === "accepted" && <Icon name="check" />} {SAID[state]}
    </span>
  );
}

type ProposalProps = {
  proposal: Extract<Entry, { kind: "proposal" }>;
  /** The agent is still writing. */
  busy: boolean;
  onShow: () => void;
  onDecide: (verdict: Verdict) => void;
};

/** A version of a document that waits for the user. */
export function Proposal({ proposal: { document, version, state }, busy, onShow, onDecide }: ProposalProps) {
  return (
    <section className="card approval" aria-label={t("Đề xuất cho {0}", document)}>
      <div className="wish">
        <FileIcon path={document} />
        <button className="quiet named" title={t("Xem đề xuất")} onClick={onShow} disabled={state === "rejected" || state === "gone"}>
          <strong>{document}</strong>
          <span className="muted">{version > 1 ? t("AI đề xuất sửa tài liệu này") : t("AI đề xuất viết tài liệu này")}</span>
        </button>
        {state !== "waiting" && <Said state={state} />}
      </div>
      {state === "waiting" && (
        <div className="actions">
          <button onClick={onShow}>{t("Xem")}</button>
          <span className="gap" />
          <button disabled={busy} onClick={() => onDecide("rejected")}>
            {t("Từ chối")}
          </button>
          <button className="primary" disabled={busy} onClick={() => onDecide("accepted")}>
            {t("Đồng ý")}
          </button>
        </div>
      )}
    </section>
  );
}

const KINDS: Record<string, string> = {
  follow: t("Trình bày tài liệu theo file mẫu"),
  confirm: t("Xác nhận nguồn của tài liệu"),
  fits: t("Xác nhận các chỗ vẫn đúng"),
  terms: t("Lưu thuật ngữ của dự án"),
  learn: t("Lưu skill"),
  change: t("Ghi ra dịch vụ bên ngoài"),
};

export type Asked = Extract<Entry, { kind: "approval" }> & { at: number };

type ApprovalProps = {
  /** All calls that wait at the same time. */
  asked: Asked[];
  busy: boolean;
  /** Missing when it has been decided. Gets the calls that the user allows. */
  onAnswer?: (allowed: Asked[]) => void;
};

/** Calls that the agent may only make when the user agrees. They see everything that would be sent. */
export function Approval({ asked, busy, onAnswer }: ApprovalProps) {
  const [refused, setRefused] = useState<number[]>([]);
  const allowed = asked.filter(({ at }) => !refused.includes(at));
  const many = asked.length > 1;
  return (
    <section className="card approval" aria-label={t("AI xin phép")}>
      {onAnswer && <h2>{t("AI xin phép làm việc này")}</h2>}
      {asked.map(({ at, action, target, input, tool, state }) => {
        const details = detailsOf(input);
        const name = (
          <span className="named">
            <strong>{target || tool}</strong>
            <span className="muted">{KINDS[action] ?? tool}</span>
          </span>
        );
        return (
          <div key={at}>
            {onAnswer && many ? (
              <label className="wish">
                <input
                  type="checkbox"
                  checked={!refused.includes(at)}
                  onChange={(event) => setRefused(event.target.checked ? refused.filter((one) => one !== at) : [...refused, at])}
                />
                {name}
              </label>
            ) : (
              <div className="wish">
                <Icon name={action === "change" ? "connect" : "ask"} />
                {name}
                {!onAnswer && <Said state={state === "waiting" ? "rejected" : state} />}
              </div>
            )}
            {details.length > 0 && (
              <details open={Boolean(onAnswer)}>
                <summary>
                  {t("Nội dung")} <Icon name="forward" />
                </summary>
                <dl>
                  {details.map(([name, value], index) => (
                    <div key={index}>
                      <dt>{name}</dt>
                      <dd>{value}</dd>
                    </div>
                  ))}
                </dl>
              </details>
            )}
          </div>
        );
      })}
      {onAnswer && (
        <div className="actions">
          <span className="gap" />
          <button disabled={busy} onClick={() => onAnswer([])}>
            {t("Từ chối")}
          </button>
          <button className="primary" disabled={busy || allowed.length === 0} onClick={() => onAnswer(allowed)}>
            {many && allowed.length < asked.length ? t("Đồng ý {0} việc", allowed.length) : t("Đồng ý")}
          </button>
        </div>
      )}
    </section>
  );
}

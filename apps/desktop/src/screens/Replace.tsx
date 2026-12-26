// Puts other words in the place of some, in all documents at once. Nothing changes before the user has seen every place.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Places, type Wanted } from "../api";
import { Dialog, FileIcon, Problem } from "../ui";

type Props = {
  folder: string;
  /** What to look for at first, and what comes in its place. */
  text?: string;
  next?: string;
  /** The documents that were changed, with the versions they had before. */
  onDone: (count: number, changed: [string, number][]) => void;
  onClose: () => void;
};

/** The text around a place without the signs of tables. */
const plain = (text: string) =>
  text
    .replace(/<br>/g, " ")
    .replace(/^\s*\|\s*|\s*\|\s*$/g, "")
    .replace(/\s*\|\s*/g, " · ");

const keyOf = (document: string, at: number) => `${at}\n${document}`;

export function Replace({ folder, text = "", next = "", onDone, onClose }: Props) {
  const [wanted, setWanted] = useState<Wanted>({ text, exact: false, within: false });
  const [word, setWord] = useState(next);
  const [found, setFound] = useState<Places[] | null>(null);
  /** The places that stay as they are. */
  const [left, setLeft] = useState<Set<string>>(new Set());
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    setLeft(new Set());
    setProblem("");
    if (!wanted.text.trim()) return setFound(null);
    let current = true;
    // Not for every letter that somebody types.
    const later = setTimeout(
      () =>
        api.places(folder, wanted).then(
          (found) => current && setFound(found),
          (error) => {
            if (!current) return;
            setFound(null);
            setProblem(String(error));
          },
        ),
      200,
    );
    return () => {
      current = false;
      clearTimeout(later);
    };
  }, [folder, wanted]);
  const picked = (found ?? []).map(({ document, version, places }) => ({
    document,
    version,
    places: places.map((_, at) => at).filter((at) => !left.has(keyOf(document, at))),
  }));
  const count = picked.reduce((sum, { places }) => sum + places.length, 0);
  const turn = (keys: string[], on: boolean) => {
    const next = new Set(left);
    for (const key of keys) {
      if (on) next.delete(key);
      else next.add(key);
    }
    setLeft(next);
  };
  const replace = async () => {
    setBusy(true);
    try {
      onDone(count, await api.replaceText(folder, wanted, word, picked));
    } catch (error) {
      setProblem(String(error));
      setBusy(false);
    }
  };
  return (
    <Dialog title={t("Thay chữ trong mọi tài liệu")} onClose={onClose}>
      <form
        className="replacing"
        onSubmit={(event) => {
          event.preventDefault();
          if (count > 0 && word.trim() && !busy) void replace();
        }}
      >
        <div className="exchange">
          <label>
            {t("Tìm")}
            <input value={wanted.text} maxLength={200} onChange={(event) => setWanted({ ...wanted, text: event.target.value })} />
          </label>
          <label>
            {t("Thay bằng")}
            <input value={word} maxLength={200} onChange={(event) => setWord(event.target.value)} />
          </label>
        </div>
        <div className="wishes">
          <label title={t("Tắt thì Fuku tự viết hoa theo từ cũ")}>
            <input type="checkbox" checked={wanted.exact} onChange={(event) => setWanted({ ...wanted, exact: event.target.checked })} />{" "}
            {t("Phân biệt chữ hoa, chữ thường")}
          </label>
          <label>
            <input type="checkbox" checked={wanted.within} onChange={(event) => setWanted({ ...wanted, within: event.target.checked })} /> {t("Cả khi nằm trong từ khác")}
          </label>
        </div>
        {problem && <Problem>{problem}</Problem>}
        <div className="places" aria-label={t("Các chỗ tìm thấy")}>
          {!found ? (
            <p className="muted">{t("Nhập từ cần tìm để xem các chỗ có từ đó. Nguồn trích dẫn và đường dẫn được giữ nguyên.")}</p>
          ) : found.length === 0 ? (
            <p className="muted">{t("Không tài liệu nào có từ này.")}</p>
          ) : (
            found.map(({ document, places }) => {
              const keys = places.map((_, at) => keyOf(document, at));
              const on = keys.filter((key) => !left.has(key)).length;
              return (
                <section key={document}>
                  <label>
                    <input
                      type="checkbox"
                      checked={on > 0}
                      ref={(box) => {
                        if (box) box.indeterminate = on > 0 && on < keys.length;
                      }}
                      onChange={() => turn(keys, on < keys.length)}
                    />
                    <FileIcon path={document} />
                    <strong>{document}</strong>
                    <span className="muted">{t("{0}/{1} chỗ", on, keys.length)}</span>
                  </label>
                  <ul>
                    {places.map(({ before, words, after }, at) => (
                      <li key={at}>
                        <label>
                          <input type="checkbox" checked={!left.has(keys[at]!)} onChange={(event) => turn([keys[at]!], event.target.checked)} />
                          <span>
                            {plain(before)}
                            <mark>{words}</mark>
                            {plain(after)}
                          </span>
                        </label>
                      </li>
                    ))}
                  </ul>
                </section>
              );
            })
          )}
        </div>
        <div className="actions">
          <button className="primary" disabled={busy || count === 0 || !word.trim()}>
            {count > 0 ? t("Thay {0} chỗ", count) : t("Thay")}
          </button>
          <button type="button" onClick={onClose}>
            {t("Hủy")}
          </button>
          <span className="muted">{t("Mỗi tài liệu được sửa có thêm một bản mới, bản cũ vẫn còn.")}</span>
        </div>
      </form>
    </Dialog>
  );
}

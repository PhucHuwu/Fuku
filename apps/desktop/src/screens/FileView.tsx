// A file of the project as it looks in the program that it was made with. What cannot be shown like that is shown as text.
import { t } from "../i18n";
import { useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, type Reading, type Sight } from "../api";
import { Closer } from "../Closer";
import { flash } from "../find";
import { citedIn, fileName, isPicture, kindOf, orOld, type Cited } from "../logic";
import { FileIcon, Icon, Picture, Problem, Rich, Spinner } from "../ui";
import { BookView } from "./BookView";
import { ApiView } from "./ApiView";
import { Finding } from "./Find";
import { Pdf } from "./Pdf";
import type { Shown } from "./Preview";
import { SlidesView } from "./SlidesView";
import { WordView } from "./WordView";

/** Rows drawn at once. Source files can have thousands of lines. */
const MOST_ROWS = 1500;
const MOST_SEARCHED = 20_000;
/** Files that open in a program that everybody has. */
const OPENS = /\.(docx|xlsx|pptx|pdf)$/i;

type FileShown = Extract<Shown, { kind: "file" }>;
type Props = {
  folder: string;
  shown: FileShown;
  onShow: (shown: Shown) => void;
  onFind: () => void;
  /** More buttons beside the name. */
  children: ReactNode;
};

export function FileView({ folder, shown, onShow, onFind, children }: Props) {
  const { path, first, last = first, from } = shown;
  const [sight, setSight] = useState<Sight | null>(null);
  const [reading, setReading] = useState<Reading | null>(null);
  const [problem, setProblem] = useState("");
  const picture = isPicture(path);
  // Read whenever the user opens the file, as somebody may have changed it since.
  useEffect(() => {
    if (picture) return;
    let current = true;
    api.viewFile(folder, path).then(
      (sight) => current && setSight(orOld(sight)),
      // Its text can still be read, or there is a better message about why not.
      () => current && setSight(orOld<Sight>({ kind: "text" })),
    );
    return () => void (current = false);
  }, [folder, shown, path, picture]);
  const plain = sight?.kind === "text";
  const needed = plain || (!picture && first !== undefined);
  useEffect(() => {
    if (!needed) return;
    let current = true;
    api.readFile(folder, path).then(
      (reading) => {
        if (!current) return;
        setReading(orOld(reading));
        setProblem("");
      },
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, shown, path, needed]);
  const cited = useMemo(() => citedIn(reading, first, last), [reading, first, last]);
  const open = () => api.openSource(folder, path).catch((error) => setProblem(String(error)));
  return (
    <>
      <header>
        {from && (
          <button className="quiet" onClick={() => onShow(from)}>
            <Icon name="back" /> {t("Tài liệu")}
          </button>
        )}
        <FileIcon path={path} />
        <strong title={path}>{fileName(path)}</strong>
        {!picture && (
          <button className="icon" aria-label={t("Tìm trong file")} title={t("Tìm trong file (Ctrl + F)")} onClick={onFind}>
            <Icon name="search" />
          </button>
        )}
        {OPENS.test(path) && (
          <button className="icon" aria-label={t("Mở bằng phần mềm trên máy")} title={t("Mở bằng phần mềm trên máy")} onClick={() => void open()}>
            <Icon name="launch" />
          </button>
        )}
        {children}
      </header>
      {problem && (plain || picture || !needed) && <Problem>{problem}</Problem>}
      {picture ? (
        <div className="body photo">
          <Picture path={path} text={fileName(path)}>
            {(address) => <Closer address={address} text={fileName(path)} />}
          </Picture>
        </div>
      ) : (
        <div className="body">
          {!sight && (
            <p className="loading">
              <Spinner /> {t("Đang mở file…")}
            </p>
          )}
          {sight?.kind === "word" && <WordView file={sight} cited={cited.names} />}
          {sight?.kind === "book" && <BookView file={sight} cited={cited} />}
          {sight?.kind === "slides" && <SlidesView file={sight} cited={cited.page} />}
          {sight?.kind === "pdf" && <PdfFile data={sight.data} cited={cited} />}
          {sight?.kind === "markdown" && <Written text={sight.text} lines={cited.lines} onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })} />}
          {sight?.kind === "api" && <ApiView folder={folder} path={path} api={sight} lines={first === undefined ? null : [first, last!]} reading={reading} />}
          {plain && reading && <Plain reading={reading} code={kindOf(path) === "code"} first={first} last={last} />}
        </div>
      )}
    </>
  );
}

function PdfFile({ data, cited }: { data: string; cited: Cited }) {
  const source = useCallback(async () => ({ pdf: data }), [data]);
  return <Pdf source={source} cited={cited} />;
}

/** Text in Markdown, as documents look. */
function Written({ text, lines, onCite }: { text: string; lines: Cited["lines"]; onCite: (cited: { path: string; first: number; last: number }) => void }) {
  const paper = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!lines) return;
    const wanted = [...paper.current!.querySelectorAll<HTMLElement>("[data-lines]")].filter((one) => {
      const [from, to] = one.dataset.lines!.split("-").map(Number) as [number, number];
      return from <= lines[1] && to >= lines[0];
    });
    // What stands inside of something else says more exactly where it is.
    const place = wanted.find((one) => !wanted.some((other) => other !== one && one.contains(other)));
    place?.scrollIntoView({ block: "center" });
    if (place) flash(place);
  }, [text, lines]);
  return (
    <div className="paper rich" ref={paper}>
      <Rich text={text} onCite={onCite} />
    </div>
  );
}

type PlainProps = { reading: Reading; code: boolean; first: number | undefined; last: number | undefined };

/** The text of a file that is nothing but text. Only source code comes with the numbers of its lines. */
function Plain({ reading, code, first, last }: PlainProps) {
  const cited = useRef<HTMLLIElement>(null);
  useEffect(() => {
    cited.current?.scrollIntoView({ block: "center" });
  }, [reading, first]);
  const most = useContext(Finding) ? MOST_SEARCHED : MOST_ROWS;
  const start = Math.max(0, (first ?? 1) - 1 - most / 2);
  const rows = reading.passages.slice(start, start + most);
  return (
    <ol className={code ? "source" : "paper note"}>
      {start > 0 && <li>…</li>}
      {rows.map((passage, index) => {
        const number = start + index + 1;
        // Formulas without a result say nothing. An empty line in a text keeps paragraphs apart.
        if (!reading.lines && !passage.text) return null;
        const chosen = first !== undefined && number >= first && number <= last!;
        const place = passage.place !== rows[index - 1]?.place && passage.place;
        return (
          <li key={number} ref={number === first ? cited : undefined} className={chosen ? "chosen" : undefined}>
            {code && <small>{number}</small>}
            <span className={passage.level > 0 ? "strong" : undefined}>
              {place && <em>{place}</em>}
              {passage.mark}
              {passage.text}
            </span>
          </li>
        );
      })}
      {start + most < reading.passages.length && <li>…</li>}
    </ol>
  );
}

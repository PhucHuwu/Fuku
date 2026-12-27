// The slides of a PowerPoint file as PowerPoint would show them, below each other.
import { t } from "../i18n";
import { useEffect, useMemo, useRef } from "react";
import type { Sight, WordPage } from "../api";
import { Icon } from "../ui";
import { Pager, usePages } from "./Pager";
import { pt, PX, Sheet, Thing, type Look } from "./Pages";

function Slide({ page, look }: { page: WordPage; look: Look }) {
  return (
    <article className="leaf board" style={{ width: pt(page.width), height: pt(page.height), background: page.fill ?? "#fff" }}>
      {page.loose.map((thing, index) => (
        <Thing key={index} thing={thing} look={look} />
      ))}
    </article>
  );
}

/** `cited` is the number of the slide that the user is brought to, from 1. */
export function SlidesView({ file, cited }: { file: Extract<Sight, { kind: "slides" }>; cited: number | null }) {
  const { slides } = file;
  const box = useRef<HTMLDivElement>(null);
  const { width, zoom, setZoom, current } = usePages(box, file);
  const look = useMemo(() => ({ pictures: file.pictures }), [file]);
  useEffect(() => {
    if (cited && width > 0) box.current!.querySelectorAll("section")[cited - 1]?.scrollIntoView({ block: "start" });
  }, [cited, width > 0]);
  return (
    <div className="paged" ref={box}>
      {width > 0 &&
        slides.map(({ page, hidden, notes }, index) => (
          <section key={index} className={cited === index + 1 ? "chosen" : undefined} style={{ width }} aria-label={`Slide ${index + 1}`}>
            <Sheet width={page.width} height={page.height} by={width / page.width / PX} open={cited === index + 1}>
              {() => <Slide page={page} look={look} />}
            </Sheet>
            {(hidden || notes) && (
              <div className="spoken">
                <b>{index + 1}</b>
                <div>
                  {hidden && (
                    <p className="remark">
                      <Icon name="private" /> {t("Slide ẩn, không hiện khi trình chiếu.")}
                    </p>
                  )}
                  {notes && <p>{notes}</p>}
                </div>
              </div>
            )}
          </section>
        ))}
      <Pager zoom={zoom} onZoom={setZoom}>
        <span>{t("Slide {0}/{1}", Math.min(current, slides.length), slides.length)}</span>
      </Pager>
    </div>
  );
}

// What is drawn in a document while people change it: diagrams, pictures, and what Fuku fills in when it makes the file.
import type { Node } from "prosemirror-model";
import type { NodeView, NodeViewConstructor } from "prosemirror-view";
import { useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Sketch } from "../Diagram";
import { t } from "../i18n";
import { Icon, Picture } from "../ui";
import { schema } from "./schema";

const { nodes } = schema;

/** `at` tells where it is now. */
type Drawn = { key: number; node: Node; at: () => number | undefined };

let count = 0;

/** Lets React draw within the document. Returns how these parts are made, and what React has to draw. */
export function useDrawn(show: (drawn: Drawn) => ReactNode): [Record<string, NodeViewConstructor>, ReactNode] {
  const [all, setAll] = useState<ReadonlyMap<HTMLElement, Drawn>>(new Map());
  const [views] = useState(() => {
    const put = (place: HTMLElement, drawn: Drawn | null) =>
      setAll((all) => {
        const next = new Map(all);
        if (drawn) next.set(place, drawn);
        else next.delete(place);
        return next;
      });
    /** `isNamed` is for those that have a text of their own below them. */
    const make =
      (tag: string, name: string, isNamed = false): NodeViewConstructor =>
      (first, _, at) => {
        const dom = document.createElement(tag);
        const place = isNamed ? document.createElement("div") : dom;
        place.className = name;
        const caption = isNamed ? document.createElement("figcaption") : null;
        if (caption) {
          place.contentEditable = "false";
          dom.append(place, caption);
        }
        let node = first;
        const key = (count += 1);
        put(place, { key, node, at });
        const view: NodeView = {
          dom,
          contentDOM: caption,
          update: (next) => {
            if (next.type !== node.type) return false;
            if (!next.sameMarkup(node)) put(place, { key, node: next, at });
            node = next;
            return true;
          },
          // The buttons work by themselves.
          stopEvent: ({ target }) => target instanceof Element && target.closest(".over") !== null,
          ignoreMutation: ({ target, type }) => type !== "selection" && !caption?.contains(target),
          destroy: () => put(place, null),
        };
        return view;
      };
    return {
      diagram: make("div", "drawn"),
      figure: make("figure", "drawn", true),
      image: make("span", "drawn image"),
      page_break: make("div", "drawn"),
      contents: make("div", "drawn"),
      other: make("div", "drawn"),
    };
  });
  return [views, [...all].map(([place, drawn]) => createPortal(show(drawn), place, String(drawn.key)))];
}

/** What stands in the place of a part without words. */
function Face({ node: { type, attrs } }: { node: Node }) {
  switch (type) {
    case nodes.image:
      return <Picture path={attrs.path as string} text={attrs.text as string} />;
    case nodes.contents:
      return <p className="automatic">{t("Mục lục được tạo khi xuất file")}</p>;
    case nodes.page_break:
      return (
        <div className="page-break">
          <span>{t("Sang trang mới")}</span>
        </div>
      );
    case nodes.other:
      return <p className="automatic">{attrs.label as string}</p>;
    default:
      if (attrs.kind === "picture") return <Picture path={attrs.text as string} text="" />;
      if (attrs.kind === "drawing") return <p className="automatic">{t("Hình vẽ này hiện khi dựng PDF")}</p>;
      return <Sketch kind={attrs.kind as string} text={attrs.text as string} />;
  }
}

type ThingProps = { node: Node; onMove: (by: 1 | -1) => void; onRemove: () => void };

/** Something without words, with what people can do with it. */
export function Thing({ node, onMove, onRemove }: ThingProps) {
  const button = (icon: "up" | "down" | "trash", text: string, act: () => void) => (
    <button type="button" className="icon" aria-label={text} title={text} onClick={act}>
      <Icon name={icon} />
    </button>
  );
  return (
    <>
      <Face node={node} />
      <span className="over">
        {button("up", t("Chuyển lên"), () => onMove(-1))}
        {button("down", t("Chuyển xuống"), () => onMove(1))}
        {button("trash", t("Xóa"), onRemove)}
      </span>
    </>
  );
}

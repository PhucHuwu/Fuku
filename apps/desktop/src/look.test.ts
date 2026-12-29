import { expect, test } from "vitest";
import css from "./styles.css?raw";
import { ACCENTS, CLEAR, coloursOf, contrastOf, DARKS, LIGHTS, mixed, READABLE, readLook, stylesOf, USUAL_LOOK, type Look } from "./look";

test("everything can be read with every choice of colours", () => {
  for (const [schemes, dark] of [
    [LIGHTS, false],
    [DARKS, true],
  ] as const) {
    for (const [name, scheme] of Object.entries(schemes)) {
      for (const accent of [...Object.keys(ACCENTS), "#ffff00", "#000080", "#ffffff", "#000000"]) {
        for (const contrast of [false, true]) {
          const { frame, paper, raised, fill, ink, soft, accent: link, pale } = coloursOf(scheme, accent, contrast, dark);
          const least = contrast ? CLEAR : READABLE;
          for (const ground of [frame, paper, raised, fill]) {
            expect(contrastOf(ink, ground), `ink of ${name}`).toBeGreaterThanOrEqual(CLEAR);
            expect(contrastOf(soft, ground), `soft of ${name}`).toBeGreaterThanOrEqual(least);
          }
          for (const ground of [frame, paper, raised, pale]) expect(contrastOf(link, ground), `${accent} in ${name}`).toBeGreaterThanOrEqual(READABLE);
        }
      }
    }
  }
});

test("the usual colours stay as they were drawn", () => {
  const styles = stylesOf(USUAL_LOOK);
  expect([styles["--soft-light"], styles["--soft-dark"]]).toEqual(["#666666", "#a0a0a0"]);
  expect([styles["--blue-light"], styles["--blue-dark"]]).toEqual(["#1d55d6", "#86adff"]);
});

test("every part of the window that is always light or dark gets its own colours", () => {
  const parts = /:where\(:root, (.*)\) \{/.exec(css)![1]!.split(", ");
  const rules = [...css.matchAll(/^(.*?) \{[^}]*color-scheme:/gm)].map(([, selector]) => selector!).filter((selector) => !selector.startsWith(":root"));
  const found = rules.flatMap((selector) => /:is\((.*)\)$/.exec(selector)?.[1]!.split(", ") ?? [selector]);
  expect(found.toSorted()).toEqual(parts.toSorted());
});

test("colours are mixed and compared", () => {
  expect(mixed("#000000", "#ffffff", 0.5)).toBe("#808080");
  expect(contrastOf("#000000", "#ffffff")).toBe(21);
});

test("a look that cannot be chosen becomes the usual one", () => {
  const strange = { ...USUAL_LOOK, light: "x", dark: "night", accent: "red;", font: "x", letters: 99, room: "x", tucked: ["market", "chat"], corners: "round" };
  expect(readLook(strange as unknown as Look)).toEqual({ ...USUAL_LOOK, dark: "night", letters: 20, tucked: ["market"], corners: "round" });
  expect(readLook({ ...USUAL_LOOK, accent: "#aa3355" }).accent).toBe("#aa3355");
});

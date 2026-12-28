// Where a picture stands that people look at closely. Lengths are in pixels.

export type Size = { width: number; height: number };
/** How large the picture is, with 1 for its own size, and where its upper left corner is. */
export type View = { scale: number; x: number; y: number };
type Point = { x: number; y: number };

/** A picture in its own size may grow to this. */
const MOST = 4;

/** The largest view that shows all of the picture. `most` keeps small ones from being blown up. */
export function whole(size: Size, room: Size, most: number): View {
  return held({ scale: Math.min(room.width / size.width, room.height / size.height, most), x: 0, y: 0 }, size, room);
}

/** Keeps the picture in sight: in the middle where there is room to spare, and without a gap at the edges where there is none. */
export function held({ scale, x, y }: View, size: Size, room: Size): View {
  const along = (at: number, length: number, room: number) => (length <= room ? (room - length) / 2 : Math.min(0, Math.max(room - length, at)));
  return { scale, x: along(x, size.width * scale, room.width), y: along(y, size.height * scale, room.height) };
}

/** Makes the picture larger or smaller, while what lies at a point stays there. Null when all of it is in sight again. */
export function scaled(view: View, by: number, at: Point, all: View, size: Size, room: Size): View | null {
  const scale = Math.min(Math.max(MOST, all.scale * 2), view.scale * by);
  if (scale <= all.scale * 1.001) return null;
  const grown = scale / view.scale;
  return held({ scale, x: at.x - (at.x - view.x) * grown, y: at.y - (at.y - view.y) * grown }, size, room);
}

/** Whether it cannot get any larger. */
export const isLargest = (view: View, all: View) => view.scale >= Math.max(MOST, all.scale * 2);

import { describe, expect, it } from "vitest";
import { held, isLargest, scaled, whole } from "./zoom";

const room = { width: 1000, height: 600 };
const tall = { width: 500, height: 3000 };

describe("looking closely at a picture", () => {
  it("shows all of a long picture at first, in the middle", () => {
    expect(whole(tall, room, 2)).toEqual({ scale: 0.2, x: 450, y: 0 });
  });

  it("does not blow up a small one", () => {
    expect(whole({ width: 100, height: 50 }, room, 1)).toEqual({ scale: 1, x: 450, y: 275 });
  });

  it("keeps what is under the pointer where it is", () => {
    const all = whole(tall, room, 2);
    const at = { x: 500, y: 300 };
    const near = scaled(all, 10, at, all, tall, room)!;
    expect(near.scale).toBe(2);
    expect((at.x - near.x) / near.scale).toBeCloseTo((at.x - all.x) / all.scale);
    expect((at.y - near.y) / near.scale).toBeCloseTo((at.y - all.y) / all.scale);
  });

  it("leaves no gap when the picture is larger than the room", () => {
    expect(held({ scale: 1, x: 900, y: 50 }, tall, room)).toEqual({ scale: 1, x: 250, y: 0 });
    expect(held({ scale: 1, x: 0, y: -9000 }, tall, room)).toEqual({ scale: 1, x: 250, y: -2400 });
  });

  it("ends at the whole picture and at four times its size", () => {
    const all = whole(tall, room, 2);
    const at = { x: 0, y: 0 };
    expect(scaled({ scale: 0.22, x: 0, y: 0 }, 0.5, at, all, tall, room)).toBeNull();
    const largest = scaled(all, 1000, at, all, tall, room)!;
    expect(largest.scale).toBe(4);
    expect(isLargest(largest, all)).toBe(true);
    expect(isLargest(all, all)).toBe(false);
  });
});

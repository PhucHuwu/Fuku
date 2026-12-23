import type { User } from "./auth";
import { BIG_ROOM_SEATS, MAX_DAYS_AHEAD, MAX_HOURS, MIN_MINUTES, NO_SHOW_MINUTES, OPENING } from "./config";
import { rooms } from "./rooms";

export type State = "pending" | "booked" | "in_use" | "done" | "cancelled" | "rejected" | "no_show";
export type Booking = { id: string; room: string; owner: string; title: string; people: number; from: Date; to: Date; state: State; reason?: string };

const MINUTE = 60_000;
const all = new Map<string, Booking>();
const active = (one: Booking) => ["pending", "booked", "in_use"].includes(one.state);

export function schedule(day: string): Booking[] {
  return [...all.values()].filter((one) => active(one) && one.from.toISOString().startsWith(day));
}

export function create(user: User, wanted: Omit<Booking, "id" | "owner" | "state">, now: Date): Booking {
  const room = rooms.get(wanted.room);
  if (!room || room.closed) throw new Error("Phòng này không đặt được.");
  if (!wanted.title.trim() || wanted.title.length > 80) throw new Error("Tên cuộc họp phải có từ 1 đến 80 ký tự.");
  if (wanted.people > room.seats) throw new Error("Phòng không đủ chỗ.");
  const minutes = (wanted.to.getTime() - wanted.from.getTime()) / MINUTE;
  if (minutes < MIN_MINUTES) throw new Error("Cuộc họp phải dài ít nhất 15 phút.");
  if (minutes > MAX_HOURS * 60) throw new Error("Cuộc họp dài tối đa 4 giờ.");
  if (wanted.from < now) throw new Error("Không đặt được giờ đã qua.");
  if (wanted.from.getTime() - now.getTime() > MAX_DAYS_AHEAD * 24 * 60 * MINUTE) throw new Error("Chỉ đặt trước được 30 ngày.");
  if (wanted.from.getHours() < OPENING.from || wanted.to.getHours() >= OPENING.to) throw new Error("Phòng mở từ 7 giờ đến 20 giờ.");
  for (const other of all.values()) {
    if (other.room === wanted.room && active(other) && wanted.from <= other.to && wanted.to >= other.from) {
      throw new Error(`Phòng đã có người đặt: ${other.title}.`);
    }
  }
  const state = room.seats > BIG_ROOM_SEATS ? "pending" : "booked";
  const booking: Booking = { ...wanted, id: crypto.randomUUID(), owner: user.id, state };
  all.set(booking.id, booking);
  return booking;
}

export function cancel(user: User, id: string, now: Date) {
  const booking = find(id);
  if (booking.owner !== user.id && user.role !== "office") throw new Error("Bạn chỉ hủy được lịch của mình.");
  if (!["pending", "booked"].includes(booking.state)) throw new Error("Lịch này không hủy được nữa.");
  if (booking.from.getTime() - now.getTime() < 60 * MINUTE) throw new Error("Chỉ hủy được trước giờ họp 60 phút.");
  booking.state = "cancelled";
}

export function approve(id: string) {
  const booking = find(id);
  if (booking.state !== "pending") throw new Error("Lịch này không chờ duyệt.");
  booking.state = "booked";
}

export function reject(id: string, reason: string) {
  const booking = find(id);
  if (booking.state !== "pending") throw new Error("Lịch này không chờ duyệt.");
  if (!reason?.trim()) throw new Error("Hãy nhập lý do từ chối.");
  booking.state = "rejected";
  booking.reason = reason;
}

export function checkIn(id: string, now: Date) {
  const booking = find(id);
  const late = (now.getTime() - booking.from.getTime()) / MINUTE;
  if (booking.state !== "booked" || late < -10) throw new Error("Chưa tới giờ nhận phòng.");
  booking.state = "in_use";
}

/** Runs every minute. */
export function sweep(now: Date) {
  for (const booking of all.values()) {
    const late = (now.getTime() - booking.from.getTime()) / MINUTE;
    if (booking.state === "booked" && late > NO_SHOW_MINUTES) booking.state = "no_show";
    if (booking.state === "in_use" && now > booking.to) booking.state = "done";
  }
}

function find(id: string): Booking {
  const booking = all.get(id);
  if (!booking) throw new Error("Không tìm thấy lịch đặt phòng.");
  return booking;
}

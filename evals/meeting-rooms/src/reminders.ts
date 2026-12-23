import type { Booking } from "./bookings";

/** Not called from anywhere yet. */
export function due(bookings: Booking[], now: Date): Booking[] {
  return bookings.filter((one) => one.state === "booked" && one.from.getTime() - now.getTime() <= 10 * 60_000);
}

export function send(_booking: Booking) {
  // TODO: choose the mail server
}

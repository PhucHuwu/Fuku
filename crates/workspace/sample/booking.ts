// Bản chạy thử của trang đặt lịch, anh Tuấn viết ngày 12/03/2026.

export const SLOT_MINUTES = 20;
/** Bệnh nhân tự hủy được nếu còn cách giờ khám ít nhất chừng này giờ. */
export const CANCEL_BEFORE_HOURS = 12;
/** Một số điện thoại chỉ giữ được chừng này lịch chưa khám. */
export const MAX_OPEN_BOOKINGS = 3;
export const OTP_MINUTES = 5;
export const OTP_TRIES = 3;

export type Status = "waiting-otp" | "booked" | "cancelled" | "done" | "no-show";

export type Booking = {
  id: string;
  doctor: string;
  patient: string;
  phone: string;
  start: Date;
  status: Status;
};

export function checkPatient(name: string, phone: string): string[] {
  const problems: string[] = [];
  if (name.trim().length < 2 || name.length > 50) problems.push("Họ tên dài từ 2 đến 50 ký tự");
  if (!/^0\d{9}$/.test(phone)) problems.push("Số điện thoại có 10 chữ số và bắt đầu bằng 0");
  return problems;
}

export function canBook(bookings: Booking[], phone: string, doctor: string, start: Date): boolean {
  const open = bookings.filter((one) => one.status === "booked" || one.status === "waiting-otp");
  const taken = open.some((one) => one.doctor === doctor && one.start.getTime() === start.getTime());
  return !taken && open.filter((one) => one.phone === phone).length < MAX_OPEN_BOOKINGS;
}

export function canCancel(booking: Booking, now: Date): boolean {
  const hours = (booking.start.getTime() - now.getTime()) / 3_600_000;
  return booking.status === "booked" && hours >= CANCEL_BEFORE_HOURS;
}

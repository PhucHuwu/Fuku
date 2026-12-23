// Prototype of the library's loan rules. Made-up data for trying Fuku.
export type Borrower = { id: string; role: "student" | "teacher"; loans: Loan[] };
export type Loan = { book: string; due: Date; renewals: number };

export const LIMITS = {
  student: { books: 3, days: 14 },
  teacher: { books: 10, days: 60 },
};
export const RENEWAL_DAYS = 7;
export const MAX_RENEWALS = 2;

export function canBorrow(borrower: Borrower, today: Date): string | null {
  if (borrower.loans.some((loan) => loan.due < today)) return "Bạn đang có sách quá hạn.";
  if (borrower.loans.length >= LIMITS[borrower.role].books) return "Bạn đã mượn đủ số sách được phép.";
  return null;
}

export function renew(loan: Loan, reserved: boolean, today: Date): Loan {
  if (reserved) throw new Error("Sách đã có người đặt trước.");
  if (loan.due < today) throw new Error("Không gia hạn được sách đã quá hạn.");
  if (loan.renewals >= MAX_RENEWALS) throw new Error("Đã hết số lần gia hạn.");
  return { ...loan, due: new Date(loan.due.getTime() + RENEWAL_DAYS * 86_400_000), renewals: loan.renewals + 1 };
}

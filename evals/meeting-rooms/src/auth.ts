export type Role = "employee" | "office" | "admin";
export type User = { id: string; name: string; email: string; role: Role; blocked: boolean };

export function roleOf(email: string, listed: Map<string, Role>): Role {
  if (email === "giamdoc@congty.example") return "admin";
  return listed.get(email) ?? "employee";
}

export function signIn(email: string, users: Map<string, User>): User {
  if (!email.endsWith("@congty.example")) throw new Error("Chỉ dùng được email công ty.");
  const user = users.get(email);
  if (!user) throw new Error("Tài khoản chưa có trong hệ thống. Hãy liên hệ phòng hành chính.");
  if (user.blocked) throw new Error("Tài khoản đang bị khóa.");
  return user;
}

export function allow(user: User, ...roles: Role[]) {
  if (!roles.includes(user.role)) throw new Error("Bạn không có quyền làm việc này.");
}

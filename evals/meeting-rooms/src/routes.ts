import { allow } from "./auth";
import * as bookings from "./bookings";
import * as rooms from "./rooms";

export const MENU = [
  { text: "Lịch phòng", path: "/schedule" },
  { text: "Đặt phòng", path: "/book" },
  { text: "Lịch của tôi", path: "/mine" },
  { text: "Chờ duyệt", path: "/pending", roles: ["office", "admin"] },
  { text: "Phòng họp", path: "/rooms", roles: ["admin"] },
  { text: "Báo cáo", path: "/reports", roles: ["office", "admin"] },
];

export function register(app: any) {
  app.get("/api/schedule", (req: any) => bookings.schedule(req.query.day));
  app.post("/api/bookings", (req: any) => bookings.create(req.user, req.body, new Date()));
  app.post("/api/bookings/:id/cancel", (req: any) => bookings.cancel(req.user, req.params.id, new Date()));
  app.post("/api/bookings/:id/check-in", (req: any) => bookings.checkIn(req.params.id, new Date()));
  app.post("/api/bookings/:id/approve", (req: any) => bookings.approve(req.params.id));
  app.post("/api/bookings/:id/reject", (req: any) => {
    allow(req.user, "office", "admin");
    return bookings.reject(req.params.id, req.body.reason);
  });
  app.post("/api/rooms", (req: any) => {
    allow(req.user, "admin");
    return rooms.save(req.body);
  });
  app.get("/api/reports", (_: any, res: any) => res.status(501).send("Chức năng đang phát triển."));
}

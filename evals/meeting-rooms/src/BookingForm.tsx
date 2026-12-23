import { useState } from "react";

export function BookingForm({ rooms, onSubmit }: any) {
  const [title, setTitle] = useState("");
  const [people, setPeople] = useState(2);
  return (
    <form onSubmit={onSubmit}>
      <h1>Đặt phòng họp</h1>
      <label>Tên cuộc họp * <input value={title} maxLength={100} required onChange={(event) => setTitle(event.target.value)} /></label>
      <label>Phòng * <select required>{rooms.map((room: any) => <option key={room.id}>{room.name} ({room.seats} chỗ)</option>)}</select></label>
      <label>Số người * <input type="number" min={1} value={people} onChange={(event) => setPeople(Number(event.target.value))} /></label>
      <label>Bắt đầu * <input type="datetime-local" required /></label>
      <label>Kết thúc * <input type="datetime-local" required /></label>
      <small>Mỗi lần đặt tối đa 3 giờ. Phòng trên 20 chỗ cần phòng hành chính duyệt.</small>
      <button>Đặt phòng</button>
    </form>
  );
}

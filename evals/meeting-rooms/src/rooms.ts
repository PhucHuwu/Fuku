export type Room = { id: string; name: string; floor: number; seats: number; projector: boolean; closed: boolean };

export const rooms = new Map<string, Room>();

export function save(room: Room): Room {
  if (!room.name.trim()) throw new Error("Hãy nhập tên phòng.");
  if (room.seats < 2 || room.seats > 200) throw new Error("Số chỗ phải từ 2 đến 200.");
  for (const other of rooms.values()) {
    if (other.id !== room.id && other.name === room.name) throw new Error("Tên phòng đã có.");
  }
  rooms.set(room.id, room);
  return room;
}

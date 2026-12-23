import { labelsSchema, type Labels, type LabelsInput } from "../src/index.ts";

// Hand-written correct labels for the synthetic samples in fixtures/.

const field = (name: string, label: string, everywhere?: string): LabelsInput["fields"][number] => ({ name, label, guide: `Ghi ${label.toLowerCase()}`, ...(everywhere ? { everywhere } : {}) });
const row = (name: string, label: string, table: string, from: number, to: number, example = from): NonNullable<LabelsInput["repeats"]>[number] => ({
  name,
  label,
  region_from: `${table}.r${from}`,
  region_to: `${table}.r${to}`,
  example_from: `${table}.r${example}`,
  example_to: `${table}.r${example}`,
});
const cells = (rowId: string, fields: string[]): { id: string; text: string }[] => fields.map((name, i) => ({ id: `${rowId}.c${i + 1}`, text: `{{${name}}}` }));

export function srsUseCase(): Labels {
  return labelsSchema.parse({
    fields: [
      field("ten_du_an", "Tên dự án", "Hệ thống Đặt lịch khám"),
      field("don_vi", "Đơn vị", "Bệnh viện An Tâm"),
      field("ma_tai_lieu", "Mã tài liệu", "AT-SRS-01"),
      field("phien_ban", "Phiên bản"),
      field("ngay_ban_hanh", "Ngày ban hành"),
      field("nguoi_lap", "Người lập"),
      field("nguoi_duyet", "Người duyệt"),
      field("lan_sua", "Phiên bản sửa"),
      field("ngay_sua", "Ngày sửa"),
      field("nguoi_sua", "Người sửa"),
      field("noi_dung_sua", "Nội dung sửa"),
      field("pham_vi", "Phạm vi"),
      field("thuat_ngu", "Thuật ngữ"),
      field("giai_thich", "Giải thích"),
      field("so_thu_tu", "STT"),
      field("tac_nhan", "Tác nhân"),
      field("vai_tro", "Vai trò"),
      field("so_do", "Sơ đồ use case"),
      field("ten_phan_he", "Tên phân hệ"),
      field("ma_uc", "Mã use case"),
      field("ten_uc", "Tên use case"),
      field("tac_nhan_uc", "Tác nhân của use case"),
      field("mo_ta_uc", "Mô tả"),
      field("tien_dieu_kien", "Tiền điều kiện"),
      field("luong_chinh", "Luồng chính"),
      field("luong_thay_the", "Luồng thay thế"),
      field("quy_tac", "Quy tắc nghiệp vụ"),
      field("nhom_yeu_cau", "Nhóm yêu cầu"),
      field("ma_yeu_cau", "Mã yêu cầu"),
      field("yeu_cau", "Yêu cầu"),
      field("chuc_nang", "Chức năng"),
      field("quyen_benh_nhan", "Quyền của bệnh nhân"),
      field("quyen_le_tan", "Quyền của lễ tân"),
      field("quyen_quan_tri", "Quyền của quản trị viên"),
    ],
    blocks: [
      { id: "b7.r2.c2", text: "{{phien_ban}}" },
      { id: "b7.r3.c2", text: "{{ngay_ban_hanh}}" },
      { id: "b7.r4.c2", text: "{{nguoi_lap}}" },
      { id: "b7.r5.c2", text: "{{nguoi_duyet}}" },
      ...cells("b10.r2", ["lan_sua", "ngay_sua", "nguoi_sua", "noi_dung_sua"]),
      ...cells("b24.r2", ["thuat_ngu", "giai_thich"]),
      ...cells("b27.r2", ["so_thu_tu", "tac_nhan", "vai_tro"]),
      { id: "b30", text: "{{so_do}}" },
      { id: "b33", text: "{{ten_phan_he}}" },
      { id: "b34", text: "{{ma_uc}} – {{ten_uc}}" },
      { id: "b35.r1.c2", text: "{{tac_nhan_uc}}" },
      { id: "b35.r2.c2", text: "{{mo_ta_uc}}" },
      { id: "b35.r3.c2", text: "{{tien_dieu_kien}}" },
      { id: "b35.r4.c2", text: "{{luong_chinh}}" },
      { id: "b35.r5.c2", text: "{{luong_thay_the}}" },
      ...cells("b59.r2", ["nhom_yeu_cau", "ma_yeu_cau", "yeu_cau"]),
      ...cells("b63.r2", ["chuc_nang", "quyen_benh_nhan", "quyen_le_tan", "quyen_quan_tri"]),
    ],
    contents: [
      { field: "pham_vi", from: "b19", to: "b22" },
      { field: "quy_tac", from: "b37", to: "b38" },
    ],
    repeats: [
      row("lich_su", "Lần thay đổi", "b10", 2, 4),
      row("ds_thuat_ngu", "Thuật ngữ", "b24", 2, 4),
      row("ds_tac_nhan", "Tác nhân", "b27", 2, 4),
      { name: "phan_he", label: "Phân hệ", region_from: "b33", region_to: "b57", example_from: "b33", example_to: "b44" },
      { name: "use_case", label: "Use case", region_from: "b34", region_to: "b44", example_from: "b34", example_to: "b39" },
      row("phi_chuc_nang", "Yêu cầu phi chức năng", "b59", 2, 7),
      row("phan_quyen", "Phân quyền", "b63", 2, 4),
    ],
  });
}

export function srsPlain(): Labels {
  return labelsSchema.parse({
    fields: [
      field("ten_du_an", "Tên dự án", "Phần mềm quản lý kho"),
      field("khach_hang", "Khách hàng", "Công ty Thực phẩm Sông Xanh"),
      field("nguoi_viet", "Người viết"),
      field("ngay_viet", "Ngày viết"),
      field("tong_quan", "Tổng quan"),
      field("so_muc", "Số mục"),
      field("ten_yeu_cau", "Tên yêu cầu"),
      field("ma_yeu_cau", "Mã yêu cầu"),
      field("do_uu_tien", "Độ ưu tiên"),
      field("cac_buoc", "Các bước"),
      field("rang_buoc", "Ràng buộc"),
      field("nghiem_thu", "Tiêu chí nghiệm thu"),
    ],
    blocks: [
      { id: "b3", text: "Người viết: {{nguoi_viet}} – Ngày: {{ngay_viet}}" },
      { id: "b8", text: "2.{{so_muc}}. {{ten_yeu_cau}}" },
      { id: "b9", text: "Mã yêu cầu: {{ma_yeu_cau}}" },
      { id: "b10", text: "Độ ưu tiên: {{do_uu_tien}}" },
      { id: "b15", text: "Ràng buộc: {{rang_buoc}}" },
    ],
    contents: [
      { field: "tong_quan", from: "b5", to: "b6" },
      { field: "cac_buoc", from: "b12", to: "b14" },
      { field: "nghiem_thu", from: "b33", to: "b34" },
    ],
    repeats: [{ name: "yeu_cau", label: "Yêu cầu", region_from: "b8", region_to: "b31", example_from: "b8", example_to: "b15" }],
  });
}

"""Generates the sample of the built-in SRS template. All content is made up.

Usage: python3 packs/srs/generate.py   (needs python-docx and Pillow)

Fuku builds the template from this sample and labels.json, exactly as it does with a user's own document.
"""

import re
import sys
import zipfile
from pathlib import Path

from docx import Document
from docx.enum.section import WD_SECTION
from docx.enum.table import WD_TABLE_ALIGNMENT
from docx.enum.text import WD_ALIGN_PARAGRAPH, WD_BREAK
from docx.oxml import parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Cm, Pt, RGBColor

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE.parent.parent / "fixtures"))
from generate_docx import add_field, element, list_item, new_list, shade, table_of_contents, write_cell  # noqa: E402

FONT = "Times New Roman"
ACCENT = "1F3A5F"
SHADE = "E8EEF5"
W = nsdecls("w")


def set_look(document):
    normal = document.styles["Normal"]
    normal.font.name = FONT
    normal.element.rPr.rFonts.set(qn("w:eastAsia"), FONT)
    normal.font.size = Pt(13)
    normal.paragraph_format.space_after = Pt(6)
    normal.paragraph_format.line_spacing = 1.15
    for level, size, before in ((1, 16, 18), (2, 14, 12), (3, 13, 10)):
        style = document.styles[f"Heading {level}"]
        style.font.name = FONT
        fonts = style.element.rPr.rFonts
        for name in ("asciiTheme", "hAnsiTheme", "eastAsiaTheme", "cstheme"):
            fonts.attrib.pop(qn("w:" + name), None)
        fonts.set(qn("w:eastAsia"), FONT)
        style.font.size = Pt(size)
        style.font.bold = True
        style.font.color.rgb = RGBColor.from_string(ACCENT)
        style.paragraph_format.space_before = Pt(before)
        style.paragraph_format.space_after = Pt(6)
        style.paragraph_format.keep_with_next = True


def number_headings(document):
    """Numbers the headings 1, 1.1, 1.1.1 the way Word does."""
    numbering = document.part.numbering_part.element
    levels = "".join(
        f'<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:pStyle w:val="Heading{i + 1}"/>'
        f'<w:lvlText w:val="{".".join(f"%{n + 1}" for n in range(i + 1))}{"." if i == 0 else ""}"/><w:lvlJc w:val="left"/>'
        f'<w:pPr><w:ind w:left="{(454, 624, 794)[i]}" w:hanging="{(454, 624, 794)[i]}"/></w:pPr></w:lvl>'
        for i in range(3)
    )
    ids = [int(a.get(qn("w:abstractNumId"))) for a in numbering.findall(qn("w:abstractNum"))]
    numbering.insert(len(ids), parse_xml(f'<w:abstractNum {W} w:abstractNumId="{max(ids) + 1}"><w:multiLevelType w:val="multilevel"/>{levels}</w:abstractNum>'))
    num_id = max(int(n.get(qn("w:numId"))) for n in numbering.findall(qn("w:num"))) + 1
    numbering.append(parse_xml(f'<w:num {W} w:numId="{num_id}"><w:abstractNumId w:val="{max(ids) + 1}"/></w:num>'))
    for level in range(3):
        properties = document.styles[f"Heading {level + 1}"].element.get_or_add_pPr()
        properties.insert(0, parse_xml(f'<w:numPr {W}><w:ilvl w:val="{level}"/><w:numId w:val="{num_id}"/></w:numPr>'))
        # The schema wants keepNext and keepLines first.
        for name in ("w:keepLines", "w:keepNext"):
            node = properties.find(qn(name))
            if node is not None:
                properties.remove(node)
                properties.insert(0, node)


def grid(document, rows, widths, header=True, labels=False):
    result = document.add_table(rows=0, cols=len(widths))
    result.style = "Table Grid"
    result.alignment = WD_TABLE_ALIGNMENT.CENTER
    result.autofit = False
    for column, width in zip(result.columns, widths):
        column.width = Cm(width)
    for i, row in enumerate(rows):
        added = result.add_row()
        properties = added._tr.get_or_add_trPr()
        # Long cells may continue on the next page; short rows look better in one piece.
        if all(isinstance(text, str) for text in row):
            element("w:cantSplit", properties)
        if header and i == 0:
            element("w:tblHeader", properties)
        for j, (cell, text) in enumerate(zip(added.cells, row)):
            cell.width = Cm(widths[j])
            strong = (header and i == 0) or (labels and j == 0)
            write_cell(cell, text if isinstance(text, str) else "", bold=strong)
            cell.paragraphs[0].paragraph_format.space_after = Pt(2)
            if strong:
                shade(cell, SHADE)
            if not isinstance(text, str):
                cell._tc.remove(cell.paragraphs[0]._p)
                numbers = new_list(document)
                for line in text:
                    list_item(cell, line, numbers).paragraph_format.space_after = Pt(2)
    return result


def centered(document, text, size, bold=True, before=0):
    paragraph = document.add_paragraph()
    paragraph.alignment = WD_ALIGN_PARAGRAPH.CENTER
    paragraph.paragraph_format.space_before = Pt(before)
    run = paragraph.add_run(text)
    run.bold = bold
    run.font.size = Pt(size)
    run.font.color.rgb = RGBColor.from_string(ACCENT)


def use_case(document, code, name, actors, about, before, after, steps, exceptions, rules, sources):
    document.add_heading(f"{code} – {name}", 3)
    grid(document, [("Tác nhân", actors), ("Mô tả", about), ("Tiền điều kiện", before), ("Kết quả", after),
                    ("Luồng chính", steps), ("Luồng thay thế", exceptions), ("Quy tắc nghiệp vụ", rules), ("Nguồn", sources)],
         (3.8, 12.7), header=False, labels=True)


def main():
    document = Document()
    set_look(document)
    number_headings(document)
    document.core_properties.title = "Đặc tả yêu cầu phần mềm"
    document.core_properties.author = "Fuku"
    section = document.sections[0]
    section.page_width, section.page_height = Cm(21), Cm(29.7)
    section.left_margin, section.right_margin, section.top_margin, section.bottom_margin = Cm(2.5), Cm(2), Cm(2), Cm(2)

    centered(document, "TÀI LIỆU ĐẶC TẢ YÊU CẦU PHẦN MỀM", 20, before=150)
    centered(document, "Cổng Đặt phòng họp Mộc Lan", 18, before=12)
    document.add_paragraph().paragraph_format.space_after = Pt(60)
    grid(document, [("Mã tài liệu", "ML-SRS-01"), ("Phiên bản", "1.0"), ("Ngày", "05/01/2026"), ("Người lập", "Đỗ Khánh Vy"), ("Người duyệt", "Hồ Đức Long")],
         (5, 8), header=False, labels=True)

    body = document.add_section(WD_SECTION.NEW_PAGE)
    body.header.is_linked_to_previous = body.footer.is_linked_to_previous = False
    header = body.header.paragraphs[0]
    header.add_run("Cổng Đặt phòng họp Mộc Lan – Đặc tả yêu cầu phần mềm").font.size = Pt(10)
    footer = body.footer.paragraphs[0]
    footer.alignment = WD_ALIGN_PARAGRAPH.RIGHT
    footer.add_run("Trang ")
    add_field(footer, "PAGE", "2")
    footer.add_run(" / ")
    add_field(footer, "NUMPAGES", "6")

    centered(document, "LỊCH SỬ THAY ĐỔI", 14)
    grid(document, [("Phiên bản", "Ngày", "Người sửa", "Nội dung"), ("0.9", "02/01/2026", "Bùi Gia Hân", "Bản nháp"), ("1.0", "05/01/2026", "Đỗ Khánh Vy", "Hoàn thiện")], (2.5, 3, 4.5, 6.5))
    centered(document, "MỤC LỤC", 14, before=18)
    table_of_contents(document, [(1, "Giới thiệu", 3), (2, "Mục đích", 3), (1, "Yêu cầu chức năng", 4), (3, "UC01 – Đặt phòng", 4)])
    document.add_paragraph().add_run().add_break(WD_BREAK.PAGE)

    document.add_heading("Giới thiệu", 1)
    document.add_heading("Mục đích", 2)
    document.add_paragraph("Tài liệu mô tả chức năng đặt phòng họp cho nhân viên tòa nhà.")
    document.add_paragraph("Đối tượng đọc là nhóm phát triển và ban quản lý tòa nhà.")
    document.add_heading("Phạm vi", 2)
    document.add_paragraph("Bản đầu gồm các việc sau:")
    bullets = new_list(document, bullet=True)
    list_item(document, "Đặt và trả phòng họp.", bullets)
    list_item(document, "Xem lịch theo tầng.", bullets)
    document.add_heading("Thuật ngữ", 2)
    grid(document, [("Thuật ngữ", "Giải thích"), ("Ca họp", "Khoảng 30 phút liên tục"), ("Phòng chờ", "Phòng chưa ai đặt")], (4.5, 12))
    document.add_heading("Tài liệu nguồn", 2)
    grid(document, [("Mã", "Tên tài liệu"), ("TL1", "Biên bản khảo sát tòa nhà.docx"), ("TL2", "Danh sách phòng.xlsx")], (2.5, 14))

    document.add_heading("Mô tả tổng quan", 1)
    document.add_heading("Bối cảnh", 2)
    document.add_paragraph("Hiện nay lễ tân ghi lịch phòng vào sổ giấy.")
    document.add_paragraph("Việc trùng lịch xảy ra hằng tuần.")
    document.add_heading("Người dùng", 2)
    grid(document, [("Vai trò", "Mô tả"), ("Nhân viên", "Đặt phòng cho nhóm của mình"), ("Lễ tân", "Theo dõi và hỗ trợ")], (4.5, 12))
    document.add_heading("Ràng buộc", 2)
    limits = new_list(document, bullet=True)
    list_item(document, "Chạy trên trình duyệt có sẵn.", limits)
    list_item(document, "Dùng tài khoản nội bộ tòa nhà.", limits)

    document.add_heading("Yêu cầu chức năng", 1)
    document.add_heading("Quản lý lịch phòng", 2)
    use_case(document, "UC01", "Đặt phòng", "Nhân viên", "Nhân viên giữ một phòng trống.", "Đã đăng nhập.", "Phòng được giữ cho nhân viên.",
             ["Chọn tầng và giờ.", "Chọn phòng rồi xác nhận."], ["Hết phòng: gợi ý giờ khác."], ["Tối đa 4 ca mỗi ngày.", "Đặt trước 14 ngày."], "TL1 đoạn 3, 4")
    use_case(document, "UC02", "Trả phòng", "Nhân viên, Lễ tân", "Trả lại phòng khi họp xong sớm.", "Có lịch đang dùng.", "Phòng trống trở lại.",
             ["Mở lịch của tôi.", "Nhấn Trả phòng."], ["Quá giờ: hệ thống tự trả."], ["Giữ lịch sử trong 6 tháng."], "TL1 đoạn 9")
    document.add_heading("Báo cáo sử dụng", 2)
    use_case(document, "UC03", "Xem thống kê", "Lễ tân", "Xem tỷ lệ dùng phòng theo tuần.", "Có quyền xem báo cáo.", "Bảng thống kê được hiển thị.",
             ["Chọn tuần.", "Hệ thống hiện biểu đồ."], ["Chưa có số liệu: báo không có dữ liệu."], ["Số liệu cập nhật mỗi giờ."], "TL2 đoạn 5")

    document.add_heading("Yêu cầu phi chức năng", 1)
    grid(document, [("Mã", "Nhóm", "Yêu cầu", "Nguồn"), ("NFR01", "Hiệu năng", "Trang lịch mở trong 2 giây.", "TL1 đoạn 15"), ("NFR02", "Bảo mật", "Khóa phiên sau 20 phút không dùng.", "TL1 đoạn 17")], (2, 3.2, 8, 3.3))

    document.add_heading("Điểm cần xác nhận", 1)
    document.add_paragraph("Các nội dung dưới đây chưa có trong tài liệu nguồn và cần được xác nhận trước khi triển khai.")
    grid(document, [("Mục", "Nội dung cần xác nhận"), ("UC01", "Có cho khách ngoài đặt phòng không"), ("UC03", "Ai được xem báo cáo")], (3, 13.5))
    save(document, HERE / "sample.docx")


def save(document, path):
    """Saves without timestamps, so that the file only changes when its content does."""
    document.save(path)
    with zipfile.ZipFile(path) as archive:
        parts = [(name, archive.read(name)) for name in archive.namelist()]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, data in parts:
            if name == "docProps/core.xml":
                data = re.sub(rb"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", b"2026-01-05T00:00:00Z", data)
            archive.writestr(zipfile.ZipInfo(name), data, zipfile.ZIP_DEFLATED)


main()

"""Generates the synthetic Excel samples used by the tests. All names and data are made up.

Usage: python3 fixtures/generate_xlsx.py [folder]   (needs XlsxWriter, openpyxl, Pillow and LibreOffice)

- testcase-modules.xlsx: one sheet per module with test cases, a list of modules and a report with a chart
- testcase-flat.xlsx: all test cases on one sheet, in groups, with merged cells and an active filter

LibreOffice computes the formulas, because Excel files normally contain the last results. Afterwards the files get
some things that only Excel writes: shared formulas, and the folder where the file was saved.
"""

import io
import re
import subprocess
import sys
import tempfile
import zipfile
from datetime import date, datetime
from pathlib import Path

import xlsxwriter
from openpyxl import load_workbook
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
FONT = {"font_name": "Times New Roman", "font_size": 11, "valign": "top"}


class Book:
    """A workbook that is written twice: the second time with the results of its formulas."""

    def __init__(self, path, fill, properties):
        self.path = path
        self.results = {}
        self.write(fill, properties)
        # LibreOffice only computes formulas that have no result yet.
        rewrite(path, {"xl/worksheets/": lambda xml: re.sub("</f><v>[^<]*</v>", "</f>", xml)})
        with tempfile.TemporaryDirectory() as folder:
            profile = f"-env:UserInstallation=file://{folder}/profile"
            command = ["soffice", "--headless", profile, "--convert-to", "xlsx", "--outdir", folder, path]
            subprocess.run(command, check=True, capture_output=True)
            computed = load_workbook(Path(folder) / path.name, data_only=True)
            for name, cell in self.results:
                self.results[name, cell] = computed[name][cell].value
        self.write(fill, properties)

    def write(self, fill, properties):
        self.file = xlsxwriter.Workbook(self.path)
        self.file.set_properties({**properties, "created": datetime(2026, 3, 2)})
        self.formats = {}
        fill(self)
        self.file.close()

    def format(self, **changes):
        key = tuple(sorted(changes.items()))
        if key not in self.formats:
            self.formats[key] = self.file.add_format({**FONT, **changes})
        return self.formats[key]

    def formula(self, sheet, cell, text, style):
        value = self.results.setdefault((sheet.name, cell), 0)
        sheet.write_formula(cell, text, style, "" if value is None else value)


def share_formulas(xml, column, first, last):
    """Stores a formula that was filled down only once, like Excel does."""
    number = len(re.findall('t="shared" ref=', xml))
    for row in range(first, last + 1):
        old = re.compile(rf'(<c r="{column}{row}"[^>]*>)<f>([^<]*)</f>')
        new = rf'\1<f t="shared" ref="{column}{first}:{column}{last}" si="{number}">\2</f>' if row == first else rf'\1<f t="shared" si="{number}"/>'
        xml, count = old.subn(new, xml)
        assert count == 1, f"{column}{row}"
    return xml


def rewrite(path, changes):
    """Edits the parts of a finished file whose names start like this."""
    with zipfile.ZipFile(path) as archive:
        parts = [(entry, archive.read(entry)) for entry in archive.infolist()]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for entry, data in parts:
            for name, change in changes.items():
                if entry.filename.startswith(name):
                    data = change(data.decode()).encode()
            archive.writestr(entry, data)


def saved_in(folder):
    path = (
        '<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">'
        '<mc:Choice Requires="x15"><x15ac:absPath url="%s" '
        'xmlns:x15ac="http://schemas.microsoft.com/office/spreadsheetml/2010/11/ac"/></mc:Choice></mc:AlternateContent>'
    )
    main = "<workbook "
    prefix = '<workbook xmlns:x15="http://schemas.microsoft.com/office/spreadsheetml/2010/11/main" '
    return lambda xml: xml.replace(main, prefix, 1).replace("<bookViews>", path % folder + "<bookViews>", 1)


def logo():
    image = Image.new("RGB", (220, 90), "white")
    draw = ImageDraw.Draw(image)
    draw.rectangle([3, 3, 216, 86], outline="#0B7A4B", width=5)
    draw.text((60, 38), "SONG XANH", fill="#0B7A4B")
    data = io.BytesIO()
    image.save(data, "PNG")
    data.seek(0)
    return data


def modules(book):
    """The layout many Vietnamese teams use: cover, list of modules, one sheet per module, report."""
    project = "Đặt lịch khám An Tâm"
    cell = book.format(border=1, text_wrap=True)
    centre = book.format(border=1, align="center")
    day = book.format(border=1, num_format="dd/mm/yyyy", align="center")
    head = book.format(border=1, bold=True, bg_color="#1F4E78", font_color="white", align="center", text_wrap=True)
    label = book.format(border=1, bold=True, bg_color="#DDEBF7")
    title = book.format(bold=True, font_size=18, align="center")

    cover = book.file.add_worksheet("Trang bìa")
    cover.set_column("A:A", 3)
    cover.set_column("B:F", 20)
    cover.merge_range("B2:F2", "TÀI LIỆU TEST CASE", title)
    for row, (name, value) in enumerate(
        [
            ("Tên dự án", project),
            ("Mã tài liệu", "AT-TC"),
            ("Phiên bản", "1.2"),
            ("Tên file", None),
            ("Người viết", "Trần Minh Anh"),
            ("Ngày phát hành", date(2026, 3, 15)),
        ],
        start=4,
    ):
        cover.write(f"B{row}", name, label)
        cover.merge_range(f"C{row}:F{row}", "", cell)
        if value is None:
            book.formula(cover, f"C{row}", '=C5&"_v"&C6&".xlsx"', cell)
        elif isinstance(value, date):
            cover.write_datetime(f"C{row}", value, day)
        else:
            cover.write_string(f"C{row}", value, cell)
    cover.write("B11", "Lịch sử thay đổi", book.format(bold=True, font_size=13))
    for column, name in zip("BCDEF", ["Ngày", "Phiên bản", "Mục thay đổi", "Mô tả", "Người sửa"]):
        cover.write(f"{column}12", name, head)
    changes = [
        (date(2026, 2, 20), "1.0", "Toàn bộ", "Viết mới", "Trần Minh Anh"),
        (date(2026, 3, 2), "1.1", "Đăng nhập", "Thêm trường hợp nhập sai mật khẩu nhiều lần", "Lê Quốc Huy"),
        (date(2026, 3, 15), "1.2", "Nhắc lịch", "Bổ sung nhắc lịch qua Zalo", "Trần Minh Anh"),
    ]
    for row, (when, *texts) in enumerate(changes, start=13):
        cover.write_datetime(f"B{row}", when, day)
        for column, text in zip("CDEF", texts):
            cover.write_string(f"{column}{row}", text, cell)

    names = [
        ("Đăng nhập", "Đăng nhập bằng số điện thoại và mã OTP", "UC-01, UC-02", "Lê Quốc Huy"),
        ("Đặt lịch khám", "Chọn bác sĩ, chọn giờ và đặt lịch", "UC-03", "Ngô Thị Lan"),
        ("Nhắc lịch", "Nhắc người bệnh trước giờ khám", "UC-04", "Lê Quốc Huy"),
    ]
    index = book.file.add_worksheet("Danh sách")
    index.set_column("A:A", 6)
    index.set_column("B:E", 28)
    index.merge_range("A1:E1", f"DANH SÁCH CHỨC NĂNG – {project.upper()}", title)
    for column, name in zip("ABCDE", ["STT", "Chức năng", "Trang tính", "Mô tả", "Điều kiện chung"]):
        index.write(f"{column}3", name, head)
    link = book.format(border=1, font_color="blue", underline=1)
    for row, (name, about, _, _) in enumerate(names, start=4):
        book.formula(index, f"A{row}", "=ROW()-3", centre)
        index.write_string(f"B{row}", name, cell)
        index.write_url(f"C{row}", f"internal:'{name}'!A1", link, name, "Mở trang")
        index.write_string(f"D{row}", about, cell)
        index.write_string(f"E{row}", "Người bệnh đã cài ứng dụng" if row > 4 else "", cell)

    cases = {
        "Đăng nhập": [
            ("Đăng nhập đúng OTP", "Đã có tài khoản", "1. Nhập số điện thoại\n2. Nhập OTP", "0912345678", "Vào trang chủ", "Đạt", date(2026, 3, 10), "Huy", ""),
            ("Nhập sai OTP", "Đã có tài khoản", "1. Nhập số điện thoại\n2. Nhập OTP sai", "000000", "Báo \"Mã OTP không đúng\"", "Lỗi", date(2026, 3, 10), "Huy", "BUG-17"),
            ("Nhập sai OTP 5 lần", "Đã có tài khoản", "Nhập OTP sai 5 lần liên tiếp", "", "Khoá đăng nhập 15 phút", "Chưa chạy", None, "", ""),
            ("Bỏ trống số điện thoại", "", "Nhấn Tiếp tục khi chưa nhập", "", "Nút Tiếp tục bị mờ", "Đạt", date(2026, 3, 11), "Huy", ""),
        ],
        "Đặt lịch khám": [
            ("Đặt lịch thành công", "Đã đăng nhập", "1. Chọn bác sĩ\n2. Chọn giờ\n3. Nhấn Đặt lịch", "BS. Hoà, 09:00", "Hiện mã lịch hẹn", "Đạt", date(2026, 3, 12), "Lan", ""),
            ("Giờ đã có người đặt", "Đã đăng nhập", "Chọn giờ vừa bị người khác đặt", "BS. Hoà, 09:00", "Báo giờ đã hết, gợi ý giờ khác", "Bỏ qua", None, "", "Chờ dữ liệu"),
        ],
        "Nhắc lịch": [
            ("Nhắc trước 1 ngày", "Có lịch hẹn ngày mai", "Chờ tới 08:00", "", "Nhận tin nhắn nhắc lịch", "Đạt", date(2026, 3, 13), "Huy", ""),
            ("Nhắc qua Zalo", "Đã liên kết Zalo", "Chờ tới 08:00", "", "Nhận tin nhắn Zalo", "Chưa chạy", None, "", ""),
            ("Không nhắc lịch đã huỷ", "Lịch hẹn đã huỷ", "Chờ tới 08:00", "", "Không có tin nhắn", "Đạt", date(2026, 3, 13), "Huy", ""),
        ],
    }
    for name, _, requirement, tester in names:
        sheet = book.file.add_worksheet(name)
        sheet.set_column("A:A", 12)
        sheet.set_column("B:F", 26)
        sheet.set_column("G:J", 12)
        for row, (text, value) in enumerate([("Chức năng", name), ("Yêu cầu", requirement), ("Người kiểm thử", tester)], 1):
            sheet.write(f"A{row}", text, label)
            sheet.merge_range(f"B{row}:E{row}", value, cell)
        for column, text in zip("ABCDE", ["Đạt", "Lỗi", "Chưa chạy", "Bỏ qua", "Tổng số"]):
            sheet.write(f"{column}5", text, head)
            if column < "E":
                book.formula(sheet, f"{column}6", f"=COUNTIF($G$9:$G$200,{column}5)", centre)
        book.formula(sheet, "E6", "=COUNTA(B9:B200)", centre)
        headings = ["Mã", "Tên test case", "Điều kiện trước", "Các bước", "Dữ liệu", "Kết quả mong đợi", "Kết quả", "Ngày chạy", "Người chạy", "Ghi chú"]
        for column, text in zip("ABCDEFGHIJ", headings):
            sheet.write(f"{column}8", text, head)
        for row, case in enumerate(cases[name], start=9):
            book.formula(sheet, f"A{row}", f'=IF(B{row}="","",$B$2&"-"&TEXT(ROW()-8,"00"))', centre)
            for column, value in zip("BCDEFGHIJ", case):
                if isinstance(value, date):
                    sheet.write_datetime(f"{column}{row}", value, day)
                elif column == "H":
                    sheet.write_blank(f"{column}{row}", None, day)
                else:
                    sheet.write_string(f"{column}{row}", value, cell)
        results = {"validate": "list", "source": ["Đạt", "Lỗi", "Chưa chạy", "Bỏ qua"], "input_title": "Kết quả", "input_message": f"Kết quả chạy thử {project}"}
        sheet.data_validation("G9:G200", results)
        sheet.conditional_format("G9:G200", {"type": "cell", "criteria": "==", "value": '"Lỗi"', "format": book.file.add_format({"bg_color": "#FFC7CE"})})
        sheet.conditional_format("A9:J200", {"type": "formula", "criteria": '=$G9="Bỏ qua"', "format": book.file.add_format({"font_color": "#808080"})})
        sheet.autofilter(7, 0, 7 + len(cases[name]), 9)
        sheet.freeze_panes(8, 2)
        sheet.set_landscape()
        sheet.repeat_rows(7)
        sheet.set_footer(f"&L&\"Times New Roman,Italic\"&9{project}&RTrang &P/&N")

    report = book.file.add_worksheet("Báo cáo")
    report.set_column("B:B", 24)
    report.merge_range("A1:G1", "BÁO CÁO KẾT QUẢ KIỂM THỬ", title)
    for column, name in zip("ABCDEFG", ["STT", "Chức năng", "Đạt", "Lỗi", "Chưa chạy", "Bỏ qua", "Tổng số"]):
        report.write(f"{column}4", name, head)
    for number, (name, *_) in enumerate(names, start=1):
        row = number + 4
        report.write_number(f"A{row}", number, centre)
        book.formula(report, f"B{row}", f"='{name}'!B1", cell)
        for column, source in zip("CDEFG", "ABCDE"):
            book.formula(report, f"{column}{row}", f"='{name}'!{source}6", centre)
    report.merge_range("A8:B8", "Tổng cộng", label)
    for column in "CDEFG":
        book.formula(report, f"{column}8", f"=SUM({column}5:{column}7)", label)
    report.write("B10", "Tỷ lệ đã chạy", label)
    book.formula(report, "C10", "=IF(G8=0,0,(C8+D8)/G8)", book.format(border=1, num_format="0.0%"))
    report.write("B11", "Tỷ lệ đạt", label)
    book.formula(report, "C11", "=IF(G8=0,0,C8/G8)", book.format(border=1, num_format="0.0%"))
    chart = book.file.add_chart({"type": "column", "subtype": "stacked"})
    for column, colour in [("C", "#70AD47"), ("D", "#C00000"), ("E", "#A5A5A5")]:
        chart.add_series({
            "name": f"='Báo cáo'!${column}$4",
            "categories": "='Báo cáo'!$B$5:$B$7",
            "values": f"='Báo cáo'!${column}$5:${column}$7",
            "fill": {"color": colour},
        })
    chart.set_title({"name": f"Kết quả kiểm thử {project}"})
    report.insert_chart("I4", chart)


def flat(book):
    """All test cases on one sheet: groups as merged rows, sub-groups as merged cells, results of two rounds."""
    project, customer = "Phần mềm quản lý kho", "Công ty Thực phẩm Sông Xanh"
    cell = book.format(border=1, text_wrap=True)
    centre = book.format(border=1, align="center")
    day = book.format(border=1, num_format="d/m/yyyy", align="center")
    head = book.format(border=1, bold=True, bg_color="#0B7A4B", font_color="white", align="center", text_wrap=True)
    group = book.format(border=1, bold=True, bg_color="#E2EFDA")
    sheet = book.file.add_worksheet("Test case")
    lists = book.file.add_worksheet("Danh mục")

    sheet.set_column("A:A", 5)
    sheet.set_column("B:C", 14)
    sheet.set_column("D:F", 30)
    sheet.set_column("G:L", 11)
    sheet.insert_image("A1", "logo.png", {"image_data": logo(), "x_scale": 0.6, "y_scale": 0.5, "description": "Logo Sông Xanh"})
    sheet.merge_range("D1:I2", f"TEST CASE {project.upper()}", book.format(bold=True, font_size=16, align="center"))
    sheet.merge_range("A4:D4", f"Khách hàng: {customer}", book.format(bold=True))
    bold, plain = book.format(bold=True), book.format()
    sheet.merge_range("E4:I4", "", plain)
    sheet.write_rich_string("E4", bold, "Phiên bản: ", plain, "2.1 – Ngày: 5/6/2026", plain)
    sheet.write("A5", "Tổng số", bold)
    book.formula(sheet, "C5", "=COUNTA(C9:C19)", plain)
    sheet.write("D5", "Đã đạt (lần cuối)", bold)
    book.formula(sheet, "E5", '=COUNTIFS(J9:J19,"Pass")+COUNTIFS(G9:G19,"Pass",J9:J19,"")', plain)

    columns = ["STT", "Màn hình", "Mã", "Mô tả", "Các bước", "Kết quả mong đợi"]
    for column, name in zip("ABCDEF", columns):
        sheet.merge_range(f"{column}7:{column}8", name, head)
    sheet.merge_range("G7:I7", "Lần 1", head)
    sheet.merge_range("J7:K7", "Lần 2", head)
    sheet.merge_range("L7:L8", "Ưu tiên", head)
    for column, name in zip("GHIJK", ["Kết quả", "Ngày", "Người chạy", "Kết quả", "Ngày"]):
        sheet.write(f"{column}8", name, head)
    sheet.write_comment("G8", "Chọn trong danh sách. Hỏi Nam nếu chưa rõ.", {"author": "Phạm Hoài Nam"})

    groups = [
        ("I. Nhập kho", [
            ("Phiếu nhập", "KHO-NK-01", "Tạo phiếu nhập hợp lệ", "1. Mở Phiếu nhập\n2. Nhập 3 mặt hàng\n3. Nhấn Lưu", "Phiếu được lưu, tồn kho tăng", "Pass", date(2026, 6, 1), "Nam", "", None, 1),
            ("", "KHO-NK-02", "Bỏ trống nhà cung cấp", "Để trống nhà cung cấp rồi nhấn Lưu", "Báo thiếu nhà cung cấp", "Fail", date(2026, 6, 1), "Nam", "Pass", date(2026, 6, 4), 2),
            ("", "KHO-NK-03", "Số lượng âm", "Nhập số lượng -5", "Không cho nhập", "Pass", date(2026, 6, 1), "Nam", "", None, 2),
            ("Quét mã", "KHO-NK-04", "Quét mã vạch hợp lệ", "Quét mã 8934567890123", "Hiện đúng tên hàng", "Blocked", None, "", "Pass", date(2026, 6, 5), 1),
        ]),
        ("II. Xuất kho", [
            ("Phiếu xuất", "KHO-XK-01", "Xuất quá số tồn", "Xuất 100 khi tồn 40", "Báo không đủ hàng", "Pass", date(2026, 6, 2), "Vy", "", None, 1),
            ("", "KHO-XK-02", "Huỷ phiếu xuất", "Mở phiếu đã lưu rồi nhấn Huỷ", "Tồn kho trở lại như cũ", "Fail", date(2026, 6, 2), "Vy", "Fail", date(2026, 6, 5), 3),
        ]),
        ("III. Báo cáo", [
            ("Tồn kho", "KHO-BC-01", "Xem tồn theo ngày", "Chọn ngày 31/5/2026", "Số liệu khớp phiếu", "N/A", None, "", "", None, 2),
            ("Xuất Excel", "KHO-BC-02", "Tải file Excel", "Nhấn Xuất Excel", "File mở được, đủ cột", "Pass", date(2026, 6, 3), "Vy", "", None, 3),
        ]),
    ]
    row = 9
    for name, cases in groups:
        sheet.merge_range(f"A{row}:L{row}", name, group)
        for offset, (screen, *texts, result, when, tester, second, again, priority) in enumerate(cases):
            row += 1
            book.formula(sheet, f"A{row}", f"=MAX(A$9:A{row - 1})+1", centre)
            # An empty screen belongs to the merged cell above.
            covered = 0
            while screen and offset + covered + 1 < len(cases) and not cases[offset + covered + 1][0]:
                covered += 1
            if covered:
                sheet.merge_range(f"B{row}:B{row + covered}", screen, cell)
            elif screen:
                sheet.write_string(f"B{row}", screen, cell)
            for column, text in zip("CDEF", texts):
                sheet.write_string(f"{column}{row}", text, cell)
            for column, text in zip("GIJ", [result, tester, second]):
                sheet.write_string(f"{column}{row}", text, centre)
            for column, value in [("H", when), ("K", again)]:
                if value:
                    sheet.write_datetime(f"{column}{row}", value, day)
                else:
                    sheet.write_blank(f"{column}{row}", None, day)
            sheet.write_number(f"L{row}", priority, centre)
        row += 1
    last = row - 1
    sheet.write(f"A{row + 1}", "Người lập: Phạm Hoài Nam", book.format(italic=True))

    for area in [f"G9:G{last}", f"J9:J{last}"]:
        sheet.data_validation(area, {"validate": "list", "source": "='Danh mục'!$A$2:$A$5"})
        for text, colour in [("Pass", "#C6EFCE"), ("Fail", "#FFC7CE")]:
            sheet.conditional_format(area, {"type": "text", "criteria": "begins with", "value": text, "format": book.file.add_format({"bg_color": colour})})
    sheet.data_validation(f"L9:L{last}", {"validate": "integer", "criteria": "between", "minimum": 1, "maximum": 3})
    # Only failed cases are shown, the way somebody left the file.
    sheet.autofilter(f"A8:L{last}")
    sheet.filter_column("G", "x == Fail")
    for number, result in enumerate([None] + [case[5] for case in groups[0][1]] + [None] + [case[5] for case in groups[1][1]] + [None] + [case[5] for case in groups[2][1]]):
        if result != "Fail":
            sheet.set_row(number + 8, None, None, {"hidden": True})
    sheet.freeze_panes(8, 4)
    sheet.set_landscape()
    sheet.repeat_rows(6, 7)
    sheet.print_area(f"A1:L{last}")
    sheet.fit_to_pages(1, 0)
    sheet.set_footer(f"&L{customer}&RTrang &P")

    lists.write("A1", "Kết quả", bold)
    for number, text in enumerate(["Pass", "Fail", "Blocked", "N/A"], start=2):
        lists.write_string(f"A{number}", text, plain)
    lists.hide()


def main():
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
    path = folder / "testcase-modules.xlsx"
    Book(path, modules, {"author": "Trần Minh Anh", "company": "Bệnh viện An Tâm", "title": "Test case An Tâm"})
    rewrite(path, {
        "xl/workbook.xml": saved_in("C:\\Users\\minhanh\\An Tâm\\"),
        "xl/worksheets/sheet3.xml": lambda xml: share_formulas(xml, "A", 9, 12),
    })
    path = folder / "testcase-flat.xlsx"
    Book(path, flat, {"author": "Phạm Hoài Nam", "comments": "Bản gửi Sông Xanh"})
    rewrite(path, {
        "xl/workbook.xml": saved_in("D:\\Sông Xanh\\Kho\\"),
        "xl/worksheets/sheet1.xml": lambda xml: share_formulas(xml, "A", 10, 13),
    })


if __name__ == "__main__":
    main()

"""Generates the synthetic Word samples used by the tests. All names and data are made up.

Usage: python3 fixtures/generate_docx.py   (needs python-docx and Pillow)

The samples imitate what Word really saves: text split across runs, tracked changes, comments,
a table of contents, text boxes, footnotes, content controls, merged cells and several sections.
"""

import io
from pathlib import Path

from docx import Document
from docx.enum.section import WD_ORIENT
from docx.enum.text import WD_ALIGN_PARAGRAPH, WD_BREAK
from docx.opc.constants import RELATIONSHIP_TYPE as RT
from docx.opc.packuri import PackURI
from docx.opc.part import Part
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Cm, Pt, RGBColor
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
W = nsdecls("w")


def picture(text, size, color):
    image = Image.new("RGB", size, "white")
    draw = ImageDraw.Draw(image)
    draw.rectangle([2, 2, size[0] - 3, size[1] - 3], outline=color, width=4)
    draw.text((14, size[1] // 2 - 6), text, fill=color)
    data = io.BytesIO()
    image.save(data, "PNG")
    data.seek(0)
    return data


def element(name, parent=None, text=None, **attributes):
    node = OxmlElement(name)
    for key, value in attributes.items():
        node.set(qn("w:" + key), value)
    if text is not None:
        node.text = text
        node.set(qn("xml:space"), "preserve")
    if parent is not None:
        parent.append(node)
    return node


def add_field(paragraph, code, result):
    for kind in ("begin", None, "separate", "result", "end"):
        run = paragraph.add_run()
        if kind is None:
            element("w:instrText", run._r, text=f" {code} ")
        elif kind == "result":
            run.text = result
        else:
            element("w:fldChar", run._r, fldCharType=kind)


def set_look(document):
    normal = document.styles["Normal"]
    normal.font.name = "Times New Roman"
    normal.element.rPr.rFonts.set(qn("w:eastAsia"), "Times New Roman")
    normal.font.size = Pt(12)
    for level, size in ((1, 15), (2, 13), (3, 12)):
        style = document.styles[f"Heading {level}"]
        style.font.name = "Times New Roman"
        style.font.size = Pt(size)
        style.font.color.rgb = RGBColor(0x1F, 0x3A, 0x5F)


def new_list(document, bullet=False):
    """Creates a separate list so that numbering starts from 1, as Word does for each new list."""
    numbering = document.part.numbering_part.element
    ids = [int(a.get(qn("w:abstractNumId"))) for a in numbering.findall(qn("w:abstractNum"))]
    abstract_id = max(ids) + 1
    levels = "".join(
        f'<w:lvl w:ilvl="{i}"><w:start w:val="1"/><w:numFmt w:val="{"bullet" if bullet else "decimal"}"/>'
        f'<w:lvlText w:val="{"•" if bullet else f"%{i + 1}."}"/><w:lvlJc w:val="left"/>'
        f'<w:pPr><w:ind w:left="{360 * (i + 1)}" w:hanging="360"/></w:pPr></w:lvl>'
        for i in range(3)
    )
    abstract = parse_xml(f'<w:abstractNum {W} w:abstractNumId="{abstract_id}"><w:multiLevelType w:val="hybridMultilevel"/>{levels}</w:abstractNum>')
    numbering.insert(len(ids), abstract)
    num_id = max([int(n.get(qn("w:numId"))) for n in numbering.findall(qn("w:num"))] or [0]) + 1
    numbering.append(parse_xml(f'<w:num {W} w:numId="{num_id}"><w:abstractNumId w:val="{abstract_id}"/></w:num>'))
    return num_id


def list_item(container, text, num_id, level=0):
    paragraph = container.add_paragraph(text)
    properties = paragraph._p.get_or_add_pPr()
    numbering = element("w:numPr", properties)
    element("w:ilvl", numbering, val=str(level))
    element("w:numId", numbering, val=str(num_id))
    return paragraph


def write_cell(cell, text, bold=False):
    cell.paragraphs[0].text = ""
    run = cell.paragraphs[0].add_run(text)
    run.bold = bold or None


def shade(cell, color):
    cell._tc.get_or_add_tcPr().append(parse_xml(f'<w:shd {W} w:val="clear" w:color="auto" w:fill="{color}"/>'))


def table(document, header, rows, widths=None):
    result = document.add_table(rows=1, cols=len(header))
    result.style = "Table Grid"
    for cell, text in zip(result.rows[0].cells, header):
        write_cell(cell, text, bold=True)
        shade(cell, "D9E2F3")
    for row in rows:
        for cell, text in zip(result.add_row().cells, row):
            write_cell(cell, text)
    if widths:
        for row in result.rows:
            for cell, width in zip(row.cells, widths):
                cell.width = Cm(width)
    return result


def text_box(paragraph, text):
    """A text box the way Word stores it: a modern shape plus a fallback for Word 2007."""
    content = f'<w:txbxContent><w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:txbxContent>'
    paragraph._p.append(parse_xml(f'''
<w:r {W} xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"
     xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml">
<mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="3600000" cy="400000"/><wp:docPr id="77" name="Text Box 1"/>
<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="3600000" cy="400000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:ln w="6350"><a:solidFill><a:srgbClr val="808080"/></a:solidFill></a:ln></wps:spPr>
<wps:txbx>{content}</wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice>
<mc:Fallback><w:pict><v:shape style="width:283pt;height:31pt"><v:textbox>{content}</v:textbox></v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r>'''))


def tracked(paragraph, inserted=None, deleted=None):
    marks = {"id": "901", "author": "Reviewer", "date": "2026-03-10T09:00:00Z"}
    if deleted:
        run = element("w:r", element("w:del", paragraph._p, **marks))
        element("w:delText", run, text=deleted)
    if inserted:
        run = element("w:r", element("w:ins", paragraph._p, **{**marks, "id": "902"}))
        element("w:t", run, text=inserted)


def footnotes(document, notes):
    body = "".join(f'<w:footnote w:id="{i}"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> {text}</w:t></w:r></w:p></w:footnote>' for i, text in notes.items())
    xml = (f'<w:footnotes {W}><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>'
           f'<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>{body}</w:footnotes>')
    part = Part(PackURI("/word/footnotes.xml"), "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml", xml.encode("utf-8"), document.part.package)
    document.part.relate_to(part, RT.FOOTNOTES)


def table_of_contents(document, entries):
    for i, (level, text, page) in enumerate(entries):
        paragraph = document.add_paragraph()
        paragraph.paragraph_format.left_indent = Cm(0.6 * (level - 1))
        if i == 0:
            element("w:fldChar", paragraph.add_run()._r, fldCharType="begin")
            element("w:instrText", paragraph.add_run()._r, text=' TOC \\o "1-3" \\h \\z \\u ')
            element("w:fldChar", paragraph.add_run()._r, fldCharType="separate")
        paragraph.add_run(f"{text}\t{page}")
        if i == len(entries) - 1:
            element("w:fldChar", paragraph.add_run()._r, fldCharType="end")


def merge_repeated(target, column=0):
    rows = target.rows[1:]
    start = 0
    for i in range(1, len(rows) + 1):
        if i == len(rows) or rows[i].cells[column].text != rows[start].cells[column].text:
            if i - start > 1:
                for row in rows[start + 1 : i]:
                    write_cell(row.cells[column], "")
                rows[start].cells[column].merge(rows[i - 1].cells[column])
                merged = rows[start].cells[column]
                for extra in merged.paragraphs[1:]:
                    extra._p.getparent().remove(extra._p)
            start = i


MODULES = [
    ("Quản lý tài khoản", [
        ("UC-01", "Đăng nhập", "Bệnh nhân, Lễ tân", "Người dùng đăng nhập vào hệ thống bằng email và mật khẩu.", "Người dùng đã có tài khoản.",
         ["Người dùng mở màn hình đăng nhập.", "Người dùng nhập email và mật khẩu rồi nhấn Đăng nhập.", "Hệ thống kiểm tra thông tin và mở trang chủ."],
         ["Sai mật khẩu: hệ thống báo lỗi và cho nhập lại.", "Tài khoản bị khóa: hệ thống hiển thị số tổng đài hỗ trợ."],
         ["Khóa tài khoản sau 5 lần nhập sai liên tiếp.", "Phiên đăng nhập hết hạn sau 30 phút."]),
        ("UC-02", "Đăng ký tài khoản", "Bệnh nhân", "Bệnh nhân mới tạo tài khoản để đặt lịch.", "Email chưa được dùng cho tài khoản khác.",
         ["Bệnh nhân nhập họ tên, email, số điện thoại và mật khẩu.", "Hệ thống gửi mã xác nhận tới email.", "Bệnh nhân nhập mã xác nhận.", "Hệ thống tạo tài khoản."],
         ["Mã xác nhận sai hoặc hết hạn: cho gửi lại mã."],
         ["Mật khẩu có ít nhất 8 ký tự, gồm chữ và số."]),
    ]),
    ("Đặt lịch khám", [
        ("UC-03", "Đặt lịch", "Bệnh nhân", "Bệnh nhân chọn bác sĩ, ngày và khung giờ để đặt lịch khám.", "Bệnh nhân đã đăng nhập.",
         ["Bệnh nhân chọn chuyên khoa và bác sĩ.", "Hệ thống hiển thị các khung giờ còn trống.", "Bệnh nhân chọn khung giờ và xác nhận."],
         ["Khung giờ vừa có người đặt: hệ thống đề nghị chọn giờ khác."],
         ["Mỗi khung giờ kéo dài 20 phút.", "Đặt trước tối đa 30 ngày.", "Mỗi bệnh nhân có tối đa 3 lịch chưa khám."]),
        ("UC-04", "Hủy lịch", "Bệnh nhân, Lễ tân", "Người dùng hủy một lịch khám đã đặt.", "Lịch khám chưa diễn ra.",
         ["Người dùng mở danh sách lịch khám.", "Người dùng chọn lịch và nhấn Hủy.", "Hệ thống yêu cầu xác nhận và trả lại khung giờ trống."],
         ["Còn dưới 2 giờ trước giờ khám: hệ thống không cho hủy trực tuyến."],
         ["Hủy quá 3 lần trong tháng thì phải đặt lịch qua tổng đài."]),
    ]),
]


def srs_use_case():
    document = Document()
    set_look(document)
    properties = document.core_properties
    properties.title = "Đặc tả yêu cầu Hệ thống Đặt lịch khám"
    properties.author = "Trần Minh Anh"
    properties.keywords = "Bệnh viện An Tâm"

    # Cover page
    logo = document.add_paragraph()
    logo.alignment = WD_ALIGN_PARAGRAPH.CENTER
    logo.add_run().add_picture(picture("AN TAM HOSPITAL", (220, 70), "#1F6F78"), width=Cm(4.5))
    for text, size in (("BỆNH VIỆN AN TÂM", 13), ("TÀI LIỆU ĐẶC TẢ YÊU CẦU PHẦN MỀM", 20), ("HỆ THỐNG ĐẶT LỊCH KHÁM", 17)):
        paragraph = document.add_paragraph()
        paragraph.alignment = WD_ALIGN_PARAGRAPH.CENTER
        run = paragraph.add_run(text)
        run.bold = True
        run.font.size = Pt(size)
    box = document.add_paragraph()
    box.alignment = WD_ALIGN_PARAGRAPH.CENTER
    text_box(box, "Tài liệu nội bộ của Bệnh viện An Tâm")
    document.add_paragraph()
    info = document.add_table(rows=0, cols=2)
    info.style = "Table Grid"
    for label, value in (("Mã tài liệu", "AT-SRS-01"), ("Phiên bản", "1.2"), ("Ngày ban hành", "15/03/2026"), ("Người lập", "Trần Minh Anh"), ("Người duyệt", "Lê Quốc Huy")):
        cells = info.add_row().cells
        write_cell(cells[0], label, bold=True)
        write_cell(cells[1], value)
    document.add_paragraph().add_run().add_break(WD_BREAK.PAGE)

    heading = document.add_paragraph()
    heading.add_run("Lịch sử thay đổi").bold = True
    table(document, ["Phiên bản", "Ngày", "Người sửa", "Nội dung thay đổi"],
          [["1.0", "02/02/2026", "Trần Minh Anh", "Tạo mới"], ["1.1", "20/02/2026", "Phạm Thu Hà", "Bổ sung chức năng hủy lịch"], ["1.2", "15/03/2026", "Trần Minh Anh", "Cập nhật quy tắc đặt lịch"]])
    document.add_paragraph()
    contents = document.add_paragraph()
    contents.add_run("Mục lục").bold = True
    entries = [(1, "Giới thiệu", 3), (2, "Mục đích", 3), (2, "Phạm vi", 3), (1, "Yêu cầu chức năng", 4)]
    entries += [(3, f"{uc[0]} – {uc[1]}", 4) for _, cases in MODULES for uc in cases]
    table_of_contents(document, entries)
    document.add_paragraph().add_run().add_break(WD_BREAK.PAGE)

    # Introduction: split runs, tracked changes, a comment, a footnote
    document.add_heading("Giới thiệu", 1)
    document.add_heading("Mục đích", 2)
    purpose = document.add_paragraph("Tài liệu này mô tả yêu cầu của ")
    for piece in ("Hệ thống ", "Đặt lịch ", "khám"):
        purpose.add_run(piece).bold = True
        element("w:proofErr", purpose._p, type="spellStart")
    purpose.add_run(" dành cho Bệnh viện An Tâm")
    tracked(purpose, inserted=", làm cơ sở để thiết kế, lập trình và kiểm thử.", deleted=", làm cơ sở để lập trình.")
    document.add_heading("Phạm vi", 2)
    scope = document.add_paragraph("Hệ thống cho phép bệnh nhân đặt lịch khám qua trang web và ứng dụng di động. Phiên bản đầu gồm các chức năng sau:")
    document.add_comment(scope.runs[0], text="Cần hỏi lại phòng Công tác xã hội.", author="Phạm Thu Hà", initials="PTH")
    bullets = new_list(document, bullet=True)
    for text in ("Đăng ký và quản lý tài khoản bệnh nhân.", "Đặt, đổi và hủy lịch khám.", "Nhắc lịch qua tin nhắn."):
        item = list_item(document, text, bullets)
    note = element("w:r", item._p)
    element("w:footnoteReference", note, id="1")
    footnotes(document, {1: "Chi phí tin nhắn do Bệnh viện An Tâm chi trả."})
    document.add_heading("Thuật ngữ", 2)
    table(document, ["Thuật ngữ", "Giải thích"], [["Khung giờ", "Khoảng thời gian 20 phút dành cho một lượt khám"], ["Lễ tân", "Nhân viên tiếp đón tại quầy"], ["BHYT", "Bảo hiểm y tế"]])

    # Overview: picture with a caption field, content control
    document.add_heading("Mô tả tổng quan", 1)
    document.add_heading("Tác nhân", 2)
    table(document, ["STT", "Tác nhân", "Vai trò"], [["1", "Bệnh nhân", "Đặt và theo dõi lịch khám của mình"], ["2", "Lễ tân", "Xác nhận lịch, hỗ trợ bệnh nhân tại quầy"], ["3", "Quản trị viên", "Quản lý bác sĩ và khung giờ"]])
    document.add_paragraph()
    document.add_heading("Sơ đồ use case", 2)
    diagram = document.add_paragraph()
    diagram.alignment = WD_ALIGN_PARAGRAPH.CENTER
    diagram.add_run().add_picture(picture("Use case diagram: booking", (420, 160), "#7A3E9D"), width=Cm(9))
    caption = document.add_paragraph("Hình ")
    caption.alignment = WD_ALIGN_PARAGRAPH.CENTER
    add_field(caption, "SEQ Hình \\* ARABIC", "1")
    caption.add_run(". Sơ đồ use case tổng quan")

    # Functional requirements: modules contain use cases, each with its own numbered steps
    document.add_heading("Yêu cầu chức năng", 1)
    for module, cases in MODULES:
        document.add_heading(module, 2)
        for code, name, actor, summary, condition, steps, alternatives, rules in cases:
            document.add_heading(f"{code} – {name}", 3)
            details = document.add_table(rows=0, cols=2)
            details.style = "Table Grid"
            for label, value in (("Tác nhân", actor), ("Mô tả", summary), ("Tiền điều kiện", condition)):
                cells = details.add_row().cells
                write_cell(cells[0], label, bold=True)
                shade(cells[0], "F2F2F2")
                write_cell(cells[1], value)
            for label, lines, is_bullet in (("Luồng chính", steps, False), ("Luồng thay thế", alternatives, True)):
                cells = details.add_row().cells
                write_cell(cells[0], label, bold=True)
                shade(cells[0], "F2F2F2")
                num_id = bullets if is_bullet else new_list(document)
                for line in lines:
                    list_item(cells[1], line, num_id)
                cells[1]._tc.remove(cells[1].paragraphs[0]._p)
            for row in details.rows:
                row.cells[0].width, row.cells[1].width = Cm(3.5), Cm(12.5)
            document.add_paragraph().add_run("Quy tắc nghiệp vụ:").bold = True
            for rule in rules:
                list_item(document, rule, bullets)
            document.add_paragraph()

    # Non-functional requirements: first column merged by group
    document.add_heading("Yêu cầu phi chức năng", 1)
    quality = table(document, ["Nhóm", "Mã", "Yêu cầu"], [
        ["Hiệu năng", "NFR-01", "Trang danh sách khung giờ hiển thị trong 2 giây."],
        ["Hiệu năng", "NFR-02", "Phục vụ đồng thời 500 người dùng."],
        ["Bảo mật", "NFR-03", "Mật khẩu được mã hóa khi lưu."],
        ["Bảo mật", "NFR-04", "Ghi nhật ký mọi lần truy cập hồ sơ bệnh nhân."],
        ["Bảo mật", "NFR-05", "Tự đăng xuất sau 30 phút không thao tác."],
        ["Khả dụng", "NFR-06", "Hoạt động 99,5% thời gian trong tháng."],
    ])
    merge_repeated(quality)
    document.add_paragraph()

    # Landscape appendix in its own section
    section = document.add_section()
    section.orientation = WD_ORIENT.LANDSCAPE
    section.page_width, section.page_height = section.page_height, section.page_width
    document.add_heading("Phụ lục: Phân quyền", 1)
    table(document, ["Chức năng", "Bệnh nhân", "Lễ tân", "Quản trị viên"], [["Đặt lịch", "Có", "Có", "Không"], ["Hủy lịch", "Có", "Có", "Không"], ["Quản lý bác sĩ", "Không", "Không", "Có"]])

    # Header, footer
    first = document.sections[0]
    header = first.header.paragraphs[0]
    header.alignment = WD_ALIGN_PARAGRAPH.RIGHT
    header.add_run("Hệ thống Đặt lịch")
    header.add_run(" khám – Đặc tả yêu cầu phần mềm")
    footer = first.footer.paragraphs[0]
    footer.alignment = WD_ALIGN_PARAGRAPH.CENTER
    footer.add_run("AT-SRS-01  |  Trang ")
    add_field(footer, "PAGE", "2")
    footer.add_run(" / ")
    add_field(footer, "NUMPAGES", "9")
    document.save(HERE / "srs-use-case.docx")


def srs_plain():
    """No heading styles and no tables: bold lines with typed numbers, as many teams write."""
    document = Document()
    set_look(document)

    def bold(text, size=12):
        run = document.add_paragraph().add_run(text)
        run.bold = True
        run.font.size = Pt(size)

    bold("ĐẶC TẢ YÊU CẦU: PHẦN MỀM QUẢN LÝ KHO", 16)
    document.add_paragraph("Khách hàng: Công ty Thực phẩm Sông Xanh")
    document.add_paragraph("Người viết: Ngô Thị Lan – Ngày: 08/01/2026")
    bold("1. Tổng quan")
    document.add_paragraph("Phần mềm quản lý kho giúp Công ty Thực phẩm Sông Xanh theo dõi hàng nhập, hàng xuất và tồn kho tại ba kho ở Long An, Bình Dương và Đồng Nai.")
    document.add_paragraph("Hiện tại việc ghi chép đang làm trên Excel nên số liệu thường lệch và khó tra cứu.")
    bold("2. Yêu cầu chi tiết")
    requirements = [
        ("FR01", "Nhập hàng", "Cao", ["Thủ kho tạo phiếu nhập và chọn nhà cung cấp.", "Thủ kho quét mã vạch từng thùng hàng.", "Hệ thống cập nhật tồn kho sau khi phiếu được duyệt."], "Phiếu nhập đã duyệt không được sửa."),
        ("FR02", "Xuất hàng", "Cao", ["Nhân viên bán hàng gửi yêu cầu xuất.", "Hệ thống gợi ý lô sắp hết hạn trước."], "Không cho xuất quá số lượng tồn."),
        ("FR03", "Kiểm kê", "Trung bình", ["Thủ kho mở đợt kiểm kê.", "Thủ kho nhập số đếm thực tế.", "Hệ thống lập biên bản chênh lệch.", "Kế toán xác nhận biên bản."], "Trong lúc kiểm kê, kho bị khóa nhập xuất."),
    ]
    for i, (code, name, priority, steps, rule) in enumerate(requirements, 1):
        bold(f"2.{i}. {name}")
        document.add_paragraph(f"Mã yêu cầu: {code}")
        document.add_paragraph(f"Độ ưu tiên: {priority}")
        document.add_paragraph("Các bước:")
        num_id = new_list(document)
        for step in steps:
            list_item(document, step, num_id)
        document.add_paragraph(f"Ràng buộc: {rule}")
    bold("3. Tiêu chí nghiệm thu")
    dashes = new_list(document, bullet=True)
    for text in ("Số liệu tồn kho khớp với kiểm đếm thực tế ở cả ba kho.", "Thủ kho lập xong một phiếu nhập trong 3 phút."):
        list_item(document, text, dashes)
    document.save(HERE / "srs-plain.docx")


if __name__ == "__main__":
    srs_use_case()
    srs_plain()

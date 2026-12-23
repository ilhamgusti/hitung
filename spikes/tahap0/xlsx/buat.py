"""buat.py <keluar.xlsx> [fitur yang dilewati ...]"""
import datetime, io, sys
from openpyxl import Workbook
from openpyxl.chart import BarChart, Reference
from openpyxl.comments import Comment
from openpyxl.drawing.image import Image
from openpyxl.formatting.rule import CellIsRule
from openpyxl.styles import Border, Font, PatternFill, Side
from openpyxl.workbook.defined_name import DefinedName
from openpyxl.worksheet.datavalidation import DataValidation
from openpyxl.worksheet.table import Table, TableStyleInfo
from PIL import Image as PImage

keluar, lewati = sys.argv[1], set(sys.argv[2:])
wb = Workbook()
d = wb.active
d.title = "Data"
r = wb.create_sheet("Ringkasan")

d.append(["Nama", "Jumlah", "Harga"])
for baris in (["Apel", 10, 1500], ["Jeruk", 20, 2500], ["Mangga", 30, 3500]):
    d.append(baris)
d["A2"] = 100
d["E1"] = True
d["E2"] = datetime.date(2026, 12, 23)
d["E3"] = "=B2*C2"
r["A1"] = "=SUM(Data!B2:B4)"
r["A2"] = "=TOTAL"

def fitur(nama):
    return nama not in lewati

wb.defined_names["TOTAL"] = DefinedName("TOTAL", attr_text="Data!$B$2:$B$2")
if fitur("tabel"):
    t = Table(displayName="Buah", ref="A1:C4")
    t.tableStyleInfo = TableStyleInfo(name="TableStyleMedium9", showRowStripes=True)
    d.add_table(t)
d["C2"].number_format = '"Rp"#,##0'
d["B2"].font = Font(bold=True)
d["B3"].fill = PatternFill("solid", start_color="FFFF00")
d["B4"].border = Border(top=Side(style="thin"))
d.column_dimensions["A"].width = 33
d.row_dimensions[2].height = 40
d.row_dimensions[8].hidden = True
if fitur("merge"):
    d["G1"] = "gabung"
    d.merge_cells("G1:H2")
d.freeze_panes = "B2"
if fitur("kondisional"):
    d.conditional_formatting.add("B2:B4", CellIsRule(operator="greaterThan", formula=["15"], fill=PatternFill("solid", bgColor="FF0000")))
if fitur("validasi"):
    v = DataValidation(type="list", formula1='"ya,tidak"')
    v.add("E5")
    d.add_data_validation(v)
if fitur("komentar"):
    d["C3"].comment = Comment("catatan", "uji")
if fitur("hyperlink"):
    r["A4"] = "situs"
    r["A4"].hyperlink = "https://example.com/"
if fitur("chart"):
    c = BarChart()
    c.add_data(Reference(d, min_col=2, min_row=1, max_row=4), titles_from_data=True)
    r.add_chart(c, "D2")
if fitur("gambar"):
    b = io.BytesIO()
    PImage.new("RGB", (16, 16), "red").save(b, "PNG")
    r.add_image(Image(b), "D20")
r.print_area = "A1:C10"
if fitur("proteksi"):
    r.protection.sheet = True
wb.save(keluar)

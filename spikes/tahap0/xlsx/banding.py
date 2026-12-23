"""banding.py <asli.xlsx> <hasil.xlsx> — tabel fitur dan daftar part ZIP yang berbeda"""
import sys, zipfile
from openpyxl import load_workbook

def isi(p):
    wb = load_workbook(p)
    d, r = wb["Data"], wb["Ringkasan"]
    aman = lambda f: _aman(f)
    return {
        "nilai": d["B3"].value,
        "teks": d["A3"].value,
        "boolean": d["E1"].value,
        "tanggal": str(d["E2"].value),
        "rumus": str(d["E3"].value).replace(" ", ""),
        "rumus antar-sheet": str(r["A1"].value).replace(" ", ""),
        "rumus lain": [f"{w.title}!{c.coordinate}{str(c.value).replace(' ', '')}" for w in wb for b in w for c in b
                       if c.data_type == "f" and (w.title, c.coordinate) not in (("Data", "E3"), ("Ringkasan", "A1"))],
        "named range": aman(lambda: wb.defined_names["TOTAL"].attr_text),
        "tabel": aman(lambda: d.tables["Buah"].ref),
        "format angka": d["C2"].number_format,
        "font tebal": bool(d["B2"].font.b),
        "warna isi": d["B3"].fill.start_color.rgb if d["B3"].fill.fill_type else None,
        "border": d["B4"].border.top.style if d["B4"].border and d["B4"].border.top else None,
        "lebar kolom": d.column_dimensions["A"].width if "A" in d.column_dimensions else None,
        "tinggi baris": d.row_dimensions[2].height,
        "baris tersembunyi": bool(d.row_dimensions[8].hidden),
        "sel merge": [str(m) for m in d.merged_cells.ranges],
        "freeze panes": d.freeze_panes,
        "format kondisional": len(d.conditional_formatting),
        "validasi data": len(d.data_validations.dataValidation),
        "komentar": d["C3"].comment.text if d["C3"].comment else None,
        "hyperlink": r["A4"].hyperlink.target if r["A4"].hyperlink else None,
        "chart": len(r._charts),
        "gambar": len(r._images),
        "area cetak": str(r.print_area) or None,
        "proteksi sheet": bool(r.protection.sheet),
    }

def _aman(f):
    try:
        return f()
    except KeyError:
        return None

KOSONG = (None, False, 0, [], "", "None", "General")
a, b = isi(sys.argv[1]), isi(sys.argv[2])
print("| Fitur | Asli | Hasil | Status |\n|---|---|---|---|")
for k in a:
    s = "utuh" if a[k] == b[k] else "hilang" if b[k] in KOSONG else "berubah"
    print(f"| {k} | {a[k]} | {b[k]} | {s} |")
za, zb = zipfile.ZipFile(sys.argv[1]), zipfile.ZipFile(sys.argv[2])
na, nb = set(za.namelist()), set(zb.namelist())
print("\nPart hilang:", sorted(na - nb) or "-")
print("Part baru:", sorted(nb - na) or "-")
print("Part berbeda:", sorted(n for n in na & nb if za.read(n) != zb.read(n)) or "-")

use formualizer_common::{LiteralValue as V, RangeAddress};
use formualizer_workbook::{Workbook, traits::NamedRangeScope};
use tahap0::undo::*;
use tahap0::*;

const G: &str = "Data Gaji";
const R: &str = "Ringkas";

fn k(sheet: &str, r: u32, c: u32) -> Key {
    (sheet.to_string(), r, c)
}

fn buku() -> Workbook {
    let mut wb = new_book();
    wb.add_sheet(G).unwrap();
    wb.add_sheet(R).unwrap();
    for r in 1..=6 {
        wb.set_value(G, r, 1, V::Number(r as f64 * 10.0)).unwrap();
        wb.set_formula(G, r, 2, &format!("=A{r}*2")).unwrap();
    }
    let a6 = RangeAddress::new(G, 6, 1, 6, 1).unwrap();
    wb.define_named_range("TOTAL_GAJI", &a6, NamedRangeScope::Workbook).unwrap();
    wb.set_formula(R, 1, 1, "='Data Gaji'!A3*2").unwrap();
    wb.set_formula(R, 2, 1, "=SUM('Data Gaji'!A2:A5)").unwrap();
    wb.set_formula(R, 3, 1, "=TOTAL_GAJI").unwrap();
    wb.set_formula(R, 1, 3, "=SEQUENCE(3)").unwrap();
    wb.evaluate_all().unwrap();
    let v = values(&wb);
    assert_eq!((&*v[&k(R, 1, 1)], &*v[&k(R, 2, 1)], &*v[&k(R, 3, 1)]), ("60", "140", "60"));
    wb
}

fn sama_dengan_dari_nol(wb: &Workbook, saat: &str) {
    assert_eq!(values(wb), values(&rebuild(&capture(wb)).unwrap()), "{saat}");
}

fn mundur(wb: &mut Workbook, mut langkah: Vec<UndoStep>, awal: &Snapshot, nilai_awal: &Nilai) {
    while let Some(l) = langkah.pop() {
        undo(wb, l).unwrap();
    }
    assert_eq!(&capture(wb), awal, "isi setelah undo");
    assert_eq!(&values(wb), nilai_awal, "nilai setelah undo");
    // sel sumber yang diubah setelah undo tetap sampai ke pembacanya (#303)
    for r in 1..=6 {
        wb.set_value(G, r, 1, V::Number(1000.0 + r as f64)).unwrap();
        wb.evaluate_all().unwrap();
        sama_dengan_dari_nol(wb, "edit setelah undo");
    }
}

fn uji(edits: Vec<Edit>, periksa: impl Fn(&Workbook)) {
    let mut wb = buku();
    let (awal, nilai_awal) = (capture(&wb), values(&wb));
    let mut langkah = vec![];
    for e in edits {
        let nama = format!("{e:?}");
        langkah.push(apply(&mut wb, e).unwrap());
        sama_dengan_dari_nol(&wb, &nama);
    }
    periksa(&wb);
    mundur(&mut wb, langkah, &awal, &nilai_awal);
}

fn rumus(wb: &Workbook, sheet: &str, r: u32, c: u32) -> String {
    match &capture(wb).cells[&k(sheet, r, c)] {
        Cell::Formula(f) => f.clone(),
        x => panic!("bukan rumus: {x:?}"),
    }
}

#[test]
fn sisip_baris_menggeser_rujukan() {
    uji(vec![Edit::InsertRows { sheet: G.into(), before: 1, count: 2 }], |wb| {
        assert_eq!(values(wb)[&k(R, 1, 1)], "60");
        assert!(rumus(wb, R, 1, 1).contains("A5"));
    });
}

#[test]
fn hapus_baris_yang_dirujuk() {
    uji(vec![Edit::DeleteRows { sheet: G.into(), start: 3, count: 1 }], |wb| {
        assert!(rumus(wb, R, 1, 1).contains("#REF!"), "{}", rumus(wb, R, 1, 1));
        assert_eq!(values(wb)[&k(R, 2, 1)], "110");
    });
}

#[test]
fn hapus_ujung_range() {
    uji(vec![Edit::DeleteRows { sheet: G.into(), start: 5, count: 2 }], |wb| {
        assert_eq!(values(wb)[&k(R, 2, 1)], "90");
        assert_eq!(values(wb)[&k(R, 3, 1)], "#ERROR");
    });
}

#[test]
fn kolom_sisip_dan_hapus() {
    uji(
        vec![
            Edit::InsertCols { sheet: G.into(), before: 1, count: 1 },
            Edit::DeleteCols { sheet: G.into(), start: 2, count: 1 },
        ],
        |_| {},
    );
}

#[test]
fn spill_tetap_hidup() {
    let mut wb = buku();
    let (awal, nilai_awal) = (capture(&wb), values(&wb));
    let l = apply(&mut wb, Edit::InsertRows { sheet: R.into(), before: 2, count: 1 }).unwrap();
    sama_dengan_dari_nol(&wb, "sisip di tengah spill");
    undo(&mut wb, l).unwrap();
    assert_eq!(values(&wb)[&k(R, 3, 3)], "3");
    assert!(!capture(&wb).cells.contains_key(&k(R, 3, 3)));
    mundur(&mut wb, vec![], &awal, &nilai_awal);
}

#[test]
fn rumus_di_sel_baru_ter_undo() {
    let mut wb = buku();
    let (awal, nilai_awal) = (capture(&wb), values(&wb));
    let l = apply(&mut wb, Edit::SetFormula { key: k(G, 1, 4), formula: "=A1+A2".into() }).unwrap();
    assert_eq!(values(&wb)[&k(G, 1, 4)], "30");
    undo(&mut wb, l).unwrap();
    assert!(!capture(&wb).cells.contains_key(&k(G, 1, 4)));
    mundur(&mut wb, vec![], &awal, &nilai_awal);
}

fn hapus_kolom_rumus_lalu_sisip() -> Workbook {
    let mut wb = new_book();
    wb.add_sheet("S").unwrap();
    wb.set_value("S", 2, 1, V::Number(20.0)).unwrap();
    wb.set_formula("S", 2, 2, "=A2*2").unwrap();
    wb.evaluate_all().unwrap();
    wb.engine_mut().insert_columns("S", 2, 1).unwrap();
    wb.engine_mut().delete_columns("S", 2, 2).unwrap();
    wb.engine_mut().insert_columns("S", 3, 1).unwrap();
    wb
}

#[test]
#[ignore = "temuan: rumus baru tetap kosong setelah kolom rumus dihapus"]
fn rumus_setelah_hapus_kolom_mesin_langsung() {
    let mut wb = hapus_kolom_rumus_lalu_sisip();
    wb.set_formula("S", 2, 4, "=A2+1").unwrap();
    wb.evaluate_all().unwrap();
    assert_eq!(values(&wb).get(&k("S", 2, 4)).map(String::as_str), Some("21"));
}

#[test]
fn rumus_setelah_hapus_kolom_lewat_apply() {
    let mut wb = hapus_kolom_rumus_lalu_sisip();
    apply(&mut wb, Edit::SetFormula { key: k("S", 2, 4), formula: "=A2+1".into() }).unwrap();
    assert_eq!(values(&wb).get(&k("S", 2, 4)).map(String::as_str), Some("21"));
}

struct Lcg(u64);
impl Lcg {
    fn antara(&mut self, a: u32, b: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        a + ((self.0 >> 33) as u32) % (b - a + 1)
    }
}

fn edit_acak(g: &mut Lcg) -> Edit {
    let sheet = if g.antara(0, 2) == 0 { R } else { G }.to_string();
    let (r, c, count) = (g.antara(1, 8), g.antara(1, 4), g.antara(1, 2));
    match g.antara(0, 5) {
        0 => Edit::InsertRows { sheet, before: r, count },
        1 => Edit::DeleteRows { sheet, start: r, count },
        2 => Edit::InsertCols { sheet, before: c, count },
        3 => Edit::DeleteCols { sheet, start: c, count },
        4 => Edit::SetValue { key: (sheet, r, c), value: V::Number(g.antara(1, 99) as f64) },
        _ => Edit::SetFormula { key: (sheet, r, g.antara(3, 4)), formula: format!("=A{r}+1") },
    }
}

#[test]
fn acak_200_kali() {
    // SEED_AWAL dan SEED_AKHIR memperluas pencarian tanpa mengubah tes bawaan
    let batas = |n: &str, d: u64| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (dari, sampai) = (batas("SEED_AWAL", 1), batas("SEED_AKHIR", 200));
    let mut gagal = vec![];
    for seed in dari..=sampai {
        let mut g = Lcg(seed);
        let edits: Vec<Edit> = (0..8).map(|_| edit_acak(&mut g)).collect();
        let cetak = format!("{edits:?}");
        let hasil = std::panic::catch_unwind(|| uji(edits, |_| {}));
        if let Err(e) = hasil {
            let pesan = e.downcast_ref::<String>().cloned().unwrap_or_default();
            gagal.push(seed);
            if gagal.len() <= 3 {
                println!("SEED {seed}: {cetak}\n{}\n", pesan.chars().take(600).collect::<String>());
            }
        }
    }
    assert!(gagal.is_empty(), "{} dari {} gagal: {gagal:?}", gagal.len(), sampai - dari + 1);
}

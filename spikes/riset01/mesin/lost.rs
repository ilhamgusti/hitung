// Probe: rumus berubah menjadi nilai setelah operasi struktural. Varian cara menulis.
use formualizer_common::LiteralValue as V;
use formualizer_workbook::{Workbook, WorkbookConfig, traits::CellData};
use std::collections::BTreeMap;

fn wbk(eph: bool) -> Workbook { let mut w = Workbook::new_with_config(if eph { WorkbookConfig::ephemeral() } else { WorkbookConfig::interactive() }); w.add_sheet("S").unwrap(); w }
fn write(w: &mut Workbook, r: u32, c: u32, f: &str, how: u8) {
    match how {
        0 => w.set_formula("S", r, c, f).unwrap(),
        1 => { w.set_value("S", r, c, V::Empty).unwrap(); w.set_formula("S", r, c, f).unwrap() }
        2 => w.set_formulas("S", r, c, &[vec![f.to_string()]]).unwrap(),
        3 => w.write_range("S", (r, c), BTreeMap::from([((r, c), CellData { value: None, formula: Some(f.into()), style: None })])).unwrap(),
        4 => w.write_range("S", (r, c), BTreeMap::from([((r, c), CellData { value: Some(V::Empty), formula: Some(f.into()), style: None })])).unwrap(),
        5 => { w.engine_mut().bulk_set_formulas("S", [(r, c, formualizer_parse::parser::parse(f).unwrap())]).unwrap(); }
        6 => { w.engine_mut().set_cell_formula("S", r, c, formualizer_parse::parser::parse(f).unwrap()).unwrap(); }
        7 => { w.prepare_graph_all().unwrap(); w.set_formulas("S", r, c, &[vec![f.to_string()]]).unwrap(); w.prepare_graph_all().unwrap() }
        8 => { w.set_values("S", r, c, &[vec![V::Empty]]).unwrap(); w.set_formulas("S", r, c, &[vec![f.to_string()]]).unwrap(); w.prepare_graph_all().unwrap() }
        9 => { w.set_formula("S", r, c, "=0").unwrap(); w.prepare_graph_all().unwrap(); w.set_formula("S", r, c, f).unwrap() }
        _ => w.action("x", |t| t.set_formula("S", r, c, f)).unwrap(),
    }
}
const HOW: [&str; 11] = ["set_formula", "kosongkan+set_formula", "set_formulas", "write_range formula", "write_range Empty+formula", "engine.bulk_set_formulas", "engine.set_cell_formula", "set_formulas+prepare", "set_values Empty+set_formulas+prepare", "=0 lalu set_formula", "action"];

#[test]
fn tahap0_kosong() {
    for eph in [false, true] { for how in 0..11u8 {
        let mut w = wbk(eph);
        w.set_value("S", 2, 1, V::Number(20.0)).unwrap(); w.set_formula("S", 2, 2, "=A2*2").unwrap(); w.evaluate_all().unwrap();
        let e = w.engine_mut(); e.insert_columns("S", 2, 1).unwrap(); e.delete_columns("S", 2, 2).unwrap(); e.insert_columns("S", 3, 1).unwrap();
        write(&mut w, 2, 4, "=A2+1", how); w.evaluate_all().unwrap();
        println!("eph={eph} {:40} nilai {:?} rumus {:?}", HOW[how as usize], w.get_value("S", 2, 4), w.get_formula("S", 2, 4));
    } }
}
#[test]
fn hilang() {
    for eph in [false, true] { for eval in [true, false] { for how in 0..11u8 {
        let mut w = wbk(eph);
        for r in 1..=6 { w.set_value("S", r, 1, V::Number(r as f64)).unwrap(); w.set_formula("S", r, 2, &format!("=A{r}*2")).unwrap(); }
        w.evaluate_all().unwrap();
        let mut bad = vec![];
        for i in 0..4 {
            w.engine_mut().delete_rows("S", 3, 2).unwrap(); if eval { w.evaluate_all().unwrap(); }
            for r in 1..=4 { if w.get_formula("S", r, 2).is_none() { bad.push(format!("putaran {i} hapus B{r}={:?}", w.get_value("S", r, 2))) } }
            w.engine_mut().insert_rows("S", 3, 2).unwrap();
            for r in 3..=4 { w.set_value("S", r, 1, V::Number(r as f64)).unwrap(); write(&mut w, r, 2, &format!("=A{r}*2"), how); }
            w.evaluate_all().unwrap();
            for r in 1..=6 { if w.get_formula("S", r, 2).is_none() || w.get_value("S", r, 2) != Some(V::Number(r as f64 * 2.0)) { bad.push(format!("putaran {i} undo B{r}={:?} {:?}", w.get_value("S", r, 2), w.get_formula("S", r, 2))) } }
        }
        println!("eph={eph} eval={eval} {:40} {}", HOW[how as usize], if bad.is_empty() { "ok".into() } else { format!("{} rusak: {}", bad.len(), bad[0]) });
    } } }
}
fn clear_band(w: &mut Workbook, rows: bool, a: u32, n: u32) {
    let (mr, mc) = w.sheet_dimensions("S").unwrap();
    for r in 1..=mr { for c in 1..=mc { let x = if rows { r } else { c }; if x >= a && x < a + n && w.get_formula("S", r, c).is_some() { w.set_value("S", r, c, V::Empty).unwrap() } } }
}
#[test]
fn minimal() {
    for clear in [false, true] {
        let mut w = wbk(false);
        for r in 1..=3 { w.set_value("S", r, 1, V::Number(r as f64)).unwrap(); }
        w.set_formula("S", 3, 2, "=A3*2").unwrap(); w.evaluate_all().unwrap(); // B3 ditulis dulu
        w.set_formula("S", 2, 2, "=A2*2").unwrap(); w.evaluate_all().unwrap(); // B2 belakangan
        if clear { clear_band(&mut w, true, 2, 1) }
        w.engine_mut().delete_rows("S", 2, 1).unwrap(); w.evaluate_all().unwrap();
        println!("min clear={clear} setelah hapus baris 2: B2 {:?} {:?}", w.get_formula("S", 2, 2), w.get_value("S", 2, 2));
        w.engine_mut().insert_rows("S", 2, 1).unwrap(); w.evaluate_all().unwrap();
        println!("min clear={clear} setelah sisip baris 2: B3 {:?} {:?}", w.get_formula("S", 3, 2), w.get_value("S", 3, 2));
        w.set_value("S", 3, 1, V::Number(100.0)).unwrap(); w.evaluate_all().unwrap();
        println!("min clear={clear} A3=100: B3 {:?} {:?}", w.get_formula("S", 3, 2), w.get_value("S", 3, 2));
    }
    // jalan keluar tahap 0 tanpa mengosongkan sel tujuan, tapi band dikosongkan sebelum dihapus
    let mut w = wbk(false);
    w.set_value("S", 2, 1, V::Number(20.0)).unwrap(); w.set_formula("S", 2, 2, "=A2*2").unwrap(); w.evaluate_all().unwrap();
    w.engine_mut().insert_columns("S", 2, 1).unwrap(); clear_band(&mut w, false, 2, 2); w.engine_mut().delete_columns("S", 2, 2).unwrap(); w.engine_mut().insert_columns("S", 3, 1).unwrap();
    w.set_formula("S", 2, 4, "=A2+1").unwrap(); w.evaluate_all().unwrap();
    println!("min tahap0 dgn band dikosongkan: {:?}", w.get_value("S", 2, 4));
}

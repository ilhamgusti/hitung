// Probes: failure behaviour, tables, sheets, names, spill, laziness, copy/move.
use formualizer_common::{CellAddress, LiteralValue as V, RangeAddress};
use formualizer_eval::engine::{ChangeLog, named_range::{NameScope, NamedDefinition}, row_visibility::RowVisibilitySource};
use formualizer_workbook::{Workbook, traits::NamedRangeScope};
use probe_engine::*;

fn n(x: f64) -> V { V::Number(x) }
fn bk() -> Workbook { let mut wb = new_book(); wb.add_sheet("S").unwrap(); wb.add_sheet("T").unwrap(); wb }
fn show(wb: &Workbook, t: &str) {
    println!("-- {t}: sheets={:?}", wb.sheet_names());
    for ((s, r, c), x) in capture(wb).cells { println!("   {s}!R{r}C{c} {x:?} => {:?}", wb.get_value(&s, r, c)); }
}

#[test]
fn table_and_structure() {
    let mut wb = bk();
    for (i, h) in ["Nama", "Gaji"].iter().enumerate() { wb.set_value("S", 3, i as u32 + 1, V::Text(h.to_string())).unwrap(); }
    for r in 4..=6 { wb.set_value("S", r, 1, V::Text(format!("n{r}"))).unwrap(); wb.set_value("S", r, 2, n(r as f64)).unwrap(); }
    wb.define_table("Tab", "S", (3, 1, 6, 2), vec!["Nama".into(), "Gaji".into()], true, false).unwrap();
    wb.set_formula("T", 1, 1, "=SUM(Tab[Gaji])").unwrap();
    wb.evaluate_all().unwrap();
    println!("sum before {:?}", wb.get_value("T", 1, 1));
    wb.engine_mut().insert_rows("S", 1, 2).unwrap();
    wb.evaluate_all().unwrap();
    println!("after insert 2 rows above: {:?} sum {:?} f {:?}", wb.table_metadata("Tab"), wb.get_value("T", 1, 1), wb.get_formula("T", 1, 1));
    wb.engine_mut().delete_rows("S", 1, 2).unwrap();
    wb.engine_mut().insert_rows("S", 5, 1).unwrap();
    wb.set_value("S", 5, 2, n(100.0)).unwrap();
    wb.evaluate_all().unwrap();
    println!("after insert inside table: {:?} sum {:?}", wb.table_metadata("Tab").map(|t| (t.start_row, t.end_row)), wb.get_value("T", 1, 1));
    println!("redefine {:?}", wb.define_table("Tab", "S", (3, 1, 7, 2), vec!["Nama".into(), "Gaji".into()], true, false).err());
    println!("resize {:?}", wb.resize_table("Tab", 7).map(|t| t.end_row));
    println!("delete sheet with table {:?}", wb.delete_sheet("S").err());
    println!("tables after sheet delete {:?}", wb.tables().iter().map(|t| (t.name.clone(), t.sheet.clone())).collect::<Vec<_>>());
    wb.evaluate_all().unwrap();
    show(&wb, "after delete");
}

#[test]
fn sheet_delete_readd_rename() {
    let mut wb = bk();
    wb.add_sheet("U").unwrap();
    for r in 1..=3 { wb.set_value("S", r, 1, n(r as f64)).unwrap(); }
    wb.define_named_range("NM", &RangeAddress::new("S", 1, 1, 3, 1).unwrap(), NamedRangeScope::Workbook).unwrap();
    wb.set_formula("T", 1, 1, "=S!A1*2").unwrap();
    wb.set_formula("T", 2, 1, "=SUM(S!A1:A3)").unwrap();
    wb.set_formula("T", 3, 1, "=SUM(NM)").unwrap();
    wb.set_formula("T", 4, 1, "=s!A1+U!A1").unwrap();
    wb.evaluate_all().unwrap();
    show(&wb, "awal");
    println!("rename unknown {:?} delete unknown {:?} rename dup {:?} rename bad {:?}", wb.rename_sheet("X", "Y").err(), wb.delete_sheet("X").err(), wb.rename_sheet("S", "T").err().map(|e| e.to_string()), wb.rename_sheet("S", "a/b:c").err());
    println!("names {:?}", wb.sheet_names());
    let _ = wb.rename_sheet("a/b:c", "S");
    wb.rename_sheet("S", "Data Baru").unwrap(); wb.evaluate_all().unwrap(); show(&wb, "rename");
    wb.rename_sheet("Data Baru", "S").unwrap(); wb.evaluate_all().unwrap(); show(&wb, "rename balik");
    wb.delete_sheet("S").unwrap(); wb.evaluate_all().unwrap(); show(&wb, "hapus S");
    println!("nama: {:?}", wb.engine().named_ranges_snapshot());
    wb.add_sheet("S").unwrap();
    for r in 1..=3 { wb.set_value("S", r, 1, n(r as f64)).unwrap(); }
    wb.update_named_range("NM", &RangeAddress::new("S", 1, 1, 3, 1).unwrap(), NamedRangeScope::Workbook).unwrap();
    wb.evaluate_all().unwrap(); show(&wb, "tambah lagi S");
    // urutan sheet
    let st = wb.engine_mut().sheet_store_mut();
    let i = st.sheets.iter().position(|s| &*s.name == "S").unwrap();
    let s = st.sheets.remove(i); st.sheets.insert(1, s);
    wb.set_value("S", 1, 1, n(50.0)).unwrap();
    wb.evaluate_all().unwrap(); show(&wb, "urutan dikembalikan + S!A1=50");
    println!("dup {:?}", wb.duplicate_sheet("T", "T2").err()); wb.evaluate_all().unwrap(); show(&wb, "dup T");
    for s in ["S", "U", "T2", "Sheet1", "T"] { println!("hapus {s}: {:?}", wb.delete_sheet(s).err().map(|e| e.to_string())); }
    println!("tersisa {:?}", wb.sheet_names());
}

#[test]
fn failures() {
    let mut wb = bk();
    wb.set_value("S", 1, 1, n(1.0)).unwrap();
    println!("set_value row0 {:?}", wb.set_value("S", 0, 1, n(1.0)).err().map(|e| e.to_string()));
    println!("set_value row too big {:?}", wb.set_value("S", 1048577, 1, n(1.0)).err().map(|e| e.to_string()));
    println!("set_value unknown sheet {:?} sheets {:?}", wb.set_value("Baru", 1, 1, n(1.0)).err(), wb.sheet_names());
    wb.set_formula("S", 1, 2, "=A1").unwrap();
    println!("parse err on existing cell {:?} -> {:?}", wb.set_formula("S", 1, 1, "=SUM(").err().map(|e| e.to_string()), wb.get_value("S", 1, 1));
    println!("parse err on new cell {:?}", wb.set_formula("S", 5, 5, "=SUM(").err().map(|e| e.to_string()));
    println!("eval after {:?}; E5 {:?} f {:?}", wb.evaluate_all().map(drop), wb.get_value("S", 5, 5), wb.get_formula("S", 5, 5));
    println!("insert_rows before=0 {:?}", wb.engine_mut().insert_rows("S", 0, 1).map(drop));
    println!("insert unknown sheet {:?} sheets {:?}", wb.engine_mut().insert_rows("Nope", 1, 1).map(drop).map_err(|e| e.to_string()), wb.sheet_names());
    wb.set_value("S", 1048576, 1, n(9.0)).unwrap();
    println!("insert overflow {:?}", wb.engine_mut().insert_rows("S", 1, 1).map(drop).map_err(|e| e.to_string()));
    println!("delete beyond {:?}", wb.engine_mut().delete_rows("S", 1048570, 100).map(drop).map_err(|e| e.to_string()));
    let h = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| wb.engine_mut().delete_rows("S", 5, u32::MAX).map(drop).map_err(|e| e.to_string())));
    println!("delete u32::MAX {:?} poisoned {}", h.map_err(|_| "PANIC"), wb.is_poisoned());
    println!("name bad {:?}", wb.define_named_range("A1", &RangeAddress::new("S", 1, 1, 1, 1).unwrap(), NamedRangeScope::Workbook).err().map(|e| e.to_string()));
    println!("circular {:?}", { wb.set_formula("T", 1, 1, "=B1").unwrap(); wb.set_formula("T", 1, 2, "=A1").unwrap(); wb.evaluate_all().map(|r| r.cycle_errors) });
    println!("T!A1 {:?} poisoned {}", wb.get_value("T", 1, 1), wb.is_poisoned());
}

#[test]
fn lazy_and_spill() {
    let mut wb = bk();
    wb.set_value("S", 1, 1, n(3.0)).unwrap();
    wb.set_formula("S", 1, 2, "=A1*2").unwrap();
    wb.set_formula("S", 1, 3, "=SEQUENCE(A1)").unwrap();
    let st = |wb: &Workbook, r, c| { let x = wb.engine().inspect_cell_result(&CellAddress::new("S", r, c).unwrap()).unwrap(); format!("{:?} {:?} {:?} f={}", x.value, x.staleness, x.spill, x.has_formula) };
    println!("before eval get B1 {:?}; {}", wb.get_value("S", 1, 2), st(&wb, 1, 2));
    println!("evaluate_cell(C3) proyeksi tanpa evaluasi jangkar: {:?}", wb.evaluate_cell("S", 3, 3));
    println!("evaluate_cell(B1) {:?}", wb.evaluate_cell("S", 1, 2));
    println!("C1 {} | C3 {}", st(&wb, 1, 3), st(&wb, 3, 3));
    wb.set_value("S", 1, 1, n(5.0)).unwrap();
    println!("stale B1 {:?}; {}", wb.get_value("S", 1, 2), st(&wb, 1, 2));
    println!("evaluate_cell(C5) {:?} C5 {} C1 {}", wb.evaluate_cell("S", 5, 3), st(&wb, 5, 3), st(&wb, 1, 3));
    println!("replace value w/ formula then read: {:?}", { wb.set_formula("S", 1, 1, "=7").unwrap(); wb.get_value("S", 1, 1) });
    println!("evaluate_cells batch {:?}", wb.evaluate_cells(&[("S", 1, 1), ("S", 1, 2), ("S", 7, 3), ("S", 9, 9)]));
    // blokir
    wb.set_value("S", 3, 3, n(99.0)).unwrap(); wb.evaluate_all().unwrap();
    println!("blokir C1 {} | C2 {} | C3 {}", st(&wb, 1, 3), st(&wb, 2, 3), st(&wb, 3, 3));
    wb.set_value("S", 3, 3, V::Empty).unwrap(); wb.evaluate_all().unwrap();
    println!("lepas C1 {} | C3 {}", st(&wb, 1, 3), st(&wb, 3, 3));
    wb.set_formula("S", 1, 6, "=RAND()").unwrap(); let a = wb.evaluate_cell("S", 1, 6).unwrap(); let b = wb.evaluate_cell("S", 1, 6).unwrap(); println!("RAND beda tiap baca: {}", a != b);
}

#[test]
fn copy_move_hidden_names() {
    let mut wb = bk();
    wb.set_value("S", 1, 1, n(3.0)).unwrap(); wb.set_formula("S", 1, 2, "=A1*2").unwrap(); wb.evaluate_all().unwrap();
    let id = wb.engine().sheet_id("S").unwrap();
    let mut log = ChangeLog::new();
    let r = wb.engine_mut().edit_with_logger(&mut log, |ed| ed.copy_range(id, 0, 0, 0, 1, id, 4, 0)).unwrap();
    println!("copy {:?}", r.map(|s| s.cells_affected)); wb.evaluate_all().unwrap(); show(&wb, "copy A1:B1 ke A5");
    let r = wb.engine_mut().edit_with_logger(&mut log, |ed| ed.move_range(id, 0, 0, 0, 1, id, 8, 0)).unwrap();
    println!("move {:?}", r.map(|s| s.cells_affected)); wb.evaluate_all().unwrap(); show(&wb, "move A1:B1 ke A9");
    let mut wb = bk();
    wb.set_rows_hidden("S", 2, 4, true).unwrap();
    wb.engine_mut().insert_rows("S", 3, 1).unwrap();
    println!("hidden after insert@3 {:?}", wb.engine().hidden_rows("S", Some(RowVisibilitySource::Manual)));
    wb.engine_mut().delete_rows("S", 2, 2).unwrap();
    println!("hidden after delete 2,2 {:?}", wb.engine().hidden_rows("S", None));
    // nama rumus
    let ast = formualizer_parse::parser::parse("=S!$A$3*2").unwrap();
    println!("define formula name {:?}", wb.engine_mut().define_name("NF", NamedDefinition::Formula { ast, dependencies: vec![], range_deps: vec![] }, NameScope::Workbook));
    wb.set_value("S", 3, 1, n(21.0)).unwrap(); wb.set_formula("T", 1, 1, "=NF").unwrap(); wb.evaluate_all().unwrap();
    println!("NF {:?}", wb.get_value("T", 1, 1));
    let d = |wb: &Workbook| match &wb.engine().named_ranges_snapshot()[0].definition { NamedDefinition::Formula { ast, .. } => formualizer_parse::canonical_formula(ast), x => format!("{x:?}") };
    wb.engine_mut().insert_rows("S", 1, 1).unwrap(); wb.evaluate_all().unwrap(); println!("NF insert {} {:?}", d(&wb), wb.get_value("T", 1, 1));
    wb.rename_sheet("S", "Q").unwrap(); wb.evaluate_all().unwrap(); println!("NF rename {} {:?}", d(&wb), wb.get_value("T", 1, 1));
    wb.set_value("Q", 4, 1, n(5.0)).unwrap(); wb.evaluate_all().unwrap(); println!("NF rename+edit {} {:?}", d(&wb), wb.get_value("T", 1, 1));
    wb.rename_sheet("Q", "S").unwrap(); wb.evaluate_all().unwrap(); println!("NF rename balik {:?}", wb.get_value("T", 1, 1));
    wb.engine_mut().delete_rows("S", 4, 1).unwrap(); wb.evaluate_all().unwrap(); println!("NF delete {} {:?}", d(&wb), wb.get_value("T", 1, 1));
    wb.delete_sheet("S").unwrap(); wb.evaluate_all().unwrap(); println!("NF hapus sheet {} {:?}", d(&wb), wb.get_value("T", 1, 1));
}

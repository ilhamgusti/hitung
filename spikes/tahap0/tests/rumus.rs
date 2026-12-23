use std::sync::Arc;

use formualizer_common::LiteralValue as V;
use formualizer_eval::engine::named_range::{NameScope, NamedDefinition};
use formualizer_workbook::{
    CustomFnOptions, LoadStrategy, NativeXlsxAdapter, SpreadsheetReader, Workbook, WorkbookConfig,
};
use tahap0::*;

const LAMBDA: &str = "=LAMBDA(harga,persen,harga*(1-persen))";

fn sel(wb: &Workbook, r: u32, c: u32) -> Option<String> {
    values(wb).get(&("S".to_string(), r, c)).cloned()
}

fn kolom_d(wb: &Workbook, n: u32) -> Vec<String> {
    (1..=n).map(|r| sel(wb, r, 4).unwrap_or_default()).collect()
}

fn buku_af(rumus: &str) -> Workbook {
    let mut wb = new_book();
    wb.add_sheet("S").unwrap();
    let opsi = CustomFnOptions { min_args: 1, max_args: Some(1), ..Default::default() };
    wb.register_custom_function("ARRAYFORMULA", opsi, Arc::new(|a: &[V]| Ok(a[0].clone()))).unwrap();
    for r in 1..=3 {
        wb.set_value("S", r, 1, V::Number(r as f64)).unwrap();
        wb.set_value("S", r, 2, V::Number(r as f64 * 10.0)).unwrap();
    }
    wb.set_formula("S", 1, 4, rumus).unwrap();
    wb.evaluate_all().unwrap();
    wb
}

#[test]
fn af_if() {
    let wb = buku_af(r#"=ARRAYFORMULA(IF(A1:A3>1,"ya","tidak"))"#);
    assert_eq!(kolom_d(&wb, 3), ["tidak", "ya", "ya"]);
}

#[test]
fn af_kali() {
    assert_eq!(kolom_d(&buku_af("=ARRAYFORMULA(A1:A3*B1:B3)"), 3), ["10", "40", "90"]);
}

#[test]
fn af_sum() {
    assert_eq!(kolom_d(&buku_af("=SUM(ARRAYFORMULA(A1:A3*B1:B3))"), 2), ["140", ""]);
}

#[test]
fn af_kosong() {
    let wb = buku_af(r#"=ARRAYFORMULA(IF(A1:A4="","kosong",A1:A4*2))"#);
    assert_eq!(kolom_d(&wb, 4), ["2", "4", "6", "kosong"]);
}

#[test]
fn af_dihitung_ulang() {
    let mut wb = buku_af("=ARRAYFORMULA(A1:A3*B1:B3)");
    wb.set_value("S", 2, 1, V::Number(5.0)).unwrap();
    wb.evaluate_all().unwrap();
    assert_eq!(kolom_d(&wb, 3), ["10", "100", "90"]);
}

#[test]
fn tanpa_pembungkus() {
    assert_eq!(kolom_d(&buku_af(r#"=IF(A1:A3>1,"ya","tidak")"#), 3), ["tidak", "ya", "ya"]);
}

fn nama_diskon(wb: &mut Workbook) {
    let ast = formualizer_parse::parser::parse(LAMBDA).unwrap();
    let def = NamedDefinition::Formula { ast, dependencies: vec![], range_deps: vec![] };
    wb.engine_mut().define_name("DISKON", def, NameScope::Workbook).unwrap();
}

fn buku_lambda(rumus: &str, nama_dulu: bool) -> Workbook {
    let mut wb = new_book();
    wb.add_sheet("S").unwrap();
    wb.set_value("S", 1, 1, V::Number(100.0)).unwrap();
    if nama_dulu {
        nama_diskon(&mut wb);
    }
    wb.set_formula("S", 1, 2, rumus).unwrap();
    wb.evaluate_all().unwrap();
    wb
}

#[test]
#[ignore = "temuan: define_name menolak LAMBDA, Undefined name: harga"]
fn lambda_bernama() {
    assert_eq!(sel(&buku_lambda("=DISKON(A1,10%)", true), 1, 2).as_deref(), Some("90"));
}

#[test]
#[ignore = "temuan: define_name menolak LAMBDA, Undefined name: harga"]
fn lambda_bernama_dihitung_ulang() {
    let mut wb = buku_lambda("=DISKON(A1,10%)", true);
    wb.set_value("S", 1, 1, V::Number(200.0)).unwrap();
    wb.evaluate_all().unwrap();
    assert_eq!(sel(&wb, 1, 2).as_deref(), Some("180"));
}

#[test]
#[ignore = "temuan: define_name menolak LAMBDA, Undefined name: harga"]
fn lambda_bernama_didefinisikan_belakangan() {
    let mut wb = buku_lambda("=DISKON(A1,10%)", false);
    nama_diskon(&mut wb);
    wb.evaluate_all().unwrap();
    assert_eq!(sel(&wb, 1, 2).as_deref(), Some("90"));
}

#[test]
fn lambda_disisipkan() {
    let f = format!("{LAMBDA}(A1,10%)");
    assert_eq!(sel(&buku_lambda(&f, false), 1, 2).as_deref(), Some("90"));
}

#[test]
#[ignore = "temuan: define_name menolak LAMBDA, Undefined name: harga"]
fn lambda_bernama_lewat_xlsx() {
    let bytes = buku_lambda("=DISKON(A1,10%)", true).to_xlsx_bytes().unwrap();
    let adapter = NativeXlsxAdapter::open_bytes(bytes).unwrap();
    let mut wb = Workbook::from_reader(adapter, LoadStrategy::EagerAll, WorkbookConfig::interactive()).unwrap();
    wb.evaluate_all().unwrap();
    assert_eq!(sel(&wb, 1, 2).as_deref(), Some("90"));
}

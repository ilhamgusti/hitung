use formualizer_common::LiteralValue as V;
use formualizer_eval::engine::named_range::{NameScope, NamedDefinition};
use formualizer_workbook::{CustomFnOptions, Workbook, WorkbookConfig};
use std::sync::Arc;

fn buku() -> Workbook {
    let mut wb = Workbook::new_with_config(WorkbookConfig::interactive());
    wb.add_sheet("S").unwrap();
    wb.set_value("S", 1, 1, V::Number(100.0)).unwrap();
    wb
}
fn def(wb: &mut Workbook, n: &str, f: &str) -> Result<(), String> {
    let ast = formualizer_parse::parser::parse(f).map_err(|e| e.to_string())?;
    wb.engine_mut().define_caller_relative_name(n, ast, NameScope::Workbook).map_err(|e| e.to_string())
}
fn v(wb: &Workbook, r: u32, c: u32) -> String {
    match wb.get_value("S", r, c) { Some(V::Error(e)) => format!("{e}"), x => format!("{x:?}") }
}
fn hit(wb: &mut Workbook, r: u32, f: &str) -> String {
    if let Err(e) = wb.set_formula("S", r, 2, f) { return format!("SETERR {e}"); }
    match wb.evaluate_all() { Ok(_) => v(wb, r, 2), Err(e) => format!("EVALERR {e}") }
}

#[test]
fn ulang_hapus_daftar() {
    let mut wb = buku();
    def(&mut wb, "Diskon", "=LAMBDA(harga, persen, harga*(1-persen))").unwrap();
    println!("lower/upper {} {}", hit(&mut wb, 1, "=diskon(A1,10%)"), hit(&mut wb, 2, "=SUM(DISKON(A1,10%),1)"));
    println!("formula text {:?} {:?}", wb.get_formula("S",1,2), wb.get_formula("S",2,2));
    for s in wb.engine().named_ranges_snapshot() {
        if let NamedDefinition::Formula{ast,..} = &s.definition { println!("list {} {:?} canonical={}", s.name, s.scope, formualizer_parse::pretty::canonical_formula(ast)); }
    }
    println!("define dup {:?}", def(&mut wb, "DISKON", "=LAMBDA(x,x)"));
    // redefine through delete+define, no resend
    wb.engine_mut().delete_name("DISKON", NameScope::Workbook).unwrap();
    println!("eval {:?}", wb.evaluate_all().map(|_|()));
    println!("deleted, no resend: {} {}", v(&wb,1,2), v(&wb,2,2));
    def(&mut wb, "DISKON", "=LAMBDA(a,b,a*(1-b)+1)").unwrap();
    wb.evaluate_all().unwrap();
    println!("redefined, no resend: {} {}", v(&wb,1,2), v(&wb,2,2));
    println!("redefined+resend: {}", hit(&mut wb, 1, "=DISKON(A1,10%)"));
    // delete+define without evaluation in between
    let mut wb = buku();
    def(&mut wb, "D", "=LAMBDA(x,x*2)").unwrap();
    println!("D {}", hit(&mut wb, 1, "=D(A1)"));
    wb.engine_mut().delete_name("D", NameScope::Workbook).unwrap();
    def(&mut wb, "D", "=LAMBDA(x,x*3)").unwrap();
    wb.evaluate_all().unwrap();
    println!("D swapped no eval between, no resend: {}", v(&wb,1,2));
    // update_name
    let ast = formualizer_parse::parser::parse("=LAMBDA(x,x*4)").unwrap();
    println!("update_name {:?}", wb.engine_mut().update_name("D", NamedDefinition::Formula{ast,dependencies:vec![],range_deps:vec![]}, NameScope::Workbook).map_err(|e|e.to_string()));
    println!("eval {:?} val {}", wb.evaluate_all().map(|_|()), v(&wb,1,2));
    println!("resend {}", hit(&mut wb, 1, "=D(A1)"));
}

#[test]
fn nama_sah() {
    for n in ["AB12","R1C1","R","C","R1","SUM","MMULT","TRUE","LOG10","PAJAK.PPN","a b","1A","Ñame","_x","X-Y","XFD1048576","XFE1","LAMBDA","\\a","A?"] {
        let mut wb = buku();
        let d = def(&mut wb, n, "=LAMBDA(x,x+7)");
        println!("{n}: def={d:?} call={}", hit(&mut wb, 1, &format!("={n}(1)")));
    }
    // vs custom fn
    for dulu in [true,false] {
        let mut wb = buku();
        if dulu { def(&mut wb, "F1X", "=LAMBDA(x,x+7)").unwrap(); }
        println!("custom reg {:?}", wb.register_custom_function("F1X", CustomFnOptions::default(), Arc::new(|_:&[V]| Ok(V::Number(-1.0)))));
        if !dulu { println!("def {:?}", def(&mut wb, "F1X", "=LAMBDA(x,x+7)")); }
        println!("name-first={dulu} call={}", hit(&mut wb, 1, "=F1X(1)"));
    }
}

#[test]
fn argumen() {
    let mut wb = buku();
    def(&mut wb, "TAMBAH", "=LAMBDA(a,b,a+b)").unwrap();
    def(&mut wb, "OPS", "=LAMBDA(a,[b],IF(ISOMITTED(b),a,a+b))").map_err(|e| println!("[b] parse {e}")).ok();
    def(&mut wb, "OPS2", "=LAMBDA(a,b,IF(ISOMITTED(b),a,a+b))").unwrap();
    def(&mut wb, "TETAP", "=S!$A$1*2").unwrap();
    def(&mut wb, "JUMLAH", "=LAMBDA(r,SUM(r))").unwrap();
    def(&mut wb, "BUKAN", "=5").unwrap();
    for (i,f) in ["=TAMBAH(1,2)","=TAMBAH(1)","=TAMBAH(1,)","=TAMBAH(1,2,3)","=TAMBAH","=TAMBAH()","=OPS(5)","=OPS2(5)","=OPS2(5,)","=OPS2(5,1)","=TETAP","=JUMLAH(A1:A3)","=BUKAN(1)","=BUKAN","=TAMBAH(A1:A3,1)","=_xlfn.TAMBAH(1,2)"].iter().enumerate() {
        println!("{f} -> {}", hit(&mut wb, i as u32*5+1, f));
    }
}

#[test]
fn bersarang_telat() {
    let mut wb = buku();
    println!("LUAR sebelum: {}", hit(&mut wb, 1, "=LUAR(A1)"));
    println!("nested: {}", hit(&mut wb, 2, "=SUM(1,IF(TRUE,LUAR(A1),0))"));
    def(&mut wb, "LUAR", "=LAMBDA(x,DALAM(x)+1)").unwrap();
    wb.evaluate_all().unwrap();
    println!("LUAR defined no resend: {} {}", v(&wb,1,2), v(&wb,2,2));
    println!("resend: {} {}", hit(&mut wb, 1, "=LUAR(A1)"), hit(&mut wb, 2, "=SUM(1,IF(TRUE,LUAR(A1),0))"));
    def(&mut wb, "DALAM", "=LAMBDA(x,x*2)").unwrap();
    wb.evaluate_all().unwrap();
    println!("DALAM defined no resend: {} {}", v(&wb,1,2), v(&wb,2,2));
    println!("resend cell only: {} {}", hit(&mut wb, 1, "=LUAR(A1)"), hit(&mut wb, 2, "=SUM(1,IF(TRUE,LUAR(A1),0))"));
    // redefine inner, does outer cell follow?
    wb.engine_mut().delete_name("DALAM", NameScope::Workbook).unwrap();
    def(&mut wb, "DALAM", "=LAMBDA(x,x*5)").unwrap();
    wb.evaluate_all().unwrap();
    println!("DALAM redefined no resend: {} {}", v(&wb,1,2), v(&wb,2,2));
    println!("resend: {} {}", hit(&mut wb, 1, "=LUAR(A1)"), hit(&mut wb, 2, "=SUM(1,IF(TRUE,LUAR(A1),0))"));
    // name uses late custom function
    def(&mut wb, "PAKAI", "=LAMBDA(x,KODE(x)+1)").unwrap();
    println!("PAKAI before {}", hit(&mut wb, 3, "=PAKAI(1)"));
    wb.register_custom_function("KODE", CustomFnOptions::default(), Arc::new(|a:&[V]| Ok(a[0].clone()))).unwrap();
    wb.evaluate_all().unwrap();
    println!("KODE registered no resend {} ; resend {}", v(&wb,3,2), hit(&mut wb, 3, "=PAKAI(1)"));
    // bare (non-call) late name
    println!("bare before {}", hit(&mut wb, 4, "=ANGKA+1"));
    def(&mut wb, "ANGKA", "=5").unwrap();
    wb.evaluate_all().unwrap();
    println!("bare no resend {}", v(&wb,4,2));
    // sheet edit adjusts name
    wb.engine_mut().delete_name("ANGKA", NameScope::Workbook).unwrap();
    def(&mut wb, "PAKAISEL", "=LAMBDA(x,x*S!$A$5)").unwrap();
    wb.engine_mut().insert_rows("S", 2, 3).unwrap();
    for s in wb.engine().named_ranges_snapshot() { if let NamedDefinition::Formula{ast,..} = &s.definition { println!("after insert: {} {}", s.name, formualizer_parse::pretty::canonical_formula(ast)); } }
}

#[test]
fn ast_kosong_di_cache() {
    // plain-value overrides: same text resent through set_value(Empty)+set_formula
    let mut wb = buku();
    println!("{}", hit(&mut wb, 1, "=NANTI(A1)"));
    def(&mut wb, "NANTI", "=LAMBDA(x,x)").unwrap();
    wb.set_value("S",1,2,V::Empty).unwrap();
    println!("clear+resend {}", hit(&mut wb, 1, "=NANTI(A1)"));
}

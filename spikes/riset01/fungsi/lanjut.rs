use formualizer_common::{ExcelError, ExcelErrorKind, LiteralValue as V};
use formualizer_eval::engine::named_range::NameScope;
use formualizer_eval::function::{FnCaps, Function};
use formualizer_eval::interpreter::Interpreter;
use formualizer_eval::traits::{ArgumentHandle, CalcValue, FunctionContext};
use formualizer_workbook::{CustomFnOptions, LoadStrategy, NativeXlsxAdapter, SpreadsheetReader, Workbook, WorkbookConfig};
use std::{collections::BTreeSet, sync::{Arc, Mutex}};
fn opt() -> CustomFnOptions { CustomFnOptions::default() }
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
fn argumen() {
    let mut wb = buku();
    def(&mut wb, "TAMBAH", "=LAMBDA(a,b,a+b)").unwrap();
    println!("[b]: {:?}", def(&mut wb, "OPS", "=LAMBDA(a,[b],IF(ISOMITTED(b),a,a+b))"));
    def(&mut wb, "OPSI", "=LAMBDA(a,b,IF(ISOMITTED(b),a,a+b))").unwrap();
    def(&mut wb, "TETAP", "=S!$A$1*2").unwrap();
    def(&mut wb, "JUMLAH", "=LAMBDA(r,SUM(r))").unwrap();
    def(&mut wb, "BUKAN", "=5").unwrap();
    def(&mut wb, "RELATIF", "=LAMBDA(x,x*A1)").unwrap();
    def(&mut wb, "ACAK", "=LAMBDA(x,x+RAND())").unwrap();
    for (i,f) in ["=TAMBAH(1,2)","=TAMBAH(1)","=TAMBAH(1,)","=TAMBAH(1,2,3)","=TAMBAH","=TAMBAH()","=OPS(5)","=OPSI(5)","=OPSI(5,)","=OPSI(5,1)","=TETAP","=JUMLAH(A1:A3)","=BUKAN(1)","=BUKAN","=_xlfn.TAMBAH(1,2)","=RELATIF(1)"].iter().enumerate() {
        println!("{f} -> {}", hit(&mut wb, i as u32*2+1, f));
    }
    wb.set_formula("S", 60, 2, "=ACAK(1)").unwrap();
    for _ in 0..2 { wb.evaluate_all().unwrap(); println!("ACAK {}", v(&wb,60,2)); }
}

#[test]
fn gerigi() {
    for arr in [vec![vec![V::Number(1.0), V::Number(2.0)], vec![V::Number(3.0)]], vec![], vec![vec![]]] {
        let mut wb = buku();
        let a = arr.clone();
        wb.register_custom_function("G", opt(), Arc::new(move |_: &[V]| Ok(V::Array(a.clone())))).unwrap();
        wb.set_formula("S", 1, 2, "=G()").unwrap();
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| wb.evaluate_all().map(|_| ())));
        println!("{arr:?} => {:?} poisoned={} val={}", p.map_err(|_| "ENGINE PANIC"), wb.engine().is_poisoned(), v(&wb,1,2));
    }
    let mut wb = buku();
    for (n, x) in [("NANF", V::Number(f64::NAN)), ("INF", V::Number(f64::INFINITY)), ("KOS", V::Empty), ("PEND", V::Pending), ("PANJANG", V::Text("x".repeat(40000)))] {
        wb.register_custom_function(n, opt(), Arc::new(move |_: &[V]| Ok(x.clone()))).unwrap();
    }
    for (i,f) in ["=NANF()","=INF()","=KOS()","=PEND()","=LEN(PANJANG())","=ISBLANK(KOS())"].iter().enumerate() { println!("{f} {}", hit(&mut wb, i as u32+1, f)); }
}

#[test]
fn pesan_lewat_interpreter() {
    let mut wb = buku();
    let log: Arc<Mutex<Vec<String>>> = Default::default();
    let l = log.clone();
    wb.register_custom_function("GAGAL", opt(), Arc::new(move |_: &[V]| { l.lock().unwrap().push("pesan asli".into()); Err(ExcelError::new(ExcelErrorKind::Value).with_message("pesan asli")) })).unwrap();
    def(&mut wb, "BUNGKUS", "=LAMBDA(x,GAGAL(x))").unwrap();
    for (i,f) in ["=GAGAL(A1)","=1+GAGAL(1)","=IFERROR(GAGAL(1),9)","=B1+1","=BUNGKUS(1)","=TIDAKADA(1)","=GAGAL(A1:A3)","=SUM(TRUE,TIDAK.ADA2(1))"].iter().enumerate() {
        println!("{f} grid={}", hit(&mut wb, i as u32+1, f));
        log.lock().unwrap().clear();
        let ast = wb.engine().get_cell("S", i as u32+1, 2).unwrap().0.unwrap();
        let sid = wb.engine().sheet_id("S").unwrap();
        let cell = formualizer_eval::CellRef::new(sid, formualizer_eval::Coord::from_excel(i as u32+1, 2, true, true));
        let it = Interpreter::new_with_cell(wb.engine(), "S", cell);
        let r = it.evaluate_ast(&ast).map(|c| format!("{:?}", c.into_literal()));
        println!("   interp={r:?} log={:?} after-grid={}", log.lock().unwrap(), v(&wb, i as u32+1, 2));
    }
    // engine diagnostics
    wb.engine_mut().enable_operation_diagnostics(100);
    for r in 1..=8 { let f = wb.get_formula("S", r, 2).unwrap(); wb.set_formula("S", r, 2, &f).unwrap(); }
    wb.evaluate_all().unwrap();
    for r in wb.engine().operation_diagnostics().unwrap().unwrap().roots { println!("diag {:?} {:?} {:?}", r.cell, r.named_vertex, r.operation); }
}

struct Munitku;
impl Function for Munitku {
    fn caps(&self) -> FnCaps { FnCaps::PURE | FnCaps::MAY_SPILL }
    fn name(&self) -> &'static str { "MUNIT" }
    fn eval<'a,'b,'c>(&self, args: &'c [ArgumentHandle<'a,'b>], ctx: &dyn FunctionContext<'b>) -> Result<CalcValue<'b>, ExcelError> {
        println!("   MUNIT args={} cell={:?}", args.len(), ctx.current_cell());
        Ok(CalcValue::Scalar(V::Array(vec![vec![V::Number(1.0),V::Number(0.0)],vec![V::Number(0.0),V::Number(1.0)]])))
    }
}

#[test]
fn global_dan_xlsx() {
    println!("_xlfn.MUNIT before: {}", formualizer_eval::function_registry::get("", "MUNIT").is_some());
    let mut lama = buku();
    println!("late global before: {}", hit(&mut lama, 1, "=MUNIT(2)"));
    println!("reg {:?}", formualizer_eval::function_registry::try_register_function(Arc::new(Munitku)).map_err(|_| "err"));
    lama.evaluate_all().unwrap();
    println!("late global no resend: {}", v(&lama,1,2));
    let mut wb = buku();
    wb.register_custom_function("KUSTOM.F", opt(), Arc::new(|_: &[V]| Ok(V::Number(5.0)))).unwrap();
    def(&mut wb, "DISKON", "=LAMBDA(a,b,a*(1-b))").unwrap();
    for (i,f) in ["=MUNIT(2)","","=_xlfn.MUNIT(2)","","=KUSTOM.F(1)","=DISKON(A1,10%)","=XLOOKUP(1,A1:A2,A1:A2)","=REGEXTEST(\"a\",\"a\")","=LET(x,1,x+1)"].iter().enumerate() {
        if f.is_empty() { continue; }
        println!("{f} {}", hit(&mut wb, i as u32+1, f));
    }
    println!("C2 {}", v(&wb, 2, 3));
    let bytes = wb.to_xlsx_bytes().unwrap();
    std::fs::write("/tmp/claude-1000/s/380086394862/scratchpad/probe/keluar.xlsx", &bytes).unwrap();
    let adapter = NativeXlsxAdapter::open_bytes(bytes).unwrap();
    let mut b = Workbook::from_reader(adapter, LoadStrategy::EagerAll, WorkbookConfig::interactive()).unwrap();
    println!("reopen eval {:?}", b.evaluate_all().map(|_|()));
    for r in 1..=9 { println!("reopen r{r}: {:?} {}", b.get_formula("S",r,2), v(&b,r,2)); }
    println!("import diag {:?}", b.name_import_diagnostics());
}

#[test]
fn utas_dan_reentran() {
    let mut wb = buku();
    let t: Arc<Mutex<BTreeSet<String>>> = Default::default();
    let u = t.clone();
    wb.register_custom_function("T", opt(), Arc::new(move |a: &[V]| {
        u.lock().unwrap().insert(format!("{:?}", std::thread::current().id()));
        let mut dalam = buku();
        let x = hit(&mut dalam, 1, "=SUM(1,2)");
        assert_eq!(x, "Some(Number(3.0))");
        Ok(a[0].clone())
    })).unwrap();
    for r in 1..=300u32 { wb.set_value("S", r, 1, V::Number(r as f64)).unwrap(); wb.set_formula("S", r, 2, &format!("=T(A{r}*{r})")).unwrap(); }
    wb.evaluate_all().unwrap();
    println!("threads {} main {:?} b300={}", t.lock().unwrap().len(), std::thread::current().id(), v(&wb,300,2));
}

#[test]
fn biaya_pindai() {
    let mut wb = buku();
    let n = 20000u32;
    let fs: Vec<Vec<String>> = (1..=n).map(|r| vec![format!("=IF(A{r}>1,DISKON(A{r},0.1),{r})")]).collect();
    wb.set_formulas("S", 1, 2, &fs).unwrap();
    wb.evaluate_all().unwrap();
    let t = std::time::Instant::now();
    let mut k = 0;
    for r in 1..=n { if let Some((Some(a), _)) = wb.engine().get_cell("S", r, 2) { if format!("{:?}", a.node_type).contains("DISKON") { k += 1; } } }
    println!("get_cell+Debug scan {k} in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let mut k = 0;
    for r in 1..=n { if let Some((Some(a), _)) = wb.engine().get_cell("S", r, 2) { if cari(&a) { k += 1; } } }
    println!("get_cell+walk scan {k} in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let mut k = 0;
    for r in 1..=n { if wb.get_formula("S", r, 2).is_some_and(|f| f.contains("DISKON(")) { k += 1; } }
    println!("get_formula+contains scan {k} in {:?}", t.elapsed());
}
fn cari(a: &formualizer_parse::ASTNode) -> bool {
    use formualizer_parse::parser::ASTNodeType as T;
    match &a.node_type {
        T::Function{name,args} => name.eq_ignore_ascii_case("DISKON") || args.iter().any(cari),
        T::BinaryOp{left,right,..} => cari(left)||cari(right),
        T::UnaryOp{expr,..} => cari(expr),
        T::Call{callee,args} => cari(callee)||args.iter().any(cari),
        T::Array(r) => r.iter().flatten().any(cari),
        _ => false }
}

#[test]
fn daftar_fungsi() {
    formualizer_eval::builtins::load_builtins();
    let mut s = formualizer_eval::function_registry::snapshot_registered();
    s.sort_by(|a,b| a.1.cmp(&b.1));
    println!("count {} ns {:?}", s.len(), s.iter().map(|x| x.0.clone()).collect::<BTreeSet<_>>());
    let mut al = 0; let mut var = 0; let mut bad = vec![];
    for (_, n, f) in &s {
        al += f.aliases().len(); if f.variadic() { var += 1; }
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f.arg_schema().len())).is_err() { bad.push(n.clone()); }
    }
    println!("aliases {al} variadic {var} schema-panics {bad:?}");
    for n in ["PMT","SUM","TEXTJOIN","XLOOKUP","LET","ISOMITTED"] { let f = formualizer_eval::function_registry::get("", n); println!("{n} {:?}", f.map(|f| (f.min_args(), f.variadic(), f.arg_schema().iter().map(|a| (a.required, a.kinds.clone())).collect::<Vec<_>>()))); }
    println!("NAMES {}", s.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" "));
    for n in ["IF","SUM","LAMBDA","CELL","MMULT","REGEXTEST","_xlfn.XLOOKUP","CUBEVALUE","STOCKHISTORY","WEBSERVICE","CEILING.MATH"] { println!("{n} exists={}", formualizer_eval::function_registry::get("", n).is_some()); }
}

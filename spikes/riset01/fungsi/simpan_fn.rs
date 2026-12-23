use formualizer_common::LiteralValue as V;
use formualizer_eval::engine::named_range::NameScope;
use formualizer_workbook::{CustomFnOptions, LoadStrategy, NativeXlsxAdapter, SpreadsheetReader, Workbook, WorkbookConfig};
use std::{collections::BTreeSet, sync::{Arc, Mutex}};
fn opt() -> CustomFnOptions { CustomFnOptions::default() }
fn buku() -> Workbook { let mut wb = Workbook::new_with_config(WorkbookConfig::interactive()); wb.add_sheet("S").unwrap(); wb }
fn v(wb: &Workbook, r: u32, c: u32) -> String { match wb.get_value("S", r, c) { Some(V::Error(e)) => format!("{e}"), x => format!("{x:?}") } }
fn munit() -> Arc<dyn formualizer_workbook::CustomFnHandler> { Arc::new(|_: &[V]| Ok(V::Array(vec![vec![V::Number(1.0),V::Number(0.0)],vec![V::Number(0.0),V::Number(1.0)]]))) }
#[test]
fn bolak_balik() {
    let mut wb = buku();
    wb.register_custom_function("MUNIT", opt(), munit()).unwrap();
    wb.register_custom_function("_XLFN.MUNIT", opt(), munit()).unwrap();
    let fs = ["=MUNIT(2)","=_xlfn.MUNIT(2)","=SEQUENCE(2)","=A1:A2*2","=TRANSPOSE({1,2})"];
    for (i,f) in fs.iter().enumerate() { wb.set_formula("S", i as u32*3+1, 2, f).unwrap(); }
    wb.evaluate_all().unwrap();
    for i in 0..5u32 { println!("{} {} / {}", fs[i as usize], v(&wb,i*3+1,2), v(&wb,i*3+2,3)); }
    let b = NativeXlsxAdapter::open_bytes(wb.to_xlsx_bytes().unwrap()).unwrap();
    let mut b = Workbook::from_reader(b, LoadStrategy::EagerAll, WorkbookConfig::interactive()).unwrap();
    println!("reopen: before register {:?}", b.evaluate_all().map(|_|()));
    for i in 0..5u32 { println!("  {:?} {}", b.get_formula("S",i*3+1,2), v(&b,i*3+1,2)); }
    b.register_custom_function("MUNIT", opt(), munit()).unwrap();
    for i in 0..1u32 { let f=b.get_formula("S",1,2).unwrap(); b.set_formula("S",i*3+1,2,&f).unwrap(); }
    b.evaluate_all().unwrap();
    println!("  after resend {} {}", v(&b,1,2), v(&b,2,3));
}
#[test]
fn daftar_sebelum_baca() {
    // fungsi harus sudah terdaftar saat file dibaca
    let mut wb = buku();
    wb.register_custom_function("KODEKU", opt(), Arc::new(|_: &[V]| Ok(V::Number(3.0)))).unwrap();
    wb.set_formula("S",1,1,"=KODEKU()").unwrap(); wb.evaluate_all().unwrap();
    let bytes = wb.to_xlsx_bytes().unwrap();
    let mut b = Workbook::from_reader(NativeXlsxAdapter::open_bytes(bytes).unwrap(), LoadStrategy::EagerAll, WorkbookConfig::interactive()).unwrap();
    println!("staged after open: {}", b.has_staged_formulas());
    b.register_custom_function("KODEKU", opt(), Arc::new(|_: &[V]| Ok(V::Number(3.0)))).unwrap();
    b.evaluate_all().unwrap();
    println!("registered between open and first eval: {}", v(&b,1,1));
}
#[test]
fn utas() {
    let mut wb = buku();
    let t: Arc<Mutex<BTreeSet<String>>> = Default::default();
    let u = t.clone();
    wb.register_custom_function("UTAS", opt(), Arc::new(move |a: &[V]| {
        u.lock().unwrap().insert(format!("{:?}", std::thread::current().id()));
        let mut d = buku(); d.set_formula("S",1,1,"=SUM(1,2)").unwrap(); d.evaluate_all().unwrap();
        assert_eq!(v(&d,1,1), "Some(Number(3.0))");
        Ok(a[0].clone())
    })).unwrap();
    for r in 1..=300u32 { wb.set_value("S", r, 1, V::Number(r as f64)).unwrap(); wb.set_formula("S", r, 2, &format!("=UTAS(A{r}*{r})")).unwrap(); }
    wb.evaluate_all().unwrap();
    println!("threads {} main {:?} b300={}", t.lock().unwrap().len(), std::thread::current().id(), v(&wb,300,2));
}
#[test]
fn volatil_dalam_lambda() {
    let mut wb = buku();
    let mut d = |n: &str, f: &str, wb: &mut Workbook| wb.engine_mut().define_caller_relative_name(n, formualizer_parse::parser::parse(f).unwrap(), NameScope::Workbook).unwrap();
    d("ACAK", "=LAMBDA(x,x+RAND())", &mut wb); d("RELATIF", "=LAMBDA(x,x*A1)", &mut wb); d("LUARAN", "=LAMBDA(x,x*S!$A$1)", &mut wb);
    wb.set_value("S",1,1,V::Number(10.0)).unwrap(); wb.set_value("S",7,6,V::Number(3.0)).unwrap();
    for (r,f) in [(1,"=ACAK(1)"),(2,"=RAND()"),(3,"=LAMBDA(x,x+RAND())(1)"),(4,"=ACAK(1)+0*RAND()")] { wb.set_formula("S",r,2,f).unwrap(); }
    wb.set_formula("S",7,8,"=RELATIF(1)").unwrap(); wb.set_formula("S",8,8,"=LUARAN(1)").unwrap();
    for _ in 0..3 { wb.evaluate_all().unwrap(); println!("named {} rand {} inline {} forced {}", v(&wb,1,2), v(&wb,2,2), v(&wb,3,2), v(&wb,4,2)); }
    println!("RELATIF at H7 {} ; absolute {}", v(&wb,7,8), v(&wb,8,8));
}
#[test]
fn tukar_langsung() {
    // delete+define back to back without resend, repeated, after evaluation and from a chain of names
    let mut wb = buku();
    let d = |n: &str, f: &str, wb: &mut Workbook| wb.engine_mut().define_caller_relative_name(n, formualizer_parse::parser::parse(f).unwrap(), NameScope::Workbook).unwrap();
    d("D","=LAMBDA(x,x*2)",&mut wb); d("E","=LAMBDA(x,D(x)+1)",&mut wb);
    wb.set_formula("S",1,1,"=D(5)").unwrap(); wb.set_formula("S",2,1,"=E(5)").unwrap(); wb.set_formula("S",3,1,"=SUM(MAP({1,2},D))").unwrap();
    for k in 3..7 { wb.evaluate_all().unwrap(); println!("{} {} {}", v(&wb,1,1), v(&wb,2,1), v(&wb,3,1));
        wb.engine_mut().delete_name("D", NameScope::Workbook).unwrap(); d("D",&format!("=LAMBDA(x,x*{k})"),&mut wb); }
}
#[test]
fn undo_nama() {
    // teks kanonik cukup untuk menulis ulang definisi
    for f in ["=LAMBDA(harga, persen, harga*(1-persen))","=LAMBDA(_xlpm.x,_xlpm.x*2)","=LAMBDA(a,[b],a)","=LAMBDA(x,IF(x=\"a\"\"b\",{1,2;3,4},'Sheet 1'!$A$1:$B$2))","=LAMBDA(x,x%+-x^2)"] {
        match formualizer_parse::parser::parse(f) { Ok(a) => { let c = formualizer_parse::pretty::canonical_formula(&a); let c2 = formualizer_parse::parser::parse(&c).map(|b| formualizer_parse::pretty::canonical_formula(&b)); println!("{f} => {c} stable={}", c2.ok()==Some(c.clone())); } Err(e) => println!("{f} ERR {e}") }
    }
}
#[test]
fn katalog() {
    let c = formualizer_eval::builtins::catalog();
    let reg: BTreeSet<String> = { formualizer_eval::builtins::load_builtins(); formualizer_eval::function_registry::snapshot_registered().into_iter().map(|x| x.1).collect() };
    let cat: BTreeSet<String> = c.iter().map(|f| f.name.to_string()).collect();
    println!("catalog {} registry {} only-registry {:?} only-catalog {:?}", c.len(), reg.len(), reg.difference(&cat).collect::<Vec<_>>(), cat.difference(&reg).collect::<Vec<_>>());
    println!("aliases {} volatile {:?}", c.iter().map(|f| f.aliases.len()).sum::<usize>(), c.iter().filter(|f| f.volatile).map(|f| f.name).collect::<Vec<_>>());
    println!("nodesc {}", c.iter().filter(|f| f.description.is_empty()).count());
    let mut all: Vec<String> = c.iter().flat_map(|f| std::iter::once(f.name).chain(f.aliases.iter().copied())).map(String::from).collect(); all.sort();
    std::fs::write("/tmp/claude-1000/s/380086394862/scratchpad/probe/katalog.txt", all.join("\n")).unwrap();
}
#[test]
fn lokal_dan_lain() {
    let mut wb = buku();
    wb.register_custom_function("KODE2", opt(), Arc::new(|_: &[V]| Ok(V::Number(-1.0)))).unwrap();
    wb.set_value("S",1,1,V::Number(1.0)).unwrap(); wb.set_value("S",2,1,V::Number(2.0)).unwrap();
    let fs = ["=LET(KODE2,LAMBDA(x,x+1),KODE2(1))","=LET(SUM,LAMBDA(x,x+1),SUM(1))","=LAMBDA(f,f(3))(LAMBDA(x,x*2))","=SUM(MAP(A1:A2,TELAT))","=SUM(MAP(A1:A2,KODE2))","=REGEXEXTRACT(\"foobar\",\"foo(?=bar)\")","=REGEXEXTRACT(\"aa\",\"(a)\\1\")","=REGEXEXTRACT(\"a\",\"(\")","=REGEXEXTRACT(\"٣\",\"\\d\")","=REGEXEXTRACT(\"abc\",\"B\",0,TRUE)","=SUM(REGEXEXTRACT(A1:A2,\"[0-9]\")+0)"];
    for (i,f) in fs.iter().enumerate() { wb.set_formula("S", i as u32+1, 5, f).unwrap(); wb.evaluate_all().unwrap(); println!("{f} -> {}", v(&wb,i as u32+1,5)); }
    wb.engine_mut().define_caller_relative_name("TELAT", formualizer_parse::parser::parse("=LAMBDA(x,x*10)").unwrap(), NameScope::Workbook).unwrap();
    wb.evaluate_all().unwrap(); println!("bare late lambda in MAP, no resend: {}", v(&wb,4,5));
    let g = wb.get_formula("S",4,5).unwrap(); wb.set_formula("S",4,5,&g).unwrap(); wb.evaluate_all().unwrap(); println!("resend: {}", v(&wb,4,5));
}

// Probes print facts; run with --nocapture.
use formualizer_common::{ExcelError, ExcelErrorKind, LiteralValue as V};
use formualizer_workbook::{CustomFnOptions, Workbook, WorkbookConfig};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};

fn buku() -> Workbook {
    let mut wb = Workbook::new_with_config(WorkbookConfig::interactive());
    wb.add_sheet("S").unwrap();
    wb
}
fn v(wb: &Workbook, r: u32, c: u32) -> String { format!("{:?}", wb.get_value("S", r, c)) }
fn opt() -> CustomFnOptions { CustomFnOptions::default() }

type Log = Arc<Mutex<Vec<String>>>;
fn rekam(wb: &mut Workbook, nama: &str, o: CustomFnOptions) -> Log {
    let log: Log = Default::default();
    let l = log.clone();
    wb.register_custom_function(nama, o, Arc::new(move |a: &[V]| {
        l.lock().unwrap().push(format!("{a:?}"));
        Ok(V::Number(a.len() as f64))
    })).unwrap();
    log
}

#[test]
fn argumen() {
    let mut wb = buku();
    let log = rekam(&mut wb, "rekam", opt());
    wb.set_value("S", 1, 1, V::Number(1.0)).unwrap();
    wb.set_value("S", 2, 1, V::Text("x".into())).unwrap();
    wb.set_formula("S", 4, 1, "=1/0").unwrap();
    for (i, f) in ["=REKAM()", "=REKAM(A3)", "=REKAM(A1:A4)", "=REKAM(1/0)", "=REKAM(A4,2)", "=REKAM(1,,3)", "=REKAM(1,)",
        "=REKAM({1,2;3,4})", "=REKAM(A1:A1)", "=rekam(TRUE,\"t\",DATE(2026,1,2))", "=REKAM(NAMATAKADA)", "=REKAM(NOFN(1))", "=REKAM(LAMBDA(x,x))",
        "=REKAM(C1:D2)", "=SUM(REKAM(1,2),1)", "=_xlfn.REKAM(1)", "=REKAM(A1:A2*2)", "=REKAM(A:A)"].iter().enumerate() {
        log.lock().unwrap().clear();
        let r = i as u32 + 1;
        println!("SET {f}: {:?}", wb.set_formula("S", r, 6, f));
        println!("  EVAL {:?}", wb.evaluate_all().map(|_| ()));
        let l = format!("{:?}", log.lock().unwrap());
        println!("  -> {} | args {}", v(&wb, r, 6), l.chars().take(420).collect::<String>());
    }
}

#[test]
fn nama() {
    for n in ["PAJAK.PPN", "a b", "AB12", "A1", "PPN_1", "Ñame", "éa", "1A", "R1C1", "TRUE", "X", "FOO-BAR", "SUM", "MMULT", "HITUNG.x.y", "LAMBDA", "LOG10", "_X", "R", "C"] {
        let mut wb = buku();
        let r = wb.register_custom_function(n, opt(), Arc::new(|_: &[V]| Ok(V::Number(7.0))));
        let set = wb.set_formula("S", 1, 1, &format!("={n}(1)")).map_err(|e| e.to_string());
        let low = wb.set_formula("S", 2, 1, &format!("={}(1)", n.to_lowercase())).map_err(|e| e.to_string());
        let ev = wb.evaluate_all().map(|_| ()).map_err(|e| e.to_string());
        println!("{n}: reg={:?} set={set:?}/{low:?} ev={ev:?} val={} low={} text={:?}", r.map_err(|e| e.to_string()), v(&wb,1,1), v(&wb,2,1), wb.get_formula("S",2,1));
    }
}

#[test]
fn hasil_dan_galat() {
    let mut wb = buku();
    wb.register_custom_function("GAGAL", opt(), Arc::new(|_: &[V]| Err(ExcelError::new(ExcelErrorKind::Value).with_message("pesan asli")))).unwrap();
    wb.register_custom_function("GAGALNILAI", opt(), Arc::new(|_: &[V]| Ok(V::Error(ExcelError::new(ExcelErrorKind::Num).with_message("pesan nilai"))))).unwrap();
    wb.register_custom_function("PANIK", opt(), Arc::new(|_: &[V]| panic!("panik asli"))).unwrap();
    wb.register_custom_function("KOTAK", opt(), Arc::new(|_: &[V]| Ok(V::Array(vec![vec![V::Number(1.0), V::Empty], vec![V::Text("a".into()), V::Error(ExcelError::new(ExcelErrorKind::Na))]])))).unwrap();
    wb.register_custom_function("GERIGI", opt(), Arc::new(|_: &[V]| Ok(V::Array(vec![vec![V::Number(1.0), V::Number(2.0)], vec![V::Number(3.0)]])))).unwrap();
    wb.register_custom_function("KOSONG", opt(), Arc::new(|_: &[V]| Ok(V::Empty))).unwrap();
    wb.register_custom_function("ARRKOSONG", opt(), Arc::new(|_: &[V]| Ok(V::Array(vec![])))).unwrap();
    wb.register_custom_function("NANF", opt(), Arc::new(|_: &[V]| Ok(V::Number(f64::NAN)))).unwrap();
    wb.register_custom_function("DUA", CustomFnOptions{min_args:1,max_args:Some(2),..opt()}, Arc::new(|_: &[V]| Ok(V::Int(2)))).unwrap();
    for (i, f) in ["=GAGAL()", "=GAGALNILAI()", "=PANIK()", "=KOTAK()", "=GERIGI()", "=KOSONG()", "=ARRKOSONG()", "=NANF()", "=DUA()", "=DUA(1,2,3)", "=IFERROR(GAGAL(),9)", "=TIDAKADA(1)", "=1+GAGAL()"].iter().enumerate() {
        let r = i as u32 * 3 + 1;
        wb.set_formula("S", r, 1, f).unwrap();
        let e = wb.evaluate_all().map(|_| ());
        println!("{f}: {e:?}\n  get={} right={} below={}", v(&wb, r, 1), v(&wb, r, 2), v(&wb, r+1, 1));
        println!("  evaluate_cell={:?}", wb.evaluate_cell("S", r, 1));
    }
}

#[test]
fn volatil_lepas_ganti() {
    let mut wb = buku();
    let n = Arc::new(AtomicUsize::new(0));
    let m = n.clone();
    wb.register_custom_function("V", CustomFnOptions{volatile:true, ..opt()}, Arc::new(move |_: &[V]| Ok(V::Number(m.fetch_add(1, Ordering::SeqCst) as f64)))).unwrap();
    let k = Arc::new(AtomicUsize::new(0));
    let kk = k.clone();
    wb.register_custom_function("P", opt(), Arc::new(move |_: &[V]| Ok(V::Number(kk.fetch_add(1, Ordering::SeqCst) as f64)))).unwrap();
    wb.set_formula("S", 1, 1, "=V()").unwrap();
    wb.set_formula("S", 2, 1, "=P(B1)").unwrap();
    for _ in 0..3 { wb.evaluate_all().unwrap(); println!("volatile {} pure {}", v(&wb,1,1), v(&wb,2,1)); }
    wb.unregister_custom_function("p").unwrap();
    wb.evaluate_all().unwrap();
    println!("after unregister (no edit): {}", v(&wb,2,1));
    wb.set_value("S", 1, 2, V::Number(5.0)).unwrap();
    println!("eval {:?}", wb.evaluate_all().map(|_|()));
    println!("after unregister + input edit: {}", v(&wb,2,1));
    wb.register_custom_function("P", opt(), Arc::new(|_: &[V]| Ok(V::Number(100.0)))).unwrap();
    wb.evaluate_all().unwrap();
    println!("after re-register (no edit): {}", v(&wb,2,1));
    let f = wb.get_formula("S",2,1).unwrap();
    wb.set_formula("S",2,1,&f).unwrap();
    wb.evaluate_all().unwrap();
    println!("after re-register + resend: {}", v(&wb,2,1));
    // redefinition while value is alive
    wb.unregister_custom_function("P").unwrap();
    wb.register_custom_function("P", opt(), Arc::new(|_: &[V]| Ok(V::Number(200.0)))).unwrap();
    wb.evaluate_all().unwrap();
    println!("after swap (no edit): {}", v(&wb,2,1));
}

#[test]
fn override_bawaan() {
    let mut wb = buku();
    for r in 1..=20 { wb.set_value("S", r, 1, V::Number(1.0)).unwrap(); wb.set_formula("S", r, 2, &format!("=ABS(A{r})")).unwrap(); }
    wb.set_formula("S", 1, 3, "=SUM(A1:A3)").unwrap();
    wb.evaluate_all().unwrap();
    for n in ["ABS","SUM"] { println!("{:?}", wb.register_custom_function(n, CustomFnOptions{allow_override_builtin:true,..opt()}, Arc::new(|_: &[V]| Ok(V::Number(42.0)))));}
    wb.evaluate_all().unwrap();
    println!("old formula: {} {}", v(&wb,1,2), v(&wb,1,3));
    for r in 1..=20 { wb.set_formula("S", r, 4, &format!("=ABS(A{r})")).unwrap(); }
    wb.set_formula("S", 1, 5, "=SUM(A1:A3)").unwrap();
    wb.evaluate_all().unwrap();
    println!("new formula: {} {} {}", v(&wb,1,4), v(&wb,20,4), v(&wb,1,5));
}

#[test]
fn belakangan() {
    let mut wb = buku();
    wb.set_value("S", 1, 1, V::Number(3.0)).unwrap();
    wb.set_formula("S", 1, 2, "=TELAT(A1)").unwrap();
    wb.set_formula("S", 2, 2, "=SUM(1,IF(TRUE,TELAT(A1),0))").unwrap();
    wb.set_formula("S", 3, 2, "=B1+B2").unwrap();
    wb.evaluate_all().unwrap();
    println!("before {} {} {}", v(&wb,1,2), v(&wb,2,2), v(&wb,3,2));
    wb.register_custom_function("TELAT", opt(), Arc::new(|a: &[V]| Ok(a[0].clone()))).unwrap();
    wb.evaluate_all().unwrap();
    println!("registered, no resend {} {} {}", v(&wb,1,2), v(&wb,2,2), v(&wb,3,2));
    for r in 1..=2 { let f = wb.get_formula("S",r,2).unwrap(); println!("text {f}"); wb.set_formula("S",r,2,&f).unwrap(); }
    wb.evaluate_all().unwrap();
    println!("resent {} {} {}", v(&wb,1,2), v(&wb,2,2), v(&wb,3,2));
}

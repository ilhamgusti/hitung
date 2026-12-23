use formualizer_common::LiteralValue as V;
use formualizer_eval::engine::named_range::NameScope;
use formualizer_workbook::{Workbook, WorkbookConfig};
fn jalan(defs: &[(&str,&str)], fs: &[&str]) {
    let mut wb = Workbook::new_with_config(WorkbookConfig::interactive());
    wb.add_sheet("S").unwrap();
    for (n,f) in defs { let a = formualizer_parse::parser::parse(f).unwrap(); println!("def {n} {:?}", wb.engine_mut().define_caller_relative_name(n, a, NameScope::Workbook).map_err(|e|e.to_string())); }
    for (i,f) in fs.iter().enumerate() {
        let t = std::time::Instant::now();
        wb.set_formula("S", i as u32+1, 1, f).unwrap();
        let e = wb.evaluate_all().map(|_|()).map_err(|e|e.to_string());
        println!("{f}: {e:?} {:?} in {:?}", wb.get_value("S", i as u32+1, 1), t.elapsed());
    }
    let _ = V::Empty;
}
#[test] fn faktorial() { jalan(&[("FAK","=LAMBDA(n,IF(n<=1,1,n*FAK(n-1)))")], &["=FAK(5)","=FAK(10)","=FAK(20)","=FAK(30)","=FAK(33)","=FAK(40)","=FAK(170)"]); }
#[test] fn tak_henti() { jalan(&[("X.TERUS","=LAMBDA(n,X.TERUS(n+1))")], &["=X.TERUS(1)"]); }
#[test] fn saling() { jalan(&[("PING","=LAMBDA(n,PONG(n))"),("PONG","=LAMBDA(n,PING(n))")], &["=PING(1)"]); }
#[test] fn bercabang() { jalan(&[("FIB","=LAMBDA(n,IF(n<2,n,FIB(n-1)+FIB(n-2)))")], &["=FIB(10)","=FIB(15)"]); }
#[test] fn bercabang_tak_henti() { jalan(&[("CAB","=LAMBDA(n,CAB(n+1)+CAB(n+1))")], &["=CAB(1)"]); }

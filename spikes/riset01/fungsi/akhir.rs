use formualizer_common::LiteralValue as V;
use formualizer_eval::engine::named_range::NameScope;
use formualizer_workbook::{CustomFnOptions, Workbook, WorkbookConfig};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
fn buku() -> Workbook { let mut wb = Workbook::new_with_config(WorkbookConfig::interactive()); wb.add_sheet("S").unwrap(); wb }
fn n(wb: &Workbook, r: u32) -> f64 { match wb.get_value("S", r, 1) { Some(V::Number(x)) => x, Some(V::Int(i)) => i as f64, x => { println!("not number {x:?}"); f64::NAN } } }
fn d(n: &str, f: &str, wb: &mut Workbook) { wb.engine_mut().define_caller_relative_name(n, formualizer_parse::parser::parse(f).unwrap(), NameScope::Workbook).unwrap() }
fn ganti(cara: u8) -> Vec<(f64, f64)> {
    let mut wb = buku();
    d("D","=LAMBDA(x,x*2)",&mut wb); d("E","=LAMBDA(x,D(x)+1)",&mut wb);
    wb.set_formula("S",1,1,"=D(5)").unwrap(); wb.set_formula("S",2,1,"=E(5)").unwrap();
    wb.evaluate_all().unwrap();
    (3..7).map(|k| {
        wb.engine_mut().delete_name("D", NameScope::Workbook).unwrap(); d("D",&format!("=LAMBDA(x,x*{k})"),&mut wb);
        for r in 1..=2 { let f = wb.get_formula("S",r,1).unwrap(); if cara>=2 { wb.set_value("S",r,1,V::Empty).unwrap(); } if cara>=1 { wb.set_formula("S",r,1,&f).unwrap(); } }
        wb.evaluate_all().unwrap(); (n(&wb,1), n(&wb,2)) }).collect()
}
#[test] fn ganti_berulang() { for c in 0..3 { println!("mode {c}: {:?} expected 15,20,25,30 / +1", ganti(c)); } }
#[test] fn volatil_tersarang() {
    let mut wb = buku();
    let c = Arc::new(AtomicUsize::new(0)); let m = c.clone();
    wb.register_custom_function("VV", CustomFnOptions{volatile:true,..Default::default()}, Arc::new(move |_: &[V]| Ok(V::Number(m.fetch_add(1, Ordering::SeqCst) as f64)))).unwrap();
    d("LV","=LAMBDA(x,x*0+VV())",&mut wb);
    wb.set_formula("S",1,1,"=LV(1)").unwrap(); wb.set_formula("S",2,1,"=VV()").unwrap(); wb.set_formula("S",3,1,"=LAMBDA(x,x*0+VV())(1)").unwrap();
    for _ in 0..3 { wb.evaluate_all().unwrap(); println!("in name {} direct {} inline {}", n(&wb,1), n(&wb,2), n(&wb,3)); }
}
#[test] fn banyak_argumen() {
    let mut wb = buku();
    wb.register_custom_function("NARG", Default::default(), Arc::new(|a: &[V]| Ok(V::Number(a.len() as f64)))).unwrap();
    for k in [255usize, 256, 1000] { let f = format!("=NARG({})", vec!["1";k].join(",")); println!("{k}: set {:?} eval {:?} {:?}", wb.set_formula("S",1,1,&f).map_err(|e|e.to_string()), wb.evaluate_all().map(|_|()), wb.get_value("S",1,1)); }
}

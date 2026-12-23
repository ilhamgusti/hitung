use formualizer_common::{LiteralValue as V, RangeAddress};
use formualizer_workbook::{*, traits::NamedRangeScope as Sc};
const F:&str="/tmp/rand.xlsx";
fn g(w:&Workbook,s:&str,r:u32,c:u32)->String{format!("{:?}",w.get_value(s,r,c))}
fn live()->Workbook{let mut w=Workbook::from_reader(NativeXlsxAdapter::open_bytes(std::fs::read(F).unwrap()).unwrap(),LoadStrategy::EagerAll,WorkbookConfig::interactive()).unwrap();w.evaluate_all().unwrap();w}
#[test] fn rand(){
 {let mut m=Workbook::new(); m.add_sheet("A").unwrap(); m.add_sheet("B").unwrap(); m.delete_sheet("Sheet1").unwrap();
 for (c,f) in [(2,"=RAND()"),(4,"=C1+1"),(5,"=TODAY()"),(6,"=NOW()"),(7,"=C1")]{m.set_formula("A",1,c,f).unwrap();} m.set_value("A",1,3,{let mut z=Workbook::new();z.set_formula("Sheet1",1,1,"=DATE(2026,12,23)").unwrap();z.evaluate_all().unwrap();z.get_value("Sheet1",1,1).unwrap()}).unwrap(); m.set_formula("B",1,1,"=RAND()").unwrap(); m.evaluate_all().unwrap(); for c in 3..=7{println!("asli c{c} {}",g(&m,"A",1,c));} std::fs::write(F,m.to_xlsx_bytes().unwrap()).unwrap();}
 let mut w=Workbook::new(); w.set_formula("Sheet1",1,1,"=RAND()").unwrap(); w.evaluate_all().unwrap(); println!("wb1 {}",g(&w,"Sheet1",1,1));
 for i in 0..2{w.set_value("Sheet1",5,5,V::Number(i as f64)).unwrap(); w.evaluate_all().unwrap(); println!("wb1 setelah edit {}",g(&w,"Sheet1",1,1));}
 let mut x=Workbook::new(); x.set_formula("Sheet1",1,1,"=RAND()").unwrap(); x.evaluate_all().unwrap(); println!("wb2 {}",g(&x,"Sheet1",1,1));
 let mut l=live(); println!("live A {} B {}",g(&l,"A",1,2),g(&l,"B",1,1));
 for c in 3..=7{println!("live c{c} {}",g(&l,"A",1,c));}
 let mut p=Workbook::open_preserving(std::fs::read(F).unwrap(),XlsxRecalculateOptions::workbook()).unwrap(); p.evaluate_all().unwrap();
 println!("pres A {} B {}",g(&p,"A",1,2),g(&p,"B",1,1)); for c in 3..=7{println!("pres c{c} {}",g(&p,"A",1,c));}
 l.prepare_graph_all().unwrap(); l.delete_sheet("B").unwrap(); l.add_sheet("B").unwrap(); l.set_formula("B",1,1,"=RAND()").unwrap(); l.evaluate_all().unwrap(); println!("live B setelah hapus+undo {}",g(&l,"B",1,1));
}
#[test] fn ujung(){
 let mut w=Workbook::new(); w.add_sheet("R").unwrap(); w.set_formula("R",1,1,"=SUM(Sheet1!$A$2:$B$1048576)").unwrap(); w.set_value("Sheet1",3,1,V::Number(5.0)).unwrap(); w.evaluate_all().unwrap();
 w.engine_mut().insert_rows("Sheet1",1,1).unwrap(); w.evaluate_all().unwrap(); println!("sisip {:?} {}",w.get_formula("R",1,1),g(&w,"R",1,1));
 w.engine_mut().delete_rows("Sheet1",1,1).unwrap(); w.evaluate_all().unwrap(); println!("balik {:?}",w.get_formula("R",1,1));
}
#[test] fn tabel(){
 let mut w=Workbook::new(); let s="Sheet1"; for (r,(a,b)) in [("Nama","Gaji"),("a","x")].iter().enumerate(){w.set_value(s,r as u32+1,1,V::Text(a.to_string())).unwrap();w.set_value(s,r as u32+1,2,V::Text(b.to_string())).unwrap();}
 for r in 2..=4{w.set_value(s,r,2,V::Number(r as f64*10.-10.)).unwrap();}
 w.define_table("Tab",s,(1,1,4,2),vec!["Nama".into(),"Gaji".into()],true,false).unwrap(); w.set_formula(s,1,4,"=SUM(Tab[Gaji])").unwrap(); w.set_formula(s,2,4,"=SUM(Tab[Upah])").unwrap(); w.evaluate_all().unwrap(); println!("Gaji {} Upah {}",g(&w,s,1,4),g(&w,s,2,4));
 w.set_value(s,1,2,V::Text("Upah".into())).unwrap(); w.evaluate_all().unwrap(); println!("setelah ganti kepala: Gaji {} Upah {} meta {:?}",g(&w,s,1,4),g(&w,s,2,4),w.tables());
}
#[test] fn pindah_nama(){
 let mut w=Workbook::new(); let s="Sheet1"; for r in 1..=3{w.set_value(s,r,1,V::Number(r as f64)).unwrap();} w.define_named_range("TOTAL",&RangeAddress::new(s,1,1,3,1).unwrap(),Sc::Workbook).unwrap(); w.set_formula(s,1,3,"=SUM(TOTAL)").unwrap(); w.evaluate_all().unwrap(); println!("sebelum {}",g(&w,s,1,3));
 for r in 1..=3{w.set_value(s,r,5,V::Number(r as f64)).unwrap(); w.set_value(s,r,1,V::Empty).unwrap();} w.evaluate_all().unwrap(); println!("isi dipindah, nama tetap: {}",g(&w,s,1,3));
}

#[test] fn benih(){
 let mut w=Workbook::new(); w.set_formula("Sheet1",1,1,"=RAND()").unwrap(); w.set_workbook_seed(11); w.evaluate_all().unwrap(); println!("seed 11 {}",g(&w,"Sheet1",1,1)); w.set_workbook_seed(12); w.evaluate_all().unwrap(); println!("seed 12 {}",g(&w,"Sheet1",1,1));
 let mut w=Workbook::new(); w.set_volatile_level(formualizer_eval::traits::VolatileLevel::OnRecalc); w.set_formula("Sheet1",1,1,"=RAND()").unwrap(); for _ in 0..2{w.evaluate_all().unwrap(); println!("OnRecalc {}",g(&w,"Sheet1",1,1));}
}

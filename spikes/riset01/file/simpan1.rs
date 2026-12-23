use formualizer_common::LiteralValue as V;
use formualizer_workbook::*;
fn baca(n:&str)->Vec<u8>{std::fs::read(format!("contoh/in/{n}")).unwrap()}
fn biasa(n:&str)->Result<Workbook,IoError>{Workbook::from_reader(NativeXlsxAdapter::open_bytes(baca(n))?,LoadStrategy::EagerAll,WorkbookConfig::interactive())}
fn dump(l:&str,wb:&Workbook,s:&str,r:u32,c:u32){println!("{l} r{r}c{c}: v={:?} f={:?}",wb.get_value(s,r,c),wb.get_formula(s,r,c));}
#[test] fn muat_biasa(){
 let mut wb=biasa("basic.xlsx").unwrap();
 println!("== sebelum evaluate"); for c in 1..=8{dump("pre",&wb,"Data",1,c)} dump("pre",&wb,"Data",5,1); dump("pre",&wb,"Data",5,2);
 println!("names {:?} diag {:?}",wb.sheet_names(),wb.name_import_diagnostics());
 println!("{:?}",wb.evaluate_all().map(|r|r.computed_vertices));
 for c in 1..=8{dump("post",&wb,"Data",1,c)} for r in 2..=5{dump("post",&wb,"Data",r,2)} dump("post",&wb,"It's Ok",1,1);
}
#[test] fn legacy(){ let mut wb=biasa("legacy.xlsx").unwrap(); wb.evaluate_all().unwrap(); for r in 1..=3{for c in 3..=10{dump("leg",&wb,"S",r,c)}}
 let b=wb.to_xlsx_bytes().unwrap(); std::fs::write("contoh/out/legacy_rebuild.xlsx",&b).unwrap();
 let mut w2=Workbook::from_reader(NativeXlsxAdapter::open_bytes(b).unwrap(),LoadStrategy::EagerAll,WorkbookConfig::interactive()).unwrap(); w2.evaluate_all().unwrap();
 for r in 1..=3{for c in 3..=10{dump("ulang",&w2,"S",r,c)}}
 let mut p=Workbook::open_preserving(baca("legacy.xlsx"),XlsxRecalculateOptions::workbook()).unwrap(); p.evaluate_all().unwrap(); for c in 3..=10{dump("pres",&p,"S",1,c)}
}
#[test] fn t1904(){ let mut wb=biasa("d1904.xlsx").unwrap(); wb.evaluate_all().unwrap(); for c in 3..=6{dump("1904",&wb,"Data",1,c)} }
#[test] fn preserve(){
 for (n,o) in [("strict",XlsxRecalculateOptions::default()),("workbook",XlsxRecalculateOptions::workbook())]{
  for f in ["basic.xlsx","bersih.xlsx","fitur.xlsx","luar.xlsx","d1904.xlsx","jarang.xlsx","bom.xlsx","rusak1.xlsx","rusak2.xlsx","rusak3.xlsx","rusak4.xlsx","ole.xlsx"]{
   let t=std::time::Instant::now();
   match Workbook::open_preserving(baca(f),o.clone()){Err(e)=>println!("{n} {f}: ERR open {e} {:?}",t.elapsed()),Ok(mut wb)=>{let s0=wb.preservation_status().state;let e=wb.evaluate_all().map(|r|r.computed_vertices).map_err(|e|e.to_string());let r=wb.to_preserved_xlsx_bytes();
     println!("{n} {f}: {s0:?} eval={e:?} {:?} save={}",wb.preservation_status().state,match r{Ok(r)=>format!("ok caches={} same={} cov={:?} unk={:?} ext={}",r.cache_cells_changed,r.bytes==baca(f),r.coverage,r.summary.unknown_functions,r.external_links_used),Err(e)=>e.to_string()});}}
  }}
 for f in ["luar.xlsx","jarang.xlsx","bom.xlsx","rusak1.xlsx","rusak2.xlsx","rusak3.xlsx","rusak4.xlsx","ole.xlsx"]{let t=std::time::Instant::now(); match biasa(f){Err(e)=>println!("biasa {f}: ERR {e} {:?}",t.elapsed()),Ok(mut wb)=>{let _=wb.evaluate_all();println!("biasa {f}: ok dims={:?} A1={:?} B1={:?} fA1={:?} {:?}",wb.sheet_dimensions("S"),wb.get_value("S",1,1),wb.get_value("S",1,2),wb.get_formula("S",1,1),t.elapsed())}}}
}
#[test] fn preserve_edit(){
 let src=baca("bersih.xlsx");
 let mut wb=Workbook::open_preserving(src.clone(),XlsxRecalculateOptions::workbook()).unwrap();
 let st=|wb:&Workbook,l:&str|{let s=wb.preservation_status();println!("[{l}] {:?} edits={} blocked={:?}",s.state,s.edits,s.save_blocked_by)};
 st(&wb,"open"); wb.set_value("Data",1,1,V::Number(7.0)).unwrap(); st(&wb,"edit"); wb.evaluate_all().unwrap(); st(&wb,"eval");
 dump("p",&wb,"Data",1,2);dump("p",&wb,"Data",1,3);dump("p",&wb,"Data",5,1);
 std::fs::write("contoh/out/p_a1.xlsx",wb.to_preserved_xlsx_bytes().unwrap().bytes).unwrap();
 println!("set_formula: {:?}",wb.set_formula("Data",1,9,"=1+1").map_err(|e|e.to_string())); st(&wb,"setelah set_formula ditolak");
 println!("undo: {:?}",wb.undo().map_err(|e|e.to_string()));
 println!("revert: {:?}",wb.revert_preserving_cell("Data",1,1).map_err(|e|e.to_string())); wb.evaluate_all().unwrap(); st(&wb,"revert+eval"); dump("p",&wb,"Data",1,2);
 let mut a=wb.to_preserved_xlsx_bytes().unwrap(); println!("revert: caches={} same_as_src={}",a.cache_cells_changed,a.bytes==src);
 let d=chrono_date();
 let mut e=|l:&str,r:u32,c:u32,v:V|{println!("edit {l}: {:?}",wb.set_value("Data",r,c,v).map_err(|e|e.to_string()))};
 e("formula->nilai B1",1,2,V::Number(5.0)); e("date C1",1,3,d); e("teks E1",1,5,V::Text(" spasi ".into())); e("clear G1",1,7,V::Empty); e("shared master B2",2,2,V::Number(1.0)); e("shared child B3",3,2,V::Number(1.0)); e("error",1,9,V::Error(formualizer_common::ExcelError::new(formualizer_common::ExcelErrorKind::Na))); e("baru J9",9,10,V::Text("=teks".into())); e("angka ke E sel tanggal D1",1,4,V::Number(3.0));
 wb.evaluate_all().unwrap(); println!("{:?}",wb.preserving_edits()); a=wb.to_preserved_xlsx_bytes().unwrap(); std::fs::write("contoh/out/p_banyak.xlsx",&a.bytes).unwrap();
 wb.engine_mut(); st(&wb,"engine_mut"); println!("{:?}",wb.revert_preserving_cell("Data",1,1).map_err(|e|e.to_string()));
}
fn chrono_date()->V{ let mut w=Workbook::new(); w.set_formula("Sheet1",1,1,"=DATE(2027,1,2)").unwrap(); w.evaluate_all().unwrap(); w.get_value("Sheet1",1,1).unwrap() }

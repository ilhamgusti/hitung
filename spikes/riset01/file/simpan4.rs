use formualizer_common::{LiteralValue as V,DateSystem};
use formualizer_workbook::*;
fn baca(n:&str)->Vec<u8>{std::fs::read(format!("contoh/in/{n}")).unwrap()}
#[test] fn sisa(){
 let mut o=XlsxRecalculateOptions::workbook(); o.legacy_formulas=LegacyFormulaEvidence::Always;
 let e=|r,c,x|XlsxCellEdit{sheet:"Data".into(),row:r,col:c,content:x};
 // all-or-none + fitur specials: merged child H2, table header B1, merged top-left G1, _x000D_ text
 for (l,x) in [("header tabel",e(1,2,XlsxCellContent::Text("X".into()))),("anak merge",e(2,8,XlsxCellContent::Number(1.0))),("induk merge",e(1,7,XlsxCellContent::Number(1.0))),("escape",e(9,1,XlsxCellContent::Text("_x000D_".into()))),("nan",e(9,1,XlsxCellContent::Number(f64::NAN))),("rumus",e(9,1,XlsxCellContent::Formula("=1".into()))),("sel yg dibaca",e(2,2,XlsxCellContent::Number(99.0)))]{
  let mut w=Workbook::open_preserving(baca("fitur.xlsx"),o.clone()).unwrap(); let r=w.apply_preserving_edits(&[x]).map_err(|e|e.to_string()); println!("{l}: {r:?}"); if r.is_ok(){w.evaluate_all().unwrap(); println!("   E3={:?} R!A1={:?} R!A2={:?}",w.get_value("Data",3,5),w.get_value("Ringkasan",1,1),w.get_value("Ringkasan",2,1));}}
 let mut w=Workbook::new(); w.set_formula("Sheet1",1,1,"=DATE(2026,12,23)").unwrap(); w.evaluate_all().unwrap(); let d=w.get_value("Sheet1",1,1).unwrap(); println!("serial1900 {:?} serial1904 {:?}",d.as_serial_number_for(DateSystem::Excel1900),d.as_serial_number_for(DateSystem::Excel1904));
 let mut w=Workbook::open_preserving(baca("tanpachain.xlsx"),o.clone()).unwrap(); w.evaluate_all().unwrap(); println!("always C1 {:?}",w.get_value("S",1,3));
 // require_complete with unknown function
 let mut o2=o.clone(); o2.require_complete=true; let mut w=Workbook::open_preserving(baca("basic.xlsx"),o2).unwrap(); println!("complete: {:?} {:?}",w.evaluate_all().map(|_|()).map_err(|e|e.to_string()),w.to_preserved_xlsx_bytes().map(|r|r.cache_cells_changed).map_err(|e|e.to_string()));
 println!("err semu {:?}",{let mut w=Workbook::new();w.set_value("Sheet1",1,1,V::Number(1.0)).unwrap();w.to_preserved_xlsx_bytes().map(|_|()).map_err(|e|e.to_string())});
}

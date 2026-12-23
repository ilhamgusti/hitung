use formualizer_common::LiteralValue as V;
use formualizer_workbook::*;
use std::time::Instant;
fn baca(n:&str)->Vec<u8>{std::fs::read(format!("contoh/in/{n}")).unwrap()}
fn buka(b:Vec<u8>)->Workbook{let mut w=Workbook::from_reader(NativeXlsxAdapter::open_bytes(b).unwrap(),LoadStrategy::EagerAll,WorkbookConfig::interactive()).unwrap();w.evaluate_all().unwrap();w}
fn hms(h:u32,m:u32,s:u32)->V{let mut w=Workbook::new();w.set_formula("Sheet1",1,1,&format!("=TIME({h},{m},{s})")).unwrap();w.evaluate_all().unwrap();w.get_value("Sheet1",1,1).unwrap()}
#[test] fn rebuild_kelas(){
 let mut w=Workbook::new(); let s="Sheet1";
 for (i,v) in [1.0,2.0,3.0].iter().enumerate(){w.set_value(s,i as u32+1,1,V::Number(*v)).unwrap();}
 let f=["=SEQUENCE(3)","=SUM(A1:A3*A1:A3)","=LET(x,A1,x+1)","=LAMBDA(a,a*2)(A1)","=XLOOKUP(2,A1:A3,A1:A3)","=FILTER(A1:A3,A1:A3>1)","=IFS(A1=1,\"x\")","=TEXTJOIN(\",\",TRUE,A1:A3)","=STDEV.S(A1:A3)","=DATE(2026,12,23)","=TODAY()","=TIME(12,0,0)","=1/0","=\" a \"","=\"00123\"","=TRUE","=C1#","=SORT(A1:A3,1,-1)","='It''s Ok'!A1","=NOW()","=D1&\"\"","=A1:A3","=SUM(C1#)","=BYROW(A1:A3,LAMBDA(r,SUM(r)))","={1,2,3}"];
 w.add_sheet("It's Ok").unwrap(); w.set_value("It's Ok",1,1,V::Text(" spasi ".into())).unwrap();
 for (i,x) in f.iter().enumerate(){ let c=3+i as u32*2; if let Err(e)=w.set_formula(s,1,c,x){println!("set {x}: {e}")}}
 println!("time type {:?}",hms(12,0,0));
 w.evaluate_all().unwrap(); let b=w.to_xlsx_bytes().unwrap(); std::fs::write("contoh/out/kelas.xlsx",&b).unwrap(); let r=buka(b);
 for (i,x) in f.iter().enumerate(){let c=3+i as u32*2; let a=(w.get_value(s,1,c),w.get_value(s,2,c));let z=(r.get_value(s,1,c),r.get_value(s,2,c)); println!("{} {x}\n   asal {:?} {:?}\n   ulang {:?} {:?}",if a==z&&w.get_formula(s,1,c)==r.get_formula(s,1,c){"OK  "}else{"BEDA"},w.get_formula(s,1,c),a,r.get_formula(s,1,c),z);}
}
#[test] fn selisih(){
 // reopen original at save, apply diff
 for f in ["fitur.xlsx","bersih.xlsx"]{ let src:std::sync::Arc<[u8]>=baca(f).into(); let t=Instant::now();
 let mut w=Workbook::open_preserving(src.clone(),XlsxRecalculateOptions::workbook()).unwrap();
 w.apply_preserving_edits(&[XlsxCellEdit{sheet:"Data".into(),row:2,col:if f=="fitur.xlsx"{2}else{1},content:XlsxCellContent::Number(55.0)}]).unwrap(); w.evaluate_all().unwrap(); let r=w.to_preserved_xlsx_bytes().unwrap(); println!("{f} {:?} parts={} caches={}",t.elapsed(),r.worksheet_parts_changed,r.cache_cells_changed); std::fs::write(format!("contoh/out/s_{f}"),r.bytes).unwrap();}
}
#[test] fn bukti_legacy(){
 for f in ["tanpachain.xlsx"]{ for (n,l) in [("chain",LegacyFormulaEvidence::CalcChain),("always",LegacyFormulaEvidence::Always)]{ let mut o=XlsxRecalculateOptions::workbook(); o.legacy_formulas=l; match Workbook::open_preserving(baca(f),o){Ok(mut w)=>{w.evaluate_all().unwrap(); println!("{f} {n} C1={:?}",w.get_value("S",1,3));},Err(e)=>println!("{f} {n} {e}")}} println!("{f} from_reader C1={:?}",buka(baca(f)).get_value("S",1,3)); }
}
#[test] fn preserve_error_mesin(){
 for f in ["sirkular.xlsx","banyak_kolom.xlsx","presisi.xlsx"]{ match Workbook::open_preserving(baca(f),XlsxRecalculateOptions::workbook()){Err(e)=>println!("{f} open {e}"),Ok(mut w)=>{println!("{f} eval {:?}",w.evaluate_all().map(|r|r.cycle_errors).map_err(|e|e.to_string())); println!("{f} save {:?} v={:?}",w.to_preserved_xlsx_bytes().map(|r|r.cache_cells_changed).map_err(|e|e.to_string()),w.get_value("S",1,1));}} let w=buka(baca(f)); println!("{f} biasa {:?}",w.get_value("S",1,1)); }
}
#[test] fn jarang(){ let w=buka(baca("jarang2.xlsx")); println!("dims {:?}",w.sheet_dimensions("S")); let t=Instant::now(); let n=w.to_xlsx_bytes().unwrap().len(); println!("rebuild 200000x100, 2 sel: {:?} {n} byte",t.elapsed()); }
#[test] fn csv(){
 use formualizer_workbook::backends::csv::*;
 let inp="id,kode,tgl,panjang,rumus,desimal,bool,exp,plus,spasi\n1,00123,2026-12-23,12345678901234567890,=1+1,\"1.234,56\",TRUE,1E5,+62812, x \n2,0,23/12/2026,1234567890123456,-5+3,1.10,false,3E10,@cmd,\"a\"\"b\"\n";
 for (n,ti) in [("off",CsvTypeInference::Off),("basic",CsvTypeInference::Basic),("dates",CsvTypeInference::BasicWithDates)]{ let a=CsvAdapter::open_bytes_with_options(inp.as_bytes().to_vec(),CsvReadOptions{type_inference:ti,..Default::default()}).unwrap(); let mut w=Workbook::from_reader(a,LoadStrategy::EagerAll,WorkbookConfig::interactive()).unwrap(); w.evaluate_all().unwrap(); for r in 2..=3{ println!("{n} r{r}: {:?}",(1..=10).map(|c|w.get_value("Sheet1",r,c).unwrap()).collect::<Vec<_>>());} println!("rumus? {:?}",w.get_formula("Sheet1",2,5));
  let addr=RangeAddress::new("Sheet1".to_string(),1,1,3,10).unwrap(); println!("{}",String::from_utf8(write_workbook_range_to_bytes(&w,&addr,CsvWriteOptions::default()).unwrap()).unwrap()); }
 for (n,b) in [("bom",b"\xEF\xBB\xBFa,b\n1,2\n".to_vec()),("latin1",b"caf\xE9,1\n".to_vec()),("utf16",b"\xFF\xFEa\0,\0b\0\n\0".to_vec()),("titikkoma",b"a;b\n1;2\n".to_vec()),("kosong",vec![]),("cr",b"a,b\r1,2\r".to_vec()),("barisksong",b"a\n\nb\n".to_vec()),("kutip",b"a,\"b\nc".to_vec())]{ match CsvAdapter::open_bytes_with_options(b,CsvReadOptions::default()){Err(e)=>println!("{n}: ERR {e}"),Ok(mut a)=>{let d=a.read_sheet("Sheet1").unwrap();println!("{n}: {:?} {:?}",d.dimensions,d.cells.iter().map(|(k,v)|(*k,v.value.clone())).collect::<Vec<_>>())}} }
}

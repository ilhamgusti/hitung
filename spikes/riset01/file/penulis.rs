//! Prototype of Hitung's own rebuild writer. Throwaway.
use formualizer_common::{DateSystem, LiteralValue as V, datetime_to_serial_for, time_to_fraction, duration_to_days_fraction};
use formualizer_eval::engine::named_range::{NameScope, NamedDefinition};
use formualizer_parse::parser::{ASTNode, ASTNodeType as T, ReferenceType as R, UnaryOperator, parse};
use formualizer_workbook::*;
use std::collections::BTreeSet;
use std::fmt::Write;
const FUT:&[&str]=&["IFS","TEXTJOIN","STDEV.S","LET","LAMBDA","XLOOKUP","SEQUENCE","BYROW","SINGLE","ANCHORARRAY","CONCAT","UNIQUE"];
const XLWS:&[&str]=&["FILTER","SORT"];
fn base(n:&str)->String{let mut u=n.to_uppercase();for p in ["_XLFN.","_XLWS."]{if let Some(r)=u.strip_prefix(p){u=r.into()}}u}
fn node(t:T)->ASTNode{ASTNode::new(t,None)}
fn nama(s:String)->ASTNode{node(T::Reference{original:s.clone(),reference:R::NamedRange(s)})}
fn strip(s:&str)->String{if s.len()>6&&s[..6].eq_ignore_ascii_case("_xlpm."){s[6..].into()}else{s.into()}}
/// File form of an AST. `lokal` = LET/LAMBDA parameters in scope.
fn berkas(a:&ASTNode,lokal:&mut Vec<String>,da:bool)->ASTNode{ let t=match &a.node_type{
  T::Literal(V::Boolean(b))=>return nama(if *b{"TRUE"}else{"FALSE"}.into()),
  T::Reference{reference:R::NamedRange(n),..}=>{let s=strip(n);return nama(if lokal.iter().any(|l|l.eq_ignore_ascii_case(&s)){format!("_xlpm.{s}")}else{n.clone()})}
  T::UnaryOp{op:UnaryOperator::ImplicitIntersection,expr}=>{let e=berkas(expr,lokal,da);return if da{node(T::Function{name:"_xlfn.SINGLE".into(),args:vec![e]})}else{e}}
  T::UnaryOp{op,expr} if op.as_str()=="#"=>return node(T::Function{name:"_xlfn.ANCHORARRAY".into(),args:vec![berkas(expr,lokal,da)]}),
  T::UnaryOp{op,expr}=>T::UnaryOp{op:*op,expr:Box::new(berkas(expr,lokal,da))},
  T::BinaryOp{op,left,right}=>T::BinaryOp{op:*op,left:Box::new(berkas(left,lokal,da)),right:Box::new(berkas(right,lokal,da))},
  T::Call{callee,args}=>T::Call{callee:Box::new(berkas(callee,lokal,da)),args:args.iter().map(|x|berkas(x,lokal,da)).collect()},
  T::Array(r)=>T::Array(r.iter().map(|r|r.iter().map(|x|berkas(x,lokal,da)).collect()).collect()),
  T::Function{name,args}=>{let b=base(name);let n0=lokal.len();
    let mut out=vec![]; let l=args.len();
    for (i,x) in args.iter().enumerate(){
      let par=(b=="LET"&&i%2==0&&i+1<l)||(b=="LAMBDA"&&i+1<l);
      if par{ if let T::Reference{reference:R::NamedRange(n),..}=&x.node_type{lokal.push(strip(n));} out.push(berkas(x,lokal,da)); }
      else if b=="LET"&&i%2==1&&i+1<l{ let last=lokal.pop(); let e=berkas(x,lokal,da); lokal.extend(last); out.push(e);} else {out.push(berkas(x,lokal,da));}
    }
    lokal.truncate(n0);
    let n=if XLWS.contains(&&*b){format!("_xlfn._xlws.{b}")}else if FUT.contains(&&*b){format!("_xlfn.{b}")}else{b}; T::Function{name:n,args:out}}
  o=>o.clone()}; node(t)}
/// pretty_print uppercases names; restore the prefixes outside quotes.
fn cetak(a:&ASTNode)->String{let s=formualizer_parse::pretty::pretty_print(a);let mut o=String::new();let mut i=0;let mut q=None;while i<s.len(){let c=s[i..].chars().next().unwrap();if let Some(k)=q{if c==k{q=None}}else if c=='"'||c=='\''{q=Some(c)}else{let mut hit=false;for p in ["_XLFN.","_XLWS."]{if s[i..].starts_with(p){o.push_str(&p.to_lowercase());i+=6;hit=true;break}}if hit{continue}}o.push(c);i+=c.len_utf8()}o}
/// Argument positions that take a whole range in a legacy formula.
fn posisi_range(b:&str,i:usize)->bool{match b{"SUM"|"COUNT"|"COUNTA"|"AVERAGE"|"MIN"|"MAX"|"PRODUCT"|"AND"|"OR"|"STDEV.S"|"SUBTOTAL"|"CONCAT"=>true,"TEXTJOIN"=>i>=2,"VLOOKUP"|"HLOOKUP"|"MATCH"=>i==1,"SUMIF"|"AVERAGEIF"=>i==0||i==2,"COUNTIF"=>i==0,"COUNTIFS"=>i%2==0,"SUMIFS"|"AVERAGEIFS"=>i==0||i%2==1,"INDEX"|"ROWS"|"COLUMNS"=>i==0,_=>false}}
/// True when plain `<f>` would not mean the same thing (needs cm=1).
fn perlu_da(a:&ASTNode,range_ok:bool,satu:&dyn Fn(&str)->bool)->bool{match &a.node_type{
  T::Literal(V::Array(_))|T::Array(_)=>!range_ok, T::Literal(_)|T::Omitted=>false,
  T::Reference{reference,..}=>match reference{R::Cell{..}=>false,R::NamedRange(n)=>!range_ok&&!satu(n),R::External(_)=>false,_=>!range_ok},
  // `@x` in a scalar position is what a plain formula does already.
  T::UnaryOp{op:UnaryOperator::ImplicitIntersection,expr}=>range_ok||!matches!(expr.node_type,T::Reference{..}),
  T::UnaryOp{op,..} if op.as_str()=="#"=>true,
  T::UnaryOp{expr,..}=>perlu_da(expr,false,satu),
  T::BinaryOp{left,right,..}=>perlu_da(left,false,satu)||perlu_da(right,false,satu),
  T::Function{name,args}=>{let b=base(name); if !posisi_range(&b,0)&&!posisi_range(&b,1)&&!posisi_range(&b,2)&&(FUT.contains(&&*b)&&!matches!(&*b,"IFS")||XLWS.contains(&&*b)||matches!(&*b,"INDEX"|"OFFSET"|"INDIRECT")){return true} args.iter().enumerate().any(|(i,x)|perlu_da(x,posisi_range(&b,i),satu))}
  T::Call{..}=>true}}
fn esc(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\r',"&#13;")}
fn kol(mut n:u32)->String{let mut s=String::new();while n>0{s.insert(0,(b'A'+((n-1)%26) as u8) as char);n=(n-1)/26}s}
fn isi(v:&V,d:DateSystem)->(&'static str,String,u32){match v{ // (t, v, style)
  V::Int(i)=>("",i.to_string(),0),V::Number(n)=>("",n.to_string(),0),V::Boolean(b)=>("b",(*b as u8).to_string(),0),V::Text(t)=>("str",esc(t),0),V::Error(e)=>("e",e.kind.to_string(),0),
  V::Date(x)=>("",datetime_to_serial_for(d,&x.and_hms_opt(0,0,0).unwrap()).to_string(),1),V::DateTime(x)=>("",datetime_to_serial_for(d,x).to_string(),2),V::Time(t)=>("",time_to_fraction(t).to_string(),3),V::Duration(x)=>("",duration_to_days_fraction(x).to_string(),4),_=>("",String::new(),0)}}
/// Populated cells without walking the used rectangle.
pub fn terisi(w:&Workbook,s:&str)->BTreeSet<(u32,u32)>{let mut o=BTreeSet::new();let Some(a)=w.engine().sheet_store().sheets.iter().find(|x|&*x.name==s) else{return o};
 for c in &a.columns{for (i,ch) in c.chunks.iter().enumerate().chain(c.sparse_chunks.iter().map(|(i,c)|(*i,c))){let st=a.chunk_starts.get(i).copied().unwrap_or(i*a.chunk_rows);
  for (k,t) in ch.type_tag.values().iter().enumerate(){if *t!=0{o.insert(((st+k+1) as u32,c.index+1));}} for (k,_) in ch.overlay.iter(){o.insert(((st+k+1) as u32,c.index+1));} for (k,_) in ch.computed_overlay.iter(){o.insert(((st+k+1) as u32,c.index+1));}}}o}
const M:&str="http://schemas.openxmlformats.org/spreadsheetml/2006/main"; const O:&str="http://schemas.openxmlformats.org/officeDocument/2006/relationships"; const P:&str="http://schemas.openxmlformats.org/package/2006/relationships";
fn zip(parts:&[(String,String)])->Vec<u8>{fn crc(b:&[u8])->u32{let mut c=!0u32;for x in b{c^=*x as u32;for _ in 0..8{c=if c&1==1{0xEDB88320^(c>>1)}else{c>>1}}}!c}
 let(mut o,mut cd)=(vec![],vec![]);for (n,d) in parts{let off=o.len() as u32;let mut h=vec![];h.extend(20u16.to_le_bytes());h.extend([0u8;4]);h.extend(0u16.to_le_bytes());h.extend(0x21u16.to_le_bytes());h.extend(crc(d.as_bytes()).to_le_bytes());h.extend((d.len() as u32).to_le_bytes());h.extend((d.len() as u32).to_le_bytes());h.extend((n.len() as u16).to_le_bytes());h.extend(0u16.to_le_bytes());
 o.extend(b"PK\x03\x04");o.extend(&h);o.extend(n.as_bytes());o.extend(d.as_bytes());cd.extend(b"PK\x01\x02");cd.extend(20u16.to_le_bytes());cd.extend(&h);cd.extend([0u8;10]);cd.extend(off.to_le_bytes());cd.extend(n.as_bytes());}
 let s=o.len() as u32;o.extend(&cd);o.extend(b"PK\x05\x06\0\0\0\0");o.extend((parts.len() as u16).to_le_bytes());o.extend((parts.len() as u16).to_le_bytes());o.extend((cd.len() as u32).to_le_bytes());o.extend(s.to_le_bytes());o.extend([0,0]);o}
pub fn tulis(w:&Workbook)->Vec<u8>{let d=w.engine().config.date_system;let sh=w.sheet_names();let snap=w.engine().named_ranges_snapshot();
 let satu=|n:&str|snap.iter().any(|x|x.name.eq_ignore_ascii_case(n)&&matches!(x.definition,NamedDefinition::Cell(_)|NamedDefinition::Literal(_)));
 let mut parts=vec![];let(mut ct,mut rel,mut ss)=(String::new(),String::new(),String::new());
 for (i,s) in sh.iter().enumerate(){let i=i+1;let hid:BTreeSet<u32>=w.engine().hidden_rows(s,None).into_iter().collect();
  let sel=terisi(w,s);let mut rows:std::collections::BTreeMap<u32,String>=hid.iter().map(|r|(*r,String::new())).collect();
  for (r,c) in sel{let v=w.get_value(s,r,c);let f=w.get_formula(s,r,c);let o=rows.entry(r).or_default();let a=format!("{}{r}",kol(c));
   if v.is_none()&&f.is_none(){continue}
   let(t,x,st)=v.as_ref().map(|v|isi(v,d)).unwrap_or(("",String::new(),0));let st=if st>0{format!(" s=\"{st}\"")}else{String::new()};let sp=if x.starts_with(' ')||x.ends_with(' '){" xml:space=\"preserve\""}else{""};
   let ta=if t.is_empty(){String::new()}else{format!(" t=\"{t}\"")};
   if let Some(f)=f{let ast=parse(if f.starts_with('='){f.clone()}else{format!("={f}")}.as_str()).unwrap();let spill=w.engine().cell_has_spill_projection(s,r,c);let da=spill||perlu_da(&ast,false,&satu);let txt=esc(&cetak(&berkas(&ast,&mut vec![],da)));
    if da{ // extent: walk right/down over cells owned by a spill and holding no formula
     let own=|r,c|w.engine().cell_has_spill_projection(s,r,c)&&w.get_formula(s,r,c).is_none();let(mut r2,mut c2)=(r,c);if spill{while own(r2+1,c){r2+=1}while own(r,c2+1){c2+=1}}
     let _=write!(o,"<c r=\"{a}\"{st}{ta} cm=\"1\"><f t=\"array\" ref=\"{a}{}\">{txt}</f><v{sp}>{x}</v></c>",if (r2,c2)==(r,c){String::new()}else{format!(":{}{r2}",kol(c2))});
    }else{let _=write!(o,"<c r=\"{a}\"{st}{ta}><f>{txt}</f><v{sp}>{x}</v></c>");}}
   else if t=="str"&&!w.engine().cell_has_spill_projection(s,r,c){let _=write!(o,"<c r=\"{a}\" t=\"inlineStr\"><is><t{sp}>{x}</t></is></c>");}
   else if !x.is_empty(){let _=write!(o,"<c r=\"{a}\"{st}{ta}><v{sp}>{x}</v></c>");}}
  let mut x=format!("<worksheet xmlns=\"{M}\"><sheetData>");for (r,b) in rows{let _=write!(x,"<row r=\"{r}\"{}>{b}</row>",if hid.contains(&r){" hidden=\"1\""}else{""});}x+="</sheetData></worksheet>";
  parts.push((format!("xl/worksheets/sheet{i}.xml"),x));let _=write!(ct,"<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>");let _=write!(rel,"<Relationship Id=\"rId{i}\" Type=\"{O}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>");let _=write!(ss,"<sheet name=\"{}\" sheetId=\"{i}\" r:id=\"rId{i}\"/>",esc(s));}
 let mut nm=String::new();for n in &snap{let ab=|c:formualizer_eval::reference::CellRef|format!("${}${}",kol(c.coord.col()+1),c.coord.row()+1);let q=|c:formualizer_eval::reference::CellRef|format!("'{}'!",w.engine().sheet_name(c.sheet_id).replace('\'',"''"));
  let t=match &n.definition{NamedDefinition::Cell(c)=>format!("{}{}",q(*c),ab(*c)),NamedDefinition::Range(r)=>format!("{}{}:{}",q(r.start),ab(r.start),ab(r.end)),NamedDefinition::Formula{ast,..}=>cetak(&berkas(ast,&mut vec![],true)),NamedDefinition::Literal(v)=>cetak(&berkas(&node(T::Literal(v.clone())),&mut vec![],true))};
  let l=match n.scope{NameScope::Workbook=>String::new(),NameScope::Sheet(id)=>format!(" localSheetId=\"{}\"",sh.iter().position(|s|s==w.engine().sheet_name(id)).unwrap())};let _=write!(nm,"<definedName name=\"{}\"{l}>{}</definedName>",esc(&n.name),esc(&t));}
 if !nm.is_empty(){nm=format!("<definedNames>{nm}</definedNames>")}
 let k=|a:&str,b:&str|format!("<Override PartName=\"/xl/{a}\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.{b}+xml\"/>");
 let mut all=vec![("[Content_Types].xml".into(),format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{}{}{}{ct}</Types>",k("workbook.xml","sheet.main"),k("styles.xml","styles"),k("metadata.xml","sheetMetadata"))),
 ("_rels/.rels".into(),format!("<Relationships xmlns=\"{P}\"><Relationship Id=\"rId1\" Type=\"{O}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
 ("xl/workbook.xml".into(),format!("<workbook xmlns=\"{M}\" xmlns:r=\"{O}\">{}<sheets>{ss}</sheets>{nm}<calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>",if d==DateSystem::Excel1904{"<workbookPr date1904=\"1\"/>"}else{""})),
 ("xl/_rels/workbook.xml.rels".into(),format!("<Relationships xmlns=\"{P}\">{rel}<Relationship Id=\"rIdS\" Type=\"{O}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rIdM\" Type=\"{O}/sheetMetadata\" Target=\"metadata.xml\"/></Relationships>")),
 ("xl/styles.xml".into(),format!("<styleSheet xmlns=\"{M}\"><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"5\">{}</cellXfs></styleSheet>",[0,14,22,21,46].map(|n|format!("<xf numFmtId=\"{n}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>")).concat())),
 ("xl/metadata.xml".into(),format!("<metadata xmlns=\"{M}\" xmlns:xda=\"http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray\"><metadataTypes count=\"1\"><metadataType name=\"XLDAPR\" minSupportedVersion=\"120000\" copy=\"1\" pasteAll=\"1\" pasteValues=\"1\" merge=\"1\" splitFirst=\"1\" rowColShift=\"1\" clearFormats=\"1\" clearComments=\"1\" assign=\"1\" coerce=\"1\" cellMeta=\"1\"/></metadataTypes><futureMetadata name=\"XLDAPR\" count=\"1\"><bk><extLst><ext uri=\"{{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}}\"><xda:dynamicArrayProperties fDynamic=\"1\" fCollapsed=\"0\"/></ext></extLst></bk></futureMetadata><cellMetadata count=\"1\"><bk><rc t=\"1\" v=\"0\"/></bk></cellMetadata></metadata>"))];
 all.extend(parts);zip(&all)}
fn buka(b:Vec<u8>)->Workbook{let mut w=Workbook::from_reader(NativeXlsxAdapter::open_bytes(b).unwrap(),LoadStrategy::EagerAll,WorkbookConfig::interactive()).unwrap();w.evaluate_all().unwrap();w}
fn sama(a:&Workbook,b:&Workbook)->usize{let mut n=0;for s in a.sheet_names(){let(r0,c0)=a.sheet_dimensions(&s).unwrap_or((0,0));for r in 1..=r0{for c in 1..=c0{
  let nf=|w:&Workbook|w.get_formula(&s,r,c).map(|f|cetak(&berkas(&parse(&f).unwrap(),&mut vec![],true)));
  let(x,y)=((a.get_value(&s,r,c),nf(a)),(b.get_value(&s,r,c),nf(b)));if x!=y&&!format!("{:?}",x.1).contains("NOW"){n+=1;println!("BEDA {s} r{r}c{c}\n  {x:?}\n  {y:?}")}}}}n}
#[test] fn kelas(){let mut w=Workbook::new();let s="Sheet1";for (i,v) in [1.0,2.0,3.0].iter().enumerate(){w.set_value(s,i as u32+1,1,V::Number(*v)).unwrap();}
 let f=["=SEQUENCE(3)","=SUM(A1:A3*A1:A3)","=LET(x,A1,x+1)","=LAMBDA(a,a*2)(A1)","=XLOOKUP(2,A1:A3,A1:A3)","=FILTER(A1:A3,A1:A3>1)","=IFS(A1=1,\"x\")","=TEXTJOIN(\",\",TRUE,A1:A3)","=STDEV.S(A1:A3)","=DATE(2026,12,23)","=TODAY()","=TIME(12,0,0)","=1/0","=\" a \"","=\"00123\"","=TRUE","=C1#","=SORT(A1:A3,1,-1)","='It''s Ok'!A1","=NOW()","=D1&\"\"","=A1:A3","=SUM(C1#)","=BYROW(A1:A3,LAMBDA(r,SUM(r)))","={1,2,3}","=SUM(A1:A3)","=VLOOKUP(2,A1:A3,1,FALSE)","=@A1:A3","=SUM(@A1:A3)","=ABS(A1:A3)","=INDEX(A1:A3,2)","=SUMPRODUCT(A1:A3*A1:A3)"];
 w.add_sheet("It's Ok").unwrap();w.set_value("It's Ok",1,1,V::Text(" spasi ".into())).unwrap();for (i,x) in f.iter().enumerate(){w.set_formula(s,1,3+i as u32*4,x).unwrap()}
 w.evaluate_all().unwrap();let b=tulis(&w);std::fs::write("contoh/out/penulis_kelas.xlsx",&b).unwrap();let r=buka(b);println!("BEDA total {}",sama(&w,&r));
 for (i,x) in f.iter().enumerate(){println!("{x} -> {:?} {:?}",r.get_formula(s,1,3+i as u32*4),r.get_value(s,1,3+i as u32*4))}
 let mut full=BTreeSet::new();let(rr,cc)=w.sheet_dimensions(s).unwrap();for r in 1..=rr{for c in 1..=cc{if w.get_formula(s,r,c).is_some()||!matches!(w.get_value(s,r,c),None|Some(V::Empty)){full.insert((r,c));}}}println!("jarang==penuh: hilang {:?}",full.difference(&terisi(&w,s)).collect::<Vec<_>>());}
#[test] fn berkas_lain(){for f in ["legacy.xlsx","dinamis.xlsx","fitur.xlsx","d1904.xlsx","basic.xlsx"]{let w=buka(std::fs::read(format!("contoh/in/{f}")).unwrap());let b=tulis(&w);std::fs::write(format!("contoh/out/penulis_{f}"),&b).unwrap();let r=buka(b);println!("== {f} beda {}",sama(&w,&r));}
 let w=buka(std::fs::read("contoh/in/jarang2.xlsx").unwrap());let t=std::time::Instant::now();let n=tulis(&w).len();println!("jarang2 {:?} {n}",t.elapsed());let w=buka(std::fs::read("contoh/in/jarang.xlsx").unwrap());let t=std::time::Instant::now();let n=tulis(&w).len();println!("jarang {:?} {n}",t.elapsed());}

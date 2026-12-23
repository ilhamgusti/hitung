// Probes: staged lintas sheet, nama/tabel didefinisikan belakangan, teks '=', relokasi rumus untuk sort, dimensi jarang.
use formualizer_common::{LiteralValue as V, RangeAddress};
use formualizer_eval::engine::template::relocate::relocate_ast_for_template_placement as reloc;
use formualizer_parse::{canonical_formula as cf, parser::parse};
use formualizer_workbook::{Workbook, traits::NamedRangeScope as Sc};
fn wbk() -> Workbook { let mut w = Workbook::new(); w.add_sheet("S").unwrap(); w.add_sheet("T").unwrap(); w }
fn addr(r: u32) -> RangeAddress { RangeAddress::new("S", 1, 1, r, 1).unwrap() }

#[test]
fn staged() {
    for prep in [false, true] {
        let mut w = wbk(); for r in 1..=3 { w.set_value("S", r, 1, V::Number(r as f64)).unwrap(); }
        w.set_formula("T", 1, 1, "=S!A2*10").unwrap(); w.set_formula("S", 1, 2, "=A2").unwrap();
        println!("teks sebelum prepare {:?}", w.get_formula("T", 1, 1));
        if prep { w.prepare_graph_all().unwrap(); }
        w.engine_mut().insert_rows("S", 1, 1).unwrap(); w.evaluate_all().unwrap();
        println!("prep={prep} T!A1 {:?} {:?} (harap 20) S!B2 {:?}", w.get_formula("T", 1, 1), w.get_value("T", 1, 1), w.get_value("S", 2, 2));
    }
    let mut w = wbk(); w.set_value("S", 1, 1, V::Number(4.0)).unwrap(); w.set_formula("T", 1, 1, "=S!A1").unwrap();
    w.rename_sheet("S", "Q").unwrap(); w.evaluate_all().unwrap(); println!("rename dgn staged: {:?} {:?}", w.get_formula("T", 1, 1), w.get_value("T", 1, 1));
}
#[test]
fn nama_tabel() {
    let mut w = wbk(); for r in 1..=3 { w.set_value("S", r, 1, V::Number(r as f64)).unwrap(); }
    w.set_formula("T", 1, 1, "=SUM(NM)").unwrap(); w.set_formula("T", 2, 1, "=SUM(Tb[h])").unwrap(); w.evaluate_all().unwrap();
    println!("belum ada: {:?} / {:?}", w.get_value("T", 1, 1), w.get_value("T", 2, 1));
    w.define_named_range("NM", &addr(3), Sc::Workbook).unwrap(); w.define_table("Tb", "S", (1, 1, 3, 1), vec!["h".into()], true, false).unwrap(); w.evaluate_all().unwrap();
    println!("setelah define: {:?} / {:?}", w.get_value("T", 1, 1), w.get_value("T", 2, 1));
    w.update_named_range("NM", &addr(2), Sc::Workbook).unwrap(); w.evaluate_all().unwrap(); println!("update {:?}", w.get_value("T", 1, 1));
    w.delete_named_range("NM", Sc::Workbook, None).unwrap(); w.evaluate_all().unwrap(); println!("hapus nama {:?} {:?}", w.get_value("T", 1, 1), w.get_formula("T", 1, 1));
    w.define_named_range("NM", &addr(3), Sc::Workbook).unwrap(); w.evaluate_all().unwrap(); println!("definisi lagi {:?}", w.get_value("T", 1, 1));
    println!("dobel {:?}; hapus tak ada {:?}; update tak ada {:?}", w.define_named_range("nm", &addr(3), Sc::Workbook).err().map(|e| e.to_string()), w.delete_named_range("X", Sc::Workbook, None).err().map(|e| e.to_string()), w.update_named_range("X", &addr(1), Sc::Workbook).err().map(|e| e.to_string()));
    w.define_named_range("TJ", &addr(3), Sc::Sheet).unwrap();
    w.engine_mut().delete_rows("S", 1, 3).unwrap(); w.evaluate_all().unwrap(); println!("hapus semua baris: {:?} def {:?}", w.get_value("T", 1, 1), w.engine().named_ranges_snapshot());
    w.set_value("S", 9, 9, V::Text("=1+1".into())).unwrap(); println!("teks '=1+1': {:?} rumus {:?}", w.get_value("S", 9, 9), w.get_formula("S", 9, 9));
}
#[test]
fn relokasi() {
    for f in ["=A5*$B5+C$1+Lain!A5", "=SUM(A2:A5)", "=A1", "={1,2}+LAMBDA(x,x+A5)(3)", "=SUM(A:A)+SUM(5:5)", "=NAMA+Tb[@h]", "=IF(A5>1,\"a\",)", "=SUM(Sheet1:Sheet3!A5)"] {
        println!("{f}: turun 2 -> {:?}; naik 3 -> {:?}", reloc(&parse(f).unwrap(), 2, 0).map(|a| cf(&a)), reloc(&parse(f).unwrap(), -3, 0).map(|a| cf(&a)).map_err(|e| e.to_string()));
    }
    for f in ["=sum(a1:a2)", "=TOTAL", "=@TOTAL", "= 1+ 2", "=-2^2", "=50%", "='S 1'!A1", "=a1#", "=1e3", "=\"x\"\"y\"", "=(1+2)*3", "=A1:B2 B1:C3", "=#REF!+1", "=VAR.S(A1:A3)", "=_xlfn.XLOOKUP(1,A:A,B:B)"] { println!("kanonik {f} -> {:?}", parse(f).map(|a| cf(&a)).map_err(|e| e.to_string())); }
}
#[test]
fn jarang() {
    let mut w = wbk(); w.set_value("S", 1, 1, V::Number(1.0)).unwrap();
    let t = std::time::Instant::now(); w.set_value("S", 1_048_576, 16_384, V::Number(2.0)).unwrap(); println!("dims {:?} dalam {:?}", w.sheet_dimensions("S"), t.elapsed());
    let t = std::time::Instant::now(); w.set_value("S", 1_048_576, 16_384, V::Empty).unwrap(); println!("dims setelah dikosongkan {:?} {:?}", w.sheet_dimensions("S"), t.elapsed());
    let a = w.engine().sheet_store().sheet("S").unwrap(); let isi = a.columns.iter().map(|c| (0..c.total_chunk_count()).filter(|i| c.chunk(*i).is_some()).count()).sum::<usize>(); println!("kolom {} chunk terisi {isi}", a.columns.len());
    println!("sisip setelah itu {:?}", w.engine_mut().insert_rows("S", 1, 1).map(drop).map_err(|e| e.to_string()));
}
#[test]
fn nama_rumus_rename() {
    use formualizer_eval::engine::named_range::{NameScope, NamedDefinition as D};
    for cara in ["update_name", "hapus+define_caller_relative_name"] {
        let mut w = wbk(); w.set_value("S", 3, 1, V::Number(21.0)).unwrap();
        w.engine_mut().define_caller_relative_name("NF", parse("=S!$A$3*2").unwrap(), NameScope::Workbook).unwrap();
        w.set_formula("T", 1, 1, "=NF").unwrap(); w.evaluate_all().unwrap(); w.rename_sheet("S", "Q").unwrap();
        let mut ast = parse("=S!$A$3*2").unwrap(); ast.update_sheet_references(Some("S"), "Q");
        if cara == "update_name" { w.engine_mut().update_name("NF", D::Formula { ast, dependencies: vec![], range_deps: vec![] }, NameScope::Workbook).unwrap() }
        else { w.engine_mut().delete_name("NF", NameScope::Workbook).unwrap(); w.engine_mut().define_caller_relative_name("NF", ast, NameScope::Workbook).unwrap() }
        w.set_value("Q", 3, 1, V::Number(5.0)).unwrap(); w.evaluate_all().unwrap(); println!("{cara}: {:?} (harap 10)", w.get_value("T", 1, 1));
    }
}

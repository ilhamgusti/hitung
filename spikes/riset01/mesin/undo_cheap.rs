// Probe: undo = inverse op + rewrite of (deleted band + predicted-lossy formulas + names + hidden rows).
use std::collections::BTreeMap;
use formualizer_common::{LiteralValue as V, RangeAddress};
use formualizer_eval::engine::{graph::editor::reference_adjuster::{ReferenceAdjuster, ShiftOperation}, row_visibility::RowVisibilitySource as Src};
use formualizer_workbook::{Workbook, traits::NamedRangeScope};
use probe_engine::*;

#[derive(Clone, Debug)]
enum Op { Ins(bool, String, u32, u32), Del(bool, String, u32, u32), Set(String, u32, u32, V), F(String, u32, u32, String), Rename(String, String), DelSheet(String) }
struct Step { op: Op, cells: Vec<(Key, Option<Cell>)>, names: BTreeMap<String, RangeAddress>, hidden: Vec<u32>, order: Vec<String> }

fn cell(wb: &Workbook, s: &str, r: u32, c: u32) -> Option<Cell> {
    if let Some(f) = wb.get_formula(s, r, c) { return Some(Cell::Formula(f)) }
    if wb.engine().cell_has_spill_projection(s, r, c) { return None }
    match wb.get_value(s, r, c) { None | Some(V::Empty) => None, Some(v) => Some(Cell::Literal(v)) }
}
fn put(wb: &mut Workbook, s: &str, r: u32, c: u32, x: &Option<Cell>) {
    match x {
        None => wb.set_value(s, r, c, V::Empty).unwrap(),
        Some(Cell::Literal(v)) => wb.set_value(s, r, c, v.clone()).unwrap(),
        Some(Cell::Formula(f)) => { if std::env::var("NOWIPE").is_err() { wb.set_value(s, r, c, V::Empty).unwrap(); } wb.set_formula(s, r, c, f).unwrap() }
    }
}
fn names(wb: &Workbook) -> BTreeMap<String, RangeAddress> { capture_names(wb) }
fn capture_names(wb: &Workbook) -> BTreeMap<String, RangeAddress> {
    let v: Vec<String> = wb.engine().named_ranges_iter().map(|(n, _)| n.clone()).collect();
    v.into_iter().filter_map(|n| wb.named_range_address(&n).map(|a| (n, a))).collect()
}
fn formulas(wb: &Workbook, mut f: impl FnMut(&str, u32, u32, &formualizer_parse::ASTNode)) {
    for s in wb.sheet_names() { let (rows, cols) = wb.sheet_dimensions(&s).unwrap_or((0, 0));
        for c in 1..=cols { for r in 1..=rows { if wb.engine().cell_has_formula(&s, r, c) {
            if let Some((Some(ast), _)) = wb.engine().get_cell(&s, r, c) { f(&s, r, c, &ast) } } } } }
}
/// Formula yang teksnya tidak kembali oleh operasi kebalikan (superset aman: tanpa konteks sheet).
fn lossy(wb: &Workbook, a: &ShiftOperation, b: &ShiftOperation) -> Vec<(Key, Option<Cell>)> {
    let adj = ReferenceAdjuster::new(); let mut out = vec![];
    formulas(wb, |s, r, c, ast| {
        let x = adj.adjust_ast_if_changed(ast, a); let y = adj.adjust_ast_if_changed(x.as_ref().unwrap_or(ast), b);
        if y.or(x).is_some_and(|z| formualizer_parse::canonical_formula(&z) != formualizer_parse::canonical_formula(ast)) { out.push(((s.into(), r, c), cell(wb, s, r, c))) } });
    out
}
/// Rumus di band dikosongkan dulu: tanpa ini vertex mati menimpa rumus hidup di operasi berikutnya.
fn del(wb: &mut Workbook, rows: bool, s: &str, a: u32, n: u32) {
    if std::env::var("NOCLEAR").is_err() { let (mr, mc) = wb.sheet_dimensions(s).unwrap();
        let (r, c) = if rows { (a..=mr.min(a + n - 1), 1..=mc) } else { (1..=mr, a..=mc.min(a + n - 1)) };
        for r in r { for c in c.clone() { if wb.engine().cell_has_formula(s, r, c) { wb.set_value(s, r, c, V::Empty).unwrap() } } } }
    if rows { wb.engine_mut().delete_rows(s, a, n).unwrap(); } else { wb.engine_mut().delete_columns(s, a, n).unwrap(); }
}
fn inv_exec(wb: &mut Workbook, op: &Op) {
    match op {
        Op::Ins(rows, s, a, n) => del(wb, *rows, s, *a, *n),
        Op::Del(true, s, a, n) => { wb.engine_mut().insert_rows(s, *a, *n).unwrap(); }
        Op::Del(false, s, a, n) => { wb.engine_mut().insert_columns(s, *a, *n).unwrap(); }
        Op::Rename(a, b) => wb.rename_sheet(b, a).unwrap(),
        Op::DelSheet(s) => wb.add_sheet(s).unwrap(),
        _ => {}
    }
}
fn exec(wb: &mut Workbook, op: &Op) {
    match op {
        Op::Ins(true, s, a, n) => { wb.engine_mut().insert_rows(s, *a, *n).unwrap(); }
        Op::Ins(false, s, a, n) => { wb.engine_mut().insert_columns(s, *a, *n).unwrap(); }
        Op::Del(rows, s, a, n) => del(wb, *rows, s, *a, *n),
        Op::Set(s, r, c, v) => put(wb, s, *r, *c, &Some(Cell::Literal(v.clone()))),
        Op::F(s, r, c, f) => put(wb, s, *r, *c, &Some(Cell::Formula(f.clone()))),
        Op::Rename(a, b) => wb.rename_sheet(a, b).unwrap(),
        Op::DelSheet(s) => {
            // rumus yang merujuk sheet ini ditulis ulang dengan #REF! eksplisit, supaya penanda mesin tidak tersisa
            wb.prepare_graph_all().unwrap(); let mut x = vec![];
            formulas(wb, |fs, r, c, ast| if fs != s && refs_sheet(ast, s) { x.push((fs.to_string(), r, c, formualizer_parse::canonical_formula(&to_ref(ast, s)))) });
            wb.delete_sheet(s).unwrap();
            for (fs, r, c, f) in x { put(wb, &fs, r, c, &Some(Cell::Formula(f))) }
        }
    }
}
fn shift(wb: &Workbook, op: &Op) -> Option<(ShiftOperation, ShiftOperation)> {
    use ShiftOperation::*;
    let id = |s: &str| wb.engine().sheet_id(s).unwrap();
    Some(match op {
        Op::Ins(true, s, a, n) => (InsertRows { sheet_id: id(s), before: a - 1, count: *n }, DeleteRows { sheet_id: id(s), start: a - 1, count: *n }),
        Op::Del(true, s, a, n) => (DeleteRows { sheet_id: id(s), start: a - 1, count: *n }, InsertRows { sheet_id: id(s), before: a - 1, count: *n }),
        Op::Ins(false, s, a, n) => (InsertColumns { sheet_id: id(s), before: a - 1, count: *n }, DeleteColumns { sheet_id: id(s), start: a - 1, count: *n }),
        Op::Del(false, s, a, n) => (DeleteColumns { sheet_id: id(s), start: a - 1, count: *n }, InsertColumns { sheet_id: id(s), before: a - 1, count: *n }),
        _ => return None })
}
fn before(wb: &mut Workbook, op: &Op) -> Step {
    wb.prepare_graph_all().unwrap();
    let mut cells = vec![];
    let mut hidden = vec![];
    match op {
        Op::Del(rows, s, a, n) => { let (mr, mc) = wb.sheet_dimensions(s).unwrap();
            let (r, c) = if *rows { (*a..=mr.min(a + n - 1), 1..=mc) } else { (1..=mr, *a..=mc.min(a + n - 1)) };
            for r in r { for c in c.clone() { if let Some(x) = cell(wb, s, r, c) { cells.push(((s.clone(), r, c), Some(x))) } } }
            if *rows { hidden = wb.engine().hidden_rows(s, Some(Src::Manual)).into_iter().filter(|r| *r >= *a && *r < a + n).collect(); } }
        Op::Set(s, r, c, _) | Op::F(s, r, c, _) => cells.push(((s.clone(), *r, *c), cell(wb, s, *r, *c))),
        Op::DelSheet(s) => { let (mr, mc) = wb.sheet_dimensions(s).unwrap();
            for r in 1..=mr { for c in 1..=mc { if let Some(x) = cell(wb, s, r, c) { cells.push(((s.clone(), r, c), Some(x))) } } }
            let s = s.clone(); let mut x = vec![];
            formulas(wb, |fs, r, c, ast| if fs != s && refs_sheet(ast, &s) { x.push(((fs.to_string(), r, c), cell(wb, fs, r, c))) }); cells.extend(x);
            hidden = wb.engine().hidden_rows(&s, Some(Src::Manual)); }
        _ => {}
    }
    if let Some((a, b)) = shift(wb, op) { for x in lossy(wb, &a, &b) { if !cells.iter().any(|y| y.0 == x.0) { cells.push(x) } } }
    Step { op: op.clone(), cells, names: names(wb), hidden, order: wb.sheet_names() }
}
fn refs_sheet(ast: &formualizer_parse::ASTNode, s: &str) -> bool { let mut x = ast.clone(); x.update_sheet_references(Some(s), "\u{1}"); x != *ast }
fn to_ref(a: &formualizer_parse::ASTNode, s: &str) -> formualizer_parse::ASTNode {
    use formualizer_parse::parser::{ASTNodeType as T, ReferenceType as R}; let mut x = a.clone();
    let v = |z: &Vec<formualizer_parse::ASTNode>| z.iter().map(|q| to_ref(q, s)).collect::<Vec<_>>();
    x.node_type = match &a.node_type {
        T::Reference { reference: R::Cell { sheet: Some(q), .. } | R::Range { sheet: Some(q), .. }, .. } if q == s => T::Literal(V::Error(formualizer_common::ExcelError::new(formualizer_common::ExcelErrorKind::Ref))),
        T::UnaryOp { op, expr } => T::UnaryOp { op: *op, expr: Box::new(to_ref(expr, s)) },
        T::BinaryOp { op, left, right } => T::BinaryOp { op: *op, left: Box::new(to_ref(left, s)), right: Box::new(to_ref(right, s)) },
        T::Function { name, args } => T::Function { name: name.clone(), args: v(args) },
        T::Call { callee, args } => T::Call { callee: Box::new(to_ref(callee, s)), args: v(args) },
        T::Array(r) => T::Array(r.iter().map(v).collect()), o => o.clone() }; x
}
fn undo(wb: &mut Workbook, st: &Step) {
    inv_exec(wb, &st.op);
    let now = names(wb);
    for (n, a) in &st.names { if now.get(n) != Some(a) { if wb.has_name(n, None) { wb.update_named_range(n, a, NamedRangeScope::Workbook).unwrap() } else { wb.define_named_range(n, a, NamedRangeScope::Workbook).unwrap() } } }
    for pass in [false, true] { for ((s, r, c), x) in &st.cells { if matches!(x, Some(Cell::Formula(_))) == pass { put(wb, s, *r, *c, x) } } }
    if let Op::Del(true, s, ..) | Op::DelSheet(s) = &st.op { for r in &st.hidden { wb.engine_mut().set_row_hidden(s, *r, true, Src::Manual).unwrap(); } }
    let ord = &st.order; wb.engine_mut().sheet_store_mut().sheets.sort_by_key(|x| ord.iter().position(|o| **o == *x.name));
}

fn beda(a: &Snapshot, b: &Snapshot, msg: String) {
    if a == b { return } let mut o = vec![format!("sheets {:?}/{:?}", a.sheets, b.sheets)];
    for k in a.cells.keys().chain(b.cells.keys()) { if a.cells.get(k) != b.cells.get(k) { o.push(format!("{k:?} ada {:?} harap {:?}", a.cells.get(k), b.cells.get(k))) } }
    if a.names != b.names { o.push(format!("nama {:?} / {:?}", a.names, b.names)) } panic!("{msg}: {}", o.join(" | "));
}
struct Lcg(u64);
impl Lcg { fn r(&mut self, a: u32, b: u32) -> u32 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); a + ((self.0 >> 33) as u32) % (b - a + 1) } }
fn book() -> Workbook {
    let mut wb = new_book(); wb.add_sheet("Data Gaji").unwrap(); wb.add_sheet("R").unwrap(); wb.delete_sheet("Sheet1").unwrap();
    let g = "Data Gaji";
    for r in 1..=6 { wb.set_value(g, r, 1, V::Number(r as f64 * 10.0)).unwrap(); wb.set_formula(g, r, 2, &format!("=A{r}*2")).unwrap(); }
    wb.define_named_range("TG", &RangeAddress::new(g, 6, 1, 6, 1).unwrap(), NamedRangeScope::Workbook).unwrap();
    wb.define_named_range("RG", &RangeAddress::new(g, 2, 1, 5, 1).unwrap(), NamedRangeScope::Workbook).unwrap();
    for (r, f) in ["='Data Gaji'!A3*2", "=SUM('Data Gaji'!A2:A5)", "=TG", "=SUM('Data Gaji'!A:A)", "=SUM('Data Gaji'!$A$2:$B$1048576)", "=SUM(RG)", "=IFERROR(INDEX('Data Gaji'!A1:B6,2,2),0)+R!C2"].iter().enumerate() { wb.set_formula("R", r as u32 + 1, 1, f).unwrap(); }
    wb.set_formula("R", 1, 3, "=SEQUENCE(3)").unwrap(); wb.set_rows_hidden(g, 3, 4, true).unwrap();
    wb.evaluate_all().unwrap(); wb
}
fn full(wb: &Workbook) -> (Snapshot, Nilai, Vec<Vec<u32>>) { (capture(wb), values(wb), wb.sheet_names().iter().map(|s| wb.engine().hidden_rows(s, None)).collect()) }

#[test]
fn acak() {
    let (dari, sampai) = (1u64, std::env::var("N").ok().and_then(|x| x.parse().ok()).unwrap_or(300));
    let (mut bad, mut wrote, mut steps) = (vec![], 0usize, 0usize);
    for seed in dari..=sampai {
        let res = std::panic::catch_unwind(|| {
            let mut g = Lcg(seed); let mut wb = book(); let mut st = vec![]; let mut states = vec![full(&wb)]; let mut cnt = 0;
            for i in 0..8 {
                let sh = wb.sheet_names(); let s = sh[g.r(0, sh.len() as u32 - 1) as usize].clone();
                let (r, c, n) = (g.r(1, 8), g.r(1, 4), g.r(1, 2));
                let op = match g.r(0, 9) { 0 | 1 => Op::Ins(true, s, r, n), 2 | 3 => Op::Del(true, s, r, n), 4 => Op::Ins(false, s, c, n), 5 => Op::Del(false, s, c, n),
                    6 => Op::Set(s, r, c, V::Number(n as f64 * 7.0)), 7 => Op::Rename(s, format!("Baru {i}")), 8 if sh.len() > 1 => Op::DelSheet(s), _ => Op::F(s, r, g.r(3, 4), format!("=A{r}+1")) };
                let b = before(&mut wb, &op); cnt += b.cells.len(); exec(&mut wb, &op); wb.evaluate_all().unwrap(); st.push(b); states.push(full(&wb));
                assert_eq!(values(&wb), values(&rebuild(&capture(&wb)).unwrap()), "beda dari nol setelah {:?} OPS {:?}", op, st.iter().map(|x| &x.op).collect::<Vec<_>>());
            }
            for round in 0..2 {
                for k in (0..st.len()).rev() { undo(&mut wb, &st[k]); wb.evaluate_all().unwrap(); let f = full(&wb);
                    beda(&f.0, &states[k].0, format!("isi undo {k} {:?} round {round} OPS {:?}", st[k].op, st.iter().map(|x| &x.op).collect::<Vec<_>>())); assert_eq!(f.1, states[k].1, "nilai undo {k} {:?}", st[k].op); assert_eq!(f.2, states[k].2, "hidden undo {k} {:?}", st[k].op); }
                for k in 0..st.len() { exec(&mut wb, &st[k].op); wb.evaluate_all().unwrap(); let f = full(&wb);
                    beda(&f.0, &states[k + 1].0, format!("isi redo {k} {:?} round {round} OPS {:?}", st[k].op, st.iter().map(|x| &x.op).collect::<Vec<_>>())); assert_eq!(f.1, states[k + 1].1, "nilai redo {k} {:?}", st[k].op); }
            }
            cnt
        });
        match res { Ok(c) => { wrote += c; steps += 8 } Err(e) => { let m = e.downcast_ref::<String>().cloned().unwrap_or_default(); if bad.len() < 4 { println!("SEED {seed}: {}", m.chars().take(1500).collect::<String>()) } bad.push(seed) } }
    }
    println!("gagal {} dari {}: {:?}; sel tersimpan rata-rata {:.1}/langkah", bad.len(), sampai, bad.iter().take(20).collect::<Vec<_>>(), wrote as f64 / steps.max(1) as f64);
    assert!(bad.is_empty());
}

#[test]
#[ignore]
fn waktu_100k() {
    use std::time::Instant;
    let n: u32 = std::env::var("BARIS").ok().and_then(|x| x.parse().ok()).unwrap_or(100_000); let mut wb = new_book(); wb.add_sheet("S").unwrap();
    let t = Instant::now();
    let rows: Vec<Vec<V>> = (1..=n).map(|r| vec![V::Number(r as f64)]).collect(); wb.set_values("S", 1, 1, &rows).unwrap(); println!("set_values 100k {:?}", t.elapsed());
    let t = Instant::now(); let e: Vec<Vec<V>> = (1..=n).map(|_| vec![V::Empty]).collect(); wb.set_values("S", 1, 2, &e).unwrap(); println!("clear 100k (set_values Empty) {:?}", t.elapsed());
    let t = Instant::now(); let f: Vec<Vec<String>> = (1..=n).map(|r| vec![format!("=A{r}*2+{}", r % 7)]).collect(); wb.set_formulas("S", 1, 2, &f).unwrap(); println!("set_formulas 100k {:?}", t.elapsed());
    let t = Instant::now(); wb.prepare_graph_all().unwrap(); println!("prepare {:?}", t.elapsed());
    let t = Instant::now(); wb.evaluate_all().unwrap(); println!("evaluate_all {:?}", t.elapsed());
    let t = Instant::now(); wb.evaluate_all().unwrap(); println!("evaluate_all bersih {:?}", t.elapsed());
    let t = Instant::now(); wb.set_value("S", 5, 1, V::Number(0.0)).unwrap(); wb.evaluate_all().unwrap(); println!("edit 1 sel + evaluate_all {:?}", t.elapsed());
    for i in 0..3 {
        let t = Instant::now(); let mut k = 0; for r in 1..=n { for c in 1..=2 { if wb.engine().cell_has_formula("S", r, c) { k += 1 } } } println!("cell_has_formula scan {:?} ({k})", t.elapsed());
        let t = Instant::now(); let k = capture(&wb).cells.len(); println!("capture tahap 0 {:?} ({k})", t.elapsed());
        let t = Instant::now(); let mut k = 0; formulas(&wb, |_, _, _, _| k += 1); println!("scan AST {:?} ({k})", t.elapsed());
        let t = Instant::now(); let mut k = 0; for r in 1..=n { if wb.get_formula("S", r, 2).is_some() { k += 1 } } println!("scan get_formula {:?} ({k})", t.elapsed());
        let op = Op::Del(true, "S".into(), n / 2, 1);
        let t = Instant::now(); let st = before(&mut wb, &op); println!("before() {:?}, {} sel", t.elapsed(), st.cells.len());
        let t = Instant::now(); exec(&mut wb, &op); println!("exec {:?}", t.elapsed()); let t = Instant::now(); wb.evaluate_all().unwrap(); println!("eval {:?}", t.elapsed());
        let t = Instant::now(); undo(&mut wb, &st); println!("undo tanpa eval {:?}", t.elapsed()); let t = Instant::now(); wb.evaluate_all().unwrap(); println!("eval {:?} putaran {i}", t.elapsed());
    }
}

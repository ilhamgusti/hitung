// Probe: sort lewat pindah AST sendiri, dan define/resize/hapus tabel lewat rebuild; evaluate_targets untuk range berisi proyeksi spill.
use formualizer_common::{ExcelError, ExcelErrorKind, LiteralValue as V, RangeAddress};
use formualizer_eval::engine::EvaluationTarget;
use formualizer_parse::{ASTNode, canonical_formula as cf, parser::{ASTNodeType as T, ReferenceType as R, parse}};
use formualizer_workbook::Workbook;

/// Geser referensi relatif seperti salin-tempel. Keluar grid -> #REF! di referensi itu saja.
fn geser(a: &ASTNode, dr: i64, dc: i64) -> ASTNode {
    let ax = |x: u32, d: i64, abs: bool, max: i64| if abs { Some(x) } else { let y = x as i64 + d; (1..=max).contains(&y).then_some(y as u32) };
    let (mr, mc) = (1_048_576, 16_384); let v = |z: &Vec<ASTNode>| z.iter().map(|q| geser(q, dr, dc)).collect::<Vec<_>>();
    let b = |x: &ASTNode| Box::new(geser(x, dr, dc)); let mut o = a.clone();
    o.node_type = match &a.node_type {
        T::Reference { reference, .. } => {
            let n = match reference.clone() {
                R::Cell { sheet, row, col, row_abs, col_abs } => ax(row, dr, row_abs, mr).zip(ax(col, dc, col_abs, mc)).map(|(row, col)| R::Cell { sheet, row, col, row_abs, col_abs }),
                R::Range { sheet, start_row, start_col, end_row, end_col, start_row_abs, start_col_abs, end_row_abs, end_col_abs } => (|| {
                    let g = |x: Option<u32>, d, abs, m| match x { None => Some(None), Some(x) => ax(x, d, abs, m).map(Some) };
                    Some(R::Range { sheet, start_row: g(start_row, dr, start_row_abs, mr)?, start_col: g(start_col, dc, start_col_abs, mc)?, end_row: g(end_row, dr, end_row_abs, mr)?, end_col: g(end_col, dc, end_col_abs, mc)?, start_row_abs, start_col_abs, end_row_abs, end_col_abs }) })(),
                x => Some(x),
            };
            match n { Some(r) => T::Reference { original: r.normalise(), reference: r }, None => T::Literal(V::Error(ExcelError::new(ExcelErrorKind::Ref))) }
        }
        T::UnaryOp { op, expr } => T::UnaryOp { op: *op, expr: b(expr) },
        T::BinaryOp { op, left, right } => T::BinaryOp { op: *op, left: b(left), right: b(right) },
        T::Function { name, args } => T::Function { name: name.clone(), args: v(args) },
        T::Call { callee, args } => T::Call { callee: b(callee), args: v(args) },
        T::Array(r) => T::Array(r.iter().map(v).collect()), x => x.clone() };
    o
}
#[test]
fn sort() {
    for f in ["=A5*$B5+C$1", "=A1", "=NAMA+Tb[@h]+A5", "=SUM(A2:A5)", "=LAMBDA(x,x+A5)(3)"] { println!("{f} naik 3 -> {}", cf(&geser(&parse(f).unwrap(), -3, 0))); }
    let mut w = Workbook::new(); w.add_sheet("S").unwrap();
    for (i, x) in [30., 10., 20.].iter().enumerate() { let r = i as u32 + 1; w.set_value("S", r, 1, V::Number(*x)).unwrap(); w.set_formula("S", r, 2, &format!("=A{r}*2+$D$1")).unwrap(); }
    w.set_value("S", 1, 4, V::Number(1.0)).unwrap(); w.set_formula("S", 9, 1, "=B1").unwrap(); w.evaluate_all().unwrap();
    let mut idx: Vec<u32> = vec![1, 2, 3]; let key = |w: &Workbook, r| match w.get_value("S", r, 1) { Some(V::Number(n)) => n, _ => 0.0 };
    idx.sort_by(|a, b| key(&w, *a).total_cmp(&key(&w, *b)));
    let isi: Vec<_> = idx.iter().enumerate().map(|(i, &src)| { let d = i as u32 + 1; (d, w.get_value("S", src, 1).unwrap(), cf(&geser(&w.engine().get_cell("S", src, 2).unwrap().0.unwrap(), d as i64 - src as i64, 0))) }).collect();
    for (d, a, f) in isi { w.set_value("S", d, 1, a).unwrap(); w.set_value("S", d, 2, V::Empty).unwrap(); w.set_formula("S", d, 2, &f).unwrap(); }
    w.evaluate_all().unwrap();
    for r in 1..=3 { println!("baris {r}: {:?} {:?} {:?}", w.get_value("S", r, 1), w.get_formula("S", r, 2), w.get_value("S", r, 2)); }
    println!("rujukan luar A9 {:?} {:?}", w.get_formula("S", 9, 1), w.get_value("S", 9, 1));
}
#[test]
fn target_range() {
    let mut w = Workbook::new(); w.add_sheet("S").unwrap(); w.set_formula("S", 1, 1, "=SEQUENCE(4)").unwrap(); w.set_formula("S", 1, 3, "=A3+1").unwrap();
    println!("evaluate_cell(C1 = A3+1, A3 proyeksi) {:?}", w.evaluate_cell("S", 1, 3));
    let mut w = Workbook::new(); w.add_sheet("S").unwrap(); w.set_formula("S", 1, 1, "=SEQUENCE(4)").unwrap();
    println!("evaluate_targets(A3:A4) {:?} -> {:?}", w.evaluate_targets(&[EvaluationTarget::Range(RangeAddress::new("S", 3, 1, 4, 1).unwrap())]).map(drop), w.get_value("S", 3, 1));
    let mut w = Workbook::new(); w.add_sheet("S").unwrap(); w.set_formula("S", 1, 1, "=RAND()").unwrap(); w.evaluate_all().unwrap(); let a = w.get_value("S", 1, 1); w.evaluate_all().unwrap(); println!("RAND berubah tiap evaluate_all: {}", a != w.get_value("S", 1, 1));
}

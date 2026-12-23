use formualizer_common::LiteralValue as V;
use tahap0::*;

#[test]
fn rebuild_sama_dengan_asal_termasuk_spill() {
    let mut wb = new_book();
    wb.add_sheet("Data Gaji").unwrap();
    wb.set_value("Data Gaji", 1, 1, V::Number(3.0)).unwrap();
    wb.set_formula("Data Gaji", 1, 2, "=A1*2").unwrap();
    wb.set_formula("Data Gaji", 1, 4, "=SEQUENCE(A1)").unwrap();
    wb.evaluate_all().unwrap();

    let s = capture(&wb);
    let k = |r, c| ("Data Gaji".to_string(), r, c);
    assert!(matches!(s.cells[&k(1, 1)], Cell::Literal(_)));
    assert!(matches!(s.cells[&k(1, 4)], Cell::Formula(_)));
    assert!(!s.cells.contains_key(&k(2, 4)), "sel hasil spill bukan isi pengguna");

    let v = values(&wb);
    assert_eq!(v[&k(1, 2)], "6");
    assert_eq!(v[&k(3, 4)], "3");
    assert_eq!(values(&rebuild(&s).unwrap()), v);
}

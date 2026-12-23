//! Waktu undo hapus satu baris di workbook 100 ribu rumus.
use std::time::Instant;

use formualizer_common::LiteralValue as V;
use tahap0::undo::*;
use tahap0::*;

fn main() {
    const N: u32 = 50_000;
    let mut wb = new_book();
    wb.add_sheet("S").unwrap();
    let nilai: Vec<Vec<V>> = (1..=N).map(|r| vec![V::Number((r % 97) as f64)]).collect();
    let rumus: Vec<Vec<String>> = (1..=N).map(|r| vec![format!("=A{r}*2"), format!("=B{r}+A{r}")]).collect();
    wb.set_values("S", 1, 1, &nilai).unwrap();
    wb.set_formulas("S", 1, 2, &rumus).unwrap();
    wb.evaluate_all().unwrap();

    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let awal = capture(&wb);
    let capture_ms = ms(t);
    let nilai_awal = values(&wb);

    let t = Instant::now();
    let langkah = apply(&mut wb, Edit::DeleteRows { sheet: "S".into(), start: 2, count: 1 }).unwrap();
    let apply_ms = ms(t) - capture_ms;
    let t = Instant::now();
    let ditulis = undo_terhitung(&mut wb, langkah).unwrap();
    let undo_ms = ms(t);
    assert_eq!(values(&wb), nilai_awal);
    assert!(capture(&wb) == awal);

    let t = Instant::now();
    rebuild(&awal).unwrap();
    let rebuild_ms = ms(t);
    println!(
        "{{\"capture_ms\":{capture_ms:.0},\"apply_ms\":{apply_ms:.0},\"undo_ms\":{undo_ms:.0},\"rebuild_ms\":{rebuild_ms:.0},\"sel_ditulis_ulang\":{ditulis}}}"
    );
}

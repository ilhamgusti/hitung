//! Undo dengan operasi kebalikan, lalu menulis ulang hanya sel yang berbeda.
use formualizer_common::LiteralValue;
use formualizer_workbook::{Workbook, traits::NamedRangeScope};

use crate::{Cell, Key, Snapshot, capture};

#[derive(Clone, Debug)]
pub enum Edit {
    InsertRows { sheet: String, before: u32, count: u32 },
    DeleteRows { sheet: String, start: u32, count: u32 },
    InsertCols { sheet: String, before: u32, count: u32 },
    DeleteCols { sheet: String, start: u32, count: u32 },
    SetValue { key: Key, value: LiteralValue },
    SetFormula { key: Key, formula: String },
}

pub struct UndoStep {
    pub edit: Edit,
    pub before: Snapshot,
}

fn e(x: impl std::fmt::Debug) -> String {
    format!("{x:?}")
}

/// Sel dikosongkan dulu. Tanpa ini, rumus di kolom yang baru muncul setelah hapus kolom
/// bisa tetap kosong selamanya (lihat tes `rumus_setelah_hapus_kolom_mesin_langsung`).
fn tulis_rumus(wb: &mut Workbook, s: &str, r: u32, c: u32, f: &str) -> Result<(), String> {
    wb.set_value(s, r, c, LiteralValue::Empty).map_err(e)?;
    wb.set_formula(s, r, c, f).map_err(e)
}

fn jalankan(wb: &mut Workbook, edit: &Edit) -> Result<(), String> {
    match edit {
        Edit::InsertRows { sheet, before, count } => {
            wb.engine_mut().insert_rows(sheet, *before, *count).map(drop).map_err(e)
        }
        Edit::DeleteRows { sheet, start, count } => {
            wb.engine_mut().delete_rows(sheet, *start, *count).map(drop).map_err(e)
        }
        Edit::InsertCols { sheet, before, count } => {
            wb.engine_mut().insert_columns(sheet, *before, *count).map(drop).map_err(e)
        }
        Edit::DeleteCols { sheet, start, count } => {
            wb.engine_mut().delete_columns(sheet, *start, *count).map(drop).map_err(e)
        }
        Edit::SetValue { key: (s, r, c), value } => wb.set_value(s, *r, *c, value.clone()).map_err(e),
        Edit::SetFormula { key: (s, r, c), formula } => tulis_rumus(wb, s, *r, *c, formula),
    }
}

pub fn apply(wb: &mut Workbook, edit: Edit) -> Result<UndoStep, String> {
    let before = capture(wb);
    jalankan(wb, &edit)?;
    wb.evaluate_all().map_err(e)?;
    Ok(UndoStep { edit, before })
}

fn kebalikan(edit: Edit) -> Option<Edit> {
    match edit {
        Edit::InsertRows { sheet, before, count } => Some(Edit::DeleteRows { sheet, start: before, count }),
        Edit::DeleteRows { sheet, start, count } => Some(Edit::InsertRows { sheet, before: start, count }),
        Edit::InsertCols { sheet, before, count } => Some(Edit::DeleteCols { sheet, start: before, count }),
        Edit::DeleteCols { sheet, start, count } => Some(Edit::InsertCols { sheet, before: start, count }),
        Edit::SetValue { .. } | Edit::SetFormula { .. } => None,
    }
}

pub fn undo(wb: &mut Workbook, step: UndoStep) -> Result<(), String> {
    undo_terhitung(wb, step).map(drop)
}

/// Seperti `undo`, tapi mengembalikan jumlah sel yang ditulis ulang.
pub fn undo_terhitung(wb: &mut Workbook, step: UndoStep) -> Result<usize, String> {
    let UndoStep { edit, before } = step;
    if let Some(k) = kebalikan(edit) {
        jalankan(wb, &k)?;
    }
    let kini = capture(wb);

    for (s, r, c) in kini.cells.keys().filter(|k| !before.cells.contains_key(*k)) {
        wb.set_value(s, *r, *c, LiteralValue::Empty).map_err(e)?;
    }

    for (n, a) in &before.names {
        if kini.names.get(n) == Some(a) {
            continue;
        }
        if wb.has_name(n, None) {
            wb.update_named_range(n, a, NamedRangeScope::Workbook).map_err(e)?;
        } else {
            wb.define_named_range(n, a, NamedRangeScope::Workbook).map_err(e)?;
        }
    }
    for n in kini.names.keys().filter(|n| !before.names.contains_key(*n)) {
        wb.delete_named_range(n, NamedRangeScope::Workbook, None).map_err(e)?;
    }

    let beda: Vec<_> = before.cells.iter().filter(|(k, v)| kini.cells.get(*k) != Some(*v)).collect();
    for ((s, r, c), cell) in &beda {
        if let Cell::Literal(v) = cell {
            wb.set_value(s, *r, *c, v.clone()).map_err(e)?;
        }
    }
    for ((s, r, c), cell) in &beda {
        if let Cell::Formula(f) = cell {
            tulis_rumus(wb, s, *r, *c, f)?;
        }
    }
    wb.evaluate_all().map_err(e)?;
    Ok(beda.len())
}

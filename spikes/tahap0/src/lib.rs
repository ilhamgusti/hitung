//! Pembuktian tahap 0. Sekali pakai, bukan kode produk.
pub mod undo;

use std::collections::{BTreeMap, BTreeSet};

use formualizer_common::{LiteralValue, RangeAddress};
use formualizer_workbook::{IoError, Workbook, WorkbookConfig, traits::NamedRangeScope};

/// Sheet, baris, kolom. Baris dan kolom mulai dari 1.
pub type Key = (String, u32, u32);
pub type Nilai = BTreeMap<Key, String>;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Formula(String),
    Literal(LiteralValue),
}

/// Isi yang ditulis pengguna. Hasil spill tidak termasuk.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub sheets: Vec<String>,
    pub cells: BTreeMap<Key, Cell>,
    pub names: BTreeMap<String, RangeAddress>,
}

/// `TAHAP0_MODE=langsung` memakai graph tanpa penundaan, untuk membandingkan perilaku.
pub fn new_book() -> Workbook {
    let config = match std::env::var("TAHAP0_MODE").as_deref() {
        Ok("langsung") => WorkbookConfig::ephemeral(),
        _ => WorkbookConfig::interactive(),
    };
    Workbook::new_with_config(config)
}

fn setiap_sel(wb: &Workbook, mut f: impl FnMut(&str, u32, u32)) {
    for sheet in wb.sheet_names() {
        let (baris, kolom) = wb.sheet_dimensions(&sheet).unwrap_or((0, 0));
        for r in 1..=baris {
            for c in 1..=kolom {
                f(&sheet, r, c);
            }
        }
    }
}

pub fn capture(wb: &Workbook) -> Snapshot {
    let mut cells = BTreeMap::new();
    setiap_sel(wb, |s, r, c| {
        let cell = if let Some(f) = wb.get_formula(s, r, c) {
            Cell::Formula(f)
        } else if wb.engine().cell_has_spill_projection(s, r, c) {
            return;
        } else {
            match wb.get_value(s, r, c) {
                None | Some(LiteralValue::Empty) => return,
                Some(v) => Cell::Literal(v),
            }
        };
        cells.insert((s.to_string(), r, c), cell);
    });
    let nama: Vec<String> = wb.engine().named_ranges_iter().map(|(n, _)| n.clone()).collect();
    let names = nama
        .into_iter()
        .filter_map(|n| wb.named_range_address(&n).map(|a| (n, a)))
        .collect();
    Snapshot { sheets: wb.sheet_names(), cells, names }
}

pub fn rebuild(s: &Snapshot) -> Result<Workbook, IoError> {
    let mut wb = new_book();
    let ada: BTreeSet<String> = wb.sheet_names().into_iter().collect();
    for n in s.sheets.iter().filter(|n| !ada.contains(*n)) {
        wb.add_sheet(n).map_err(IoError::Engine)?;
    }
    for n in ada.iter().filter(|n| !s.sheets.contains(n)) {
        wb.delete_sheet(n).map_err(IoError::Engine)?;
    }
    for ((sh, r, c), cell) in &s.cells {
        if let Cell::Literal(v) = cell {
            wb.set_value(sh, *r, *c, v.clone())?;
        }
    }
    for (n, a) in &s.names {
        wb.define_named_range(n, a, NamedRangeScope::Workbook)?;
    }
    for ((sh, r, c), cell) in &s.cells {
        if let Cell::Formula(f) = cell {
            wb.set_formula(sh, *r, *c, f)?;
        }
    }
    wb.evaluate_all()?;
    Ok(wb)
}

pub fn values(wb: &Workbook) -> Nilai {
    let mut out = BTreeMap::new();
    setiap_sel(wb, |s, r, c| {
        let teks = match wb.get_value(s, r, c) {
            None | Some(LiteralValue::Empty) => return,
            Some(LiteralValue::Int(i)) => format!("{}", i as f64),
            Some(LiteralValue::Number(n)) => format!("{n}"),
            Some(LiteralValue::Text(t)) => t,
            Some(LiteralValue::Boolean(b)) => b.to_string(),
            Some(LiteralValue::Error(_)) => "#ERROR".to_string(),
            Some(v) => format!("{v:?}"),
        };
        out.insert((s.to_string(), r, c), teks);
    });
    out
}

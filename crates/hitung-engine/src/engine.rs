//! `Engine`: baca, tulis, hitung, dan penjaga panic.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use formualizer_common::{CellAddress, LiteralValue, RangeAddress};
use formualizer_eval::engine::inspect;
use formualizer_eval::interpreter::Interpreter;
use formualizer_eval::reference::{CellRef, Coord};
use formualizer_parse::parser::RefView;
use formualizer_parse::{ASTNode, canonical_formula};
use formualizer_workbook::{CellBatch, Workbook, WorkbookConfig};

use crate::value::{CellError, ErrorCode, Stored, Value, from_literal, to_stored};

pub const MAX_ROWS: u32 = 1_048_576;
pub const MAX_COLS: u32 = 16_384;

/// Isi sel yang ditulis pengguna. Hasil spill bukan isi.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Empty,
    Value(Value),
    /// Selalu diawali `=`. Saat dibaca memakai bentuk normal, misalnya `=A1 * 2`.
    Formula(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellPatch {
    pub sheet: String,
    pub row: u32,
    pub col: u32,
    pub content: Content,
}

/// Persegi sel. Kedua ujungnya termasuk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rect {
    pub r1: u32,
    pub c1: u32,
    pub r2: u32,
    pub c2: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpillRole {
    None,
    /// Sel rumusnya, dengan seluruh area hasil termasuk sel itu sendiri.
    Anchor(Rect),
    /// Sel yang diisi rumus di `row`, `col`.
    Member {
        row: u32,
        col: u32,
    },
    /// Rumus yang hasil arraynya tidak mendapat tempat.
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    NoSheet(String),
    BadAddress(String),
    BadFormula(String),
    BadName(String),
    NameConflict(String),
    Unsupported(String),
    /// Mesin pernah panic. Workbook ini tidak bisa dipakai lagi.
    Crashed(String),
    Internal(String),
}

pub type Result<T> = std::result::Result<T, EngineError>;

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSheet(s) => write!(f, "sheet tidak ada: {s}"),
            Self::BadAddress(s) => write!(f, "alamat salah: {s}"),
            Self::BadFormula(s) => write!(f, "rumus salah: {s}"),
            Self::BadName(s) => write!(f, "nama tidak sah: {s}"),
            Self::NameConflict(s) => write!(f, "nama sudah dipakai: {s}"),
            Self::Unsupported(s) => write!(f, "tidak didukung: {s}"),
            Self::Crashed(s) => write!(f, "mesin rusak: {s}"),
            Self::Internal(s) => write!(f, "kesalahan internal: {s}"),
        }
    }
}

impl std::error::Error for EngineError {}

#[derive(Clone, Debug, Default)]
pub struct EngineOptions {
    /// `None` memakai semua core.
    pub max_threads: Option<usize>,
}

/// Satu workbook di dalam Formualizer.
pub struct Engine {
    pub(crate) wb: Workbook,
    /// Letak setiap sel rumus per sheet, dengan nama sheet persis seperti di mesin.
    pub(crate) formulas: HashMap<String, BTreeSet<(u32, u32)>>,
    /// Ada perubahan sejak hitung terakhir. Setiap operasi yang mengubah workbook harus menyalakannya.
    pub(crate) dirty: bool,
    /// Benih acak hitung terakhir (M13). Jam hitung terakhir ada di `wb.engine().clock()`.
    pub(crate) seed: u64,
    crashed: AtomicBool,
}

impl Engine {
    /// Workbook baru dengan satu sheet, `Sheet1`.
    pub fn new(options: EngineOptions) -> Self {
        let mut config = WorkbookConfig::interactive()
            .with_changelog(false)
            .with_history_limit(Some(0));
        // Bagi rayon, 0 berarti semua core.
        config.eval.max_threads = options.max_threads.map(|n| n.max(1));
        Self {
            wb: Workbook::new_with_config(config),
            formulas: HashMap::new(),
            dirty: true,
            seed: initial_seed(),
            crashed: AtomicBool::new(false),
        }
    }

    /// Isi sel. Anggota spill dianggap kosong.
    pub fn content(&self, s: &str, r: u32, c: u32) -> Result<Content> {
        self.guard(|e| {
            let sheet = e.sheet(s)?;
            check_cell(r, c)?;
            e.content_at(sheet, r, c)
        })
    }

    pub fn value(&mut self, s: &str, r: u32, c: u32) -> Result<Value> {
        self.guard_mut(|e| {
            e.sheet(s)?;
            check_cell(r, c)?;
            e.recalculate()?;
            e.value_at(e.sheet(s)?, r, c)
        })
    }

    /// Nilai satu persegi, baris demi baris, termasuk sel kosong.
    pub fn values(&mut self, s: &str, rect: Rect) -> Result<Vec<Vec<Value>>> {
        self.guard_mut(|e| {
            e.sheet(s)?;
            check_rect(rect)?;
            e.recalculate()?;
            let sheet = e.sheet(s)?;
            let address =
                RangeAddress::new(sheet, rect.r1, rect.c1, rect.r2, rect.c2).map_err(internal)?;
            // Satu-satunya penolakan mesin di sini adalah batas jumlah sel.
            let rows =
                e.wb.try_read_range(&address)
                    .map_err(|x| EngineError::Unsupported(x.to_string()))?;
            let row = |(r, row): (u32, Vec<LiteralValue>)| {
                (rect.c1..)
                    .zip(row)
                    .map(|(c, v)| e.convert(v, sheet, r, c))
                    .collect()
            };
            (rect.r1..).zip(rows).map(row).collect()
        })
    }

    pub fn spill(&mut self, s: &str, r: u32, c: u32) -> Result<SpillRole> {
        self.guard_mut(|e| {
            e.sheet(s)?;
            check_cell(r, c)?;
            e.recalculate()?;
            let sheet = e.sheet(s)?;
            let cell = CellAddress::new(sheet, r, c).map_err(internal)?;
            let state = e.wb.engine().inspect_cell_result(&cell).map_err(internal)?;
            Ok(match state.spill {
                Some(inspect::SpillRole::Anchor { extent }) => SpillRole::Anchor(Rect {
                    r1: extent.start_row,
                    c1: extent.start_col,
                    r2: extent.end_row,
                    c2: extent.end_col,
                }),
                Some(inspect::SpillRole::Member { anchor }) => SpillRole::Member {
                    row: anchor.row,
                    col: anchor.column,
                },
                _ if e.is_blocked(sheet, r, c)? => SpillRole::Blocked,
                _ => SpillRole::None,
            })
        })
    }

    /// Menulis semua patch, atau tidak sama sekali. Patch terakhir untuk sel yang sama menang.
    pub fn write(&mut self, patches: &[CellPatch]) -> Result<()> {
        self.guard_mut(|e| {
            let cells = patches
                .iter()
                .map(|p| e.prepare(p))
                .collect::<Result<Vec<_>>>()?;
            let mut old = Vec::new();
            for p in &cells {
                e.keep_old(&mut old, &p.sheet, p.row, p.col)?;
            }
            let touched = || patches.iter().map(|p| (p.sheet.as_str(), p.row, p.col));
            let placement_bound = cells.iter().any(|p| p.placement_bound);
            e.all_or_nothing(old, touched, |e| {
                e.batched(|e| {
                    cells
                        .into_iter()
                        .try_for_each(|p| e.put(&p.sheet, p.row, p.col, p.cell))
                })?;
                e.check_placement(placement_bound)
            })
        })
    }

    /// Mengisi area mulai dari (`r`, `c`). Baris boleh berbeda panjang; sel di luarnya tidak disentuh.
    pub fn write_values(&mut self, s: &str, r: u32, c: u32, rows: Vec<Vec<Value>>) -> Result<()> {
        self.guard_mut(|e| {
            let sheet = e.sheet(s)?.to_owned();
            let block = Block::new(r, c, &rows)?;
            let system = e.wb.eval_config().date_system;
            let mut serials = Serials::default();
            let mut literal = |r: u32, c: u32, value| {
                Ok(match to_stored(value, system)? {
                    Stored::Literal(v) => v,
                    Stored::Serial(tag, n) => {
                        serials.push(r, c, tag as u8, n);
                        LiteralValue::Empty
                    }
                })
            };
            // `into_iter().enumerate().map()` memakai ulang alokasi `Vec` masukan.
            let literals = (rows.into_iter().enumerate())
                .map(|(i, row)| {
                    (row.into_iter().enumerate())
                        .map(|(j, value)| literal(r + i as u32, c + j as u32, value))
                        .collect()
                })
                .collect::<Result<Vec<Vec<_>>>>()?;
            e.replace_block(&sheet, &block, |e| {
                e.wb.set_values(&sheet, r, c, &literals).map_err(internal)?;
                serials.write(&mut e.wb, &sheet)
            })
        })
    }

    /// Seperti `write_values`, untuk rumus.
    pub fn write_formulas(
        &mut self,
        s: &str,
        r: u32,
        c: u32,
        rows: Vec<Vec<String>>,
    ) -> Result<()> {
        self.guard_mut(|e| {
            let sheet = e.sheet(s)?.to_owned();
            let block = Block::new(r, c, &rows)?;
            let mut shapes = CheckedShapes::default();
            let mut placement_bound = false;
            for formula in rows.iter().flatten() {
                placement_bound |= shapes.check(formula)?;
            }
            e.replace_block(&sheet, &block, |e| {
                let empty = |w: &u32| vec![LiteralValue::Empty; *w as usize];
                let empty: Vec<_> = block.widths.iter().map(empty).collect();
                e.wb.set_values(&sheet, r, c, &empty).map_err(internal)?; // M2
                e.stage_formulas(&sheet, r, c, rows)?;
                let index = e.formulas.entry(sheet.clone()).or_default();
                if index.is_empty() {
                    // Dibangun sekaligus, jauh lebih cepat daripada menyisipkan satu per satu.
                    *index = block.cells().collect();
                } else {
                    index.extend(block.cells());
                }
                e.check_placement(placement_bound)
            })
        })
    }

    /// Nama sheet menurut urutannya. Tetap bisa dibaca setelah mesin rusak.
    pub fn sheets(&self) -> Vec<String> {
        self.wb.sheet_names()
    }

    /// Sel yang punya isi, terurut baris lalu kolom. Anggota spill tidak termasuk.
    pub fn occupied(&self, s: &str) -> Result<Vec<(u32, u32)>> {
        self.guard(|e| {
            let sheet = e.sheet(s)?;
            let mut cells: Vec<_> = e
                .formulas
                .get(sheet)
                .into_iter()
                .flatten()
                .copied()
                .collect();
            // Dibaca dari potongan yang ada: memindai area terpakai bisa menyentuh miliaran sel (M12).
            let Some(store) = e.wb.engine().sheet_store().sheet(sheet) else {
                return Ok(cells);
            };
            for column in &store.columns {
                let dense = column.chunks.iter().enumerate();
                let sparse = column.sparse_chunks.iter().map(|(i, chunk)| (*i, chunk));
                for (i, chunk) in dense.chain(sparse) {
                    let start = store.chunk_starts.get(i).copied();
                    let start = start.unwrap_or(i * store.chunk_rows);
                    let tags = chunk.type_tag.values().iter().enumerate();
                    let base = tags.filter(|(_, tag)| **tag != 0).map(|(k, _)| k);
                    let edited = chunk.overlay.iter().map(|(k, _)| k);
                    let at = |k: usize| ((start + k + 1) as u32, column.index + 1);
                    let has_value = |&(r, c): &(u32, u32)| e.has_plain_value(sheet, r, c);
                    cells.extend(base.chain(edited).map(at).filter(has_value));
                }
            }
            cells.sort_unstable();
            cells.dedup();
            Ok(cells)
        })
    }

    /// Bentuk normal rumus, sama dengan yang diberikan `content`.
    pub fn normalize(formula: &str) -> Result<String> {
        catch_unwind(|| parse(formula).map(|ast| canonical_formula(&ast)))
            .unwrap_or_else(|_| Err(EngineError::Internal("pembaca rumus panic".into())))
    }

    #[doc(hidden)]
    pub fn panic_for_test(&mut self) -> Result<()> {
        self.guard_mut(|_| panic!("panic untuk tes"))
    }

    #[doc(hidden)]
    pub fn max_threads_for_test(&self) -> Option<usize> {
        self.wb.eval_config().max_threads
    }
}

/// Bagian yang dipakai bersama modul lain di crate ini.
impl Engine {
    /// Satu-satunya jalan ke mesin. Setelah satu panic, semua panggilan berikutnya ditolak (M11).
    pub(crate) fn guard<T>(&self, f: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        self.check_alive()?;
        let outcome = catch_unwind(AssertUnwindSafe(|| f(self)));
        self.settle(outcome)
    }

    /// `guard` untuk operasi yang mengubah workbook.
    pub(crate) fn guard_mut<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.check_alive()?;
        let outcome = catch_unwind(AssertUnwindSafe(|| f(self)));
        self.settle(outcome)
    }

    fn check_alive(&self) -> Result<()> {
        if self.crashed.load(Ordering::Acquire) {
            return Err(EngineError::Crashed(
                "workbook ditolak karena mesin pernah panic".into(),
            ));
        }
        Ok(())
    }

    fn settle<T>(&self, outcome: std::thread::Result<Result<T>>) -> Result<T> {
        let message = match outcome {
            Ok(result) if !self.wb.is_poisoned() => return result,
            Ok(_) => "mesin menandai dirinya rusak".to_owned(),
            Err(payload) => match (
                payload.downcast_ref::<&str>(),
                payload.downcast_ref::<String>(),
            ) {
                (Some(s), _) => (*s).to_owned(),
                (_, Some(s)) => s.clone(),
                _ => "panic tanpa pesan".to_owned(),
            },
        };
        self.crashed.store(true, Ordering::Release);
        Err(EngineError::Crashed(message))
    }

    /// Nama sheet persis seperti di mesin. Penyimpan nilai mesin membedakan huruf besar, sedangkan
    /// graph-nya tidak, dan `set_value` membuat sheet yang belum ada (M9).
    pub(crate) fn sheet(&self, name: &str) -> Result<&str> {
        let engine = self.wb.engine();
        let id = engine
            .sheet_id(name)
            .ok_or_else(|| EngineError::NoSheet(name.to_owned()))?;
        Ok(engine.sheet_name(id))
    }

    /// Menghitung ulang seluruh workbook kalau ada perubahan (M4), dengan benih acak baru (M13).
    pub(crate) fn recalculate(&mut self) -> Result<()> {
        if self.dirty {
            self.seed = next_seed(self.seed);
            self.wb.set_workbook_seed(self.seed);
            self.wb.evaluate_all().map_err(internal)?;
            self.dirty = false;
        }
        Ok(())
    }

    pub(crate) fn has_formula(&self, sheet: &str, r: u32, c: u32) -> bool {
        self.formulas
            .get(sheet)
            .is_some_and(|cells| cells.contains(&(r, c)))
    }

    pub(crate) fn content_at(&self, sheet: &str, r: u32, c: u32) -> Result<Content> {
        if self.has_formula(sheet, r, c) {
            // Rumus yang belum masuk graph masih memakai teks aslinya.
            if let Some(text) = self.wb.engine().get_staged_formula_text(sheet, r, c) {
                return Self::normalize(&text).map(Content::Formula);
            }
            let text = self.wb.get_formula(sheet, r, c);
            return text.map(Content::Formula).ok_or_else(|| {
                EngineError::Internal(format!(
                    "rumus di {sheet}, baris {r}, kolom {c} hilang dari mesin"
                ))
            });
        }
        if self.wb.engine().cell_has_spill_projection(sheet, r, c) {
            return Ok(Content::Empty);
        }
        Ok(match self.value_at(sheet, r, c)? {
            Value::Empty => Content::Empty,
            value => Content::Value(value),
        })
    }

    fn value_at(&self, sheet: &str, r: u32, c: u32) -> Result<Value> {
        self.convert(
            self.wb
                .get_value(sheet, r, c)
                .unwrap_or(LiteralValue::Empty),
            sheet,
            r,
            c,
        )
    }

    fn convert(&self, value: LiteralValue, sheet: &str, r: u32, c: u32) -> Result<Value> {
        from_literal(value, self.wb.eval_config().date_system, || {
            self.wb
                .engine()
                .get_stored_cell_value(sheet, r, c)?
                .as_serial_number()
        })
    }

    fn has_plain_value(&self, sheet: &str, r: u32, c: u32) -> bool {
        !self.has_formula(sheet, r, c)
            && !self.wb.engine().cell_has_spill_projection(sheet, r, c)
            && self
                .wb
                .engine()
                .get_stored_cell_value(sheet, r, c)
                .is_some()
    }

    /// Mesin tidak membedakan rumus yang terhalang dari rumus yang meneruskan `#SPILL!` sel lain,
    /// jadi rumusnya dijalankan sekali lagi tanpa menulis ke grid.
    fn is_blocked(&self, sheet: &str, r: u32, c: u32) -> Result<bool> {
        let spill_error = Value::Error(CellError {
            code: ErrorCode::Spill,
            message: None,
        });
        if !self.has_formula(sheet, r, c) || self.value_at(sheet, r, c)? != spill_error {
            return Ok(false);
        }
        let engine = self.wb.engine();
        let (Some(id), Some((Some(ast), _))) =
            (engine.sheet_id(sheet), engine.get_cell(sheet, r, c))
        else {
            return Ok(false);
        };
        let cell = CellRef::new(id, Coord::from_excel(r, c, true, true));
        let result = Interpreter::new_with_cell(engine, sheet, cell).evaluate_ast(&ast);
        Ok(matches!(
            result.map(|v| v.into_literal()),
            Ok(LiteralValue::Array(_))
        ))
    }

    fn prepare<'a>(&self, patch: &'a CellPatch) -> Result<Prepared<'a>> {
        let sheet = self.sheet(&patch.sheet)?.to_owned();
        let (row, col) = (patch.row, patch.col);
        check_cell(row, col)?;
        let mut placement_bound = false;
        let cell = match &patch.content {
            Content::Empty => NewCell::Value(Stored::Literal(LiteralValue::Empty)),
            Content::Value(v) => {
                NewCell::Value(to_stored(v.clone(), self.wb.eval_config().date_system)?)
            }
            Content::Formula(f) => {
                placement_bound = check_formula(f)?;
                NewCell::Formula(f)
            }
        };
        Ok(Prepared {
            sheet,
            row,
            col,
            cell,
            placement_bound,
        })
    }

    fn put(&mut self, sheet: &str, r: u32, c: u32, cell: NewCell<'_>) -> Result<()> {
        self.dirty = true;
        let value = match cell {
            NewCell::Formula(text) => {
                // M2: tanpa ini rumus baru di sel lama bisa tetap kosong.
                self.wb
                    .set_value(sheet, r, c, LiteralValue::Empty)
                    .map_err(internal)?;
                // Bukan `set_formula`: di sel lama ia menolak rumus yang merujuk dirinya sendiri,
                // sedangkan jalur ini memberi `#CIRC!`.
                self.stage_formulas(sheet, r, c, vec![vec![text.to_owned()]])?;
                self.formulas
                    .entry(sheet.to_owned())
                    .or_default()
                    .insert((r, c));
                return Ok(());
            }
            NewCell::Value(value) => value,
        };
        match value {
            Stored::Literal(v) => self.wb.set_value(sheet, r, c, v).map_err(internal)?,
            Stored::Serial(tag, n) => {
                let mut one = Serials::default();
                one.push(r, c, tag as u8, n);
                one.write(&mut self.wb, sheet)?;
            }
        }
        if let Some(cells) = self.formulas.get_mut(sheet) {
            cells.remove(&(r, c));
        }
        Ok(())
    }

    /// Satu penyebaran status kotor untuk banyak edit, bukan satu per sel.
    fn batched(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.wb.engine_mut().begin_deferred_dirty();
        let result = f(self);
        self.wb.engine_mut().end_deferred_dirty();
        result
    }

    /// Menitipkan rumus ke mesin untuk di-parse saat hitung berikutnya.
    fn stage_formulas(
        &mut self,
        sheet: &str,
        r: u32,
        c: u32,
        rows: Vec<Vec<String>>,
    ) -> Result<()> {
        if !self.wb.tables().is_empty() {
            // Rumus di tabel yang masih kosong harus langsung masuk graph; mesin yang memilahnya.
            return self.wb.set_formulas(sheet, r, c, &rows).map_err(internal);
        }
        // Sama dengan `set_formulas`, tanpa menyalin setiap teks.
        let engine = self.wb.engine_mut();
        for (r, row) in (r..).zip(rows) {
            for (c, text) in (c..).zip(row) {
                engine.stage_formula_text(sheet, r, c, text);
            }
        }
        Ok(())
    }

    /// Memasukkan rumus baru ke graph sekarang juga kalau ada yang mungkin ditolak mesin. Kalau
    /// penolakan itu baru muncul saat menghitung, seluruh workbook tidak bisa dibaca lagi.
    fn check_placement(&mut self, placement_bound: bool) -> Result<()> {
        if placement_bound {
            self.wb
                .prepare_graph_all()
                .map_err(|e| EngineError::BadFormula(e.to_string()))?;
        }
        Ok(())
    }

    fn keep_old(&self, old: &mut Vec<CellPatch>, sheet: &str, row: u32, col: u32) -> Result<()> {
        let content = self.content_at(sheet, row, col)?;
        if content != Content::Empty {
            old.push(CellPatch {
                sheet: sheet.to_owned(),
                row,
                col,
                content,
            });
        }
        Ok(())
    }

    /// Menjalankan `write` atas satu blok yang isi lamanya diganti seluruhnya.
    fn replace_block(
        &mut self,
        sheet: &str,
        block: &Block,
        write: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        // Di luar ukuran sheet tidak ada isi yang perlu disimpan.
        let (rows, cols) = self.wb.sheet_dimensions(sheet).unwrap_or((0, 0));
        let mut old = Vec::new();
        for (r, c) in block.cells_within(rows, cols) {
            self.keep_old(&mut old, sheet, r, c)?;
        }
        // Rumus yang belum dihitung belum tentu termasuk ukuran sheet.
        let indexed: Vec<_> = self.formulas.get(sheet).map_or(vec![], |cells| {
            cells
                .range((block.row, 0)..)
                .take_while(|at| at.0 <= block.last_row())
                .copied()
                .collect()
        });
        for (r, c) in indexed.into_iter().filter(|&(r, c)| block.contains(r, c)) {
            if r > rows || c > cols {
                self.keep_old(&mut old, sheet, r, c)?;
            }
            if let Some(cells) = self.formulas.get_mut(sheet) {
                cells.remove(&(r, c));
            }
        }
        self.dirty = true;
        self.all_or_nothing(old, || block.cells().map(|(r, c)| (sheet, r, c)), write)
    }

    /// Mengembalikan `old` kalau `write` gagal di tengah jalan. Semua yang bisa diperiksa sudah
    /// diperiksa sebelum ini, jadi yang tersisa hanya penolakan mesin yang tidak terduga.
    fn all_or_nothing<'a, I: Iterator<Item = (&'a str, u32, u32)>>(
        &mut self,
        old: Vec<CellPatch>,
        touched: impl FnOnce() -> I,
        write: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let Err(cause) = write(self) else {
            return Ok(());
        };
        let restored = self.batched(|e| {
            for (sheet, r, c) in touched() {
                let sheet = e.sheet(sheet)?.to_owned();
                e.put(
                    &sheet,
                    r,
                    c,
                    NewCell::Value(Stored::Literal(LiteralValue::Empty)),
                )?;
            }
            old.iter().try_for_each(|p| {
                let p = e.prepare(p)?;
                e.put(&p.sheet, p.row, p.col, p.cell)
            })
        });
        if let Err(e) = restored {
            // Isinya tidak bisa dipastikan lagi. Lebih baik ditolak daripada memberi angka salah.
            self.crashed.store(true, Ordering::Release);
            return Err(EngineError::Crashed(format!(
                "{cause}; isi lama gagal dikembalikan: {e}"
            )));
        }
        Err(cause)
    }
}

/// Isi baru satu sel yang sudah lolos pemeriksaan.
enum NewCell<'a> {
    Value(Stored),
    Formula(&'a str),
}

struct Prepared<'a> {
    sheet: String,
    row: u32,
    col: u32,
    cell: NewCell<'a>,
    /// Lihat `check_formula`.
    placement_bound: bool,
}

/// Area tulis massal dengan panjang yang boleh berbeda di setiap baris.
struct Block {
    row: u32,
    col: u32,
    widths: Vec<u32>,
}

impl Block {
    fn new<T>(row: u32, col: u32, rows: &[Vec<T>]) -> Result<Self> {
        check_cell(row, col)?;
        let end = |start: u32, n: usize| {
            u32::try_from(n)
                .ok()
                .and_then(|n| start.checked_add(n.max(1) - 1))
        };
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        match (end(row, rows.len()), end(col, width)) {
            (Some(r), Some(c)) => check_cell(r, c)?,
            _ => {
                return Err(EngineError::BadAddress(
                    "area tulis melewati batas grid".into(),
                ));
            }
        }
        Ok(Self {
            row,
            col,
            widths: rows.iter().map(|r| r.len() as u32).collect(),
        })
    }

    fn last_row(&self) -> u32 {
        self.row + (self.widths.len() as u32).max(1) - 1
    }

    fn contains(&self, r: u32, c: u32) -> bool {
        let width = r
            .checked_sub(self.row)
            .and_then(|i| self.widths.get(i as usize));
        c >= self.col && width.is_some_and(|w| c - self.col < *w)
    }

    fn cells(&self) -> impl Iterator<Item = (u32, u32)> {
        self.cells_within(MAX_ROWS, MAX_COLS)
    }

    fn cells_within(&self, rows: u32, cols: u32) -> impl Iterator<Item = (u32, u32)> {
        let lines = (self.row..=rows).zip(&self.widths);
        lines.flat_map(move |(r, w)| (self.col..(self.col + w).min(cols + 1)).map(move |c| (r, c)))
    }
}

/// Sel tanggal, jam, dan durasi untuk `set_cells`.
#[derive(Default)]
struct Serials {
    rows: Vec<u32>,
    cols: Vec<u32>,
    tags: Vec<u8>,
    numbers: Vec<f64>,
}

impl Serials {
    fn push(&mut self, row: u32, col: u32, tag: u8, serial: f64) {
        self.rows.push(row);
        self.cols.push(col);
        self.tags.push(tag);
        self.numbers.push(serial);
    }

    fn write(&self, wb: &mut Workbook, sheet: &str) -> Result<()> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let batch = CellBatch {
            rows: &self.rows,
            cols: &self.cols,
            tags: &self.tags,
            numbers: &self.numbers,
            text_bytes: &[],
            text_offsets: &[],
        };
        wb.set_cells(sheet, &batch).map(drop).map_err(internal)
    }
}

fn check_cell(row: u32, col: u32) -> Result<()> {
    if (1..=MAX_ROWS).contains(&row) && (1..=MAX_COLS).contains(&col) {
        return Ok(());
    }
    Err(EngineError::BadAddress(format!(
        "baris {row}, kolom {col} di luar grid"
    )))
}

fn check_rect(rect: Rect) -> Result<()> {
    check_cell(rect.r1, rect.c1)?;
    check_cell(rect.r2, rect.c2)?;
    if rect.r1 > rect.r2 || rect.c1 > rect.c2 {
        return Err(EngineError::BadAddress("ujung area terbalik".into()));
    }
    Ok(())
}

/// Mesin menerima rumus salah di sel baru dan membuang teksnya (M10), jadi diperiksa di sini.
pub(crate) fn parse(formula: &str) -> Result<ASTNode> {
    if !formula.starts_with('=') {
        return Err(EngineError::BadFormula(format!(
            "harus diawali '=': {formula}"
        )));
    }
    formualizer_parse::parse(formula)
        .map_err(|e| EngineError::BadFormula(format!("{formula}: {e}")))
}

/// Memeriksa rumus yang akan ditulis. `true` berarti rumus itu memuat referensi "baris ini" tanpa
/// nama tabel (`[@Harga]`), yang hanya sah di dalam tabel dan baru bisa diperiksa setelah ditulis.
fn check_formula(formula: &str) -> Result<bool> {
    let (mut external, mut placement_bound) = (false, false);
    parse(formula)?.visit_refs(|reference| match reference {
        RefView::External { .. } => external = true,
        RefView::Table { name, .. } => placement_bound |= name.is_empty(),
        _ => {}
    });
    if external {
        return Err(EngineError::Unsupported(format!(
            "rumus merujuk workbook lain: {formula}"
        )));
    }
    Ok(placement_bound)
}

/// `check_formula` untuk banyak rumus. Mesin mem-parse setiap rumus sekali lagi, jadi rumus salinan
/// yang hanya berbeda nomor baris cukup diperiksa sekali di sini.
#[derive(Default)]
struct CheckedShapes {
    seen: HashMap<Vec<u8>, bool>,
    key: Vec<u8>,
}

impl CheckedShapes {
    /// Rumus yang semuanya berbeda tidak boleh menumpuk di memori.
    const MAX_SHAPES: usize = 1024;
    /// Jauh di bawah batas panjang parser, supaya jumlah digit tidak memengaruhi hasilnya.
    const MAX_LEN: usize = 1024;

    fn check(&mut self, formula: &str) -> Result<bool> {
        // Kurung siku punya aturan kutip sendiri.
        if formula.len() > Self::MAX_LEN || formula.contains('[') {
            return check_formula(formula);
        }
        shape_of(formula.as_bytes(), &mut self.key);
        if let Some(placement_bound) = self.seen.get(&self.key) {
            return Ok(*placement_bound);
        }
        let placement_bound = check_formula(formula)?;
        if self.seen.len() < Self::MAX_SHAPES {
            self.seen.insert(self.key.clone(), placement_bound);
        }
        Ok(placement_bound)
    }
}

/// Rumus dengan nomor baris setiap referensi sel yang sah diganti satu penanda. Selain itu, termasuk
/// isi tanda kutip, disalin apa adanya.
fn shape_of(formula: &[u8], out: &mut Vec<u8>) {
    out.clear();
    let mut quote = None;
    let mut i = 0;
    while i < formula.len() {
        let b = formula[i];
        let word =
            |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'$' | b'\\' | 128..);
        if quote.is_some() || !word(b) {
            match quote {
                Some(q) if q == b => quote = None,
                None if matches!(b, b'"' | b'\'') => quote = Some(b),
                _ => {}
            }
            out.push(b);
            i += 1;
            continue;
        }
        let len = formula[i..].iter().take_while(|b| word(**b)).count();
        let (text, next) = (&formula[i..i + len], formula.get(i + len));
        match row_digits(text) {
            // `LOG10(` adalah fungsi, bukan sel.
            Some(digits) if next != Some(&b'(') => {
                out.extend_from_slice(&text[..len - digits]);
                out.push(0);
            }
            _ => out.extend_from_slice(text),
        }
        i += len;
    }
}

/// Jumlah digit nomor baris kalau `text` berbentuk `A1` atau `$A$1` dengan baris di dalam grid.
fn row_digits(text: &[u8]) -> Option<usize> {
    let rest = text.strip_prefix(b"$").unwrap_or(text);
    let letters = rest.iter().take_while(|b| b.is_ascii_alphabetic()).count();
    let row = &rest[letters..];
    let row = row.strip_prefix(b"$").unwrap_or(row);
    let digits = std::str::from_utf8(row)
        .ok()
        .filter(|_| row.iter().all(u8::is_ascii_digit))?;
    let in_grid = digits
        .parse()
        .is_ok_and(|n: u32| (1..=MAX_ROWS).contains(&n));
    ((1..=3).contains(&letters) && in_grid && row[0] != b'0').then_some(row.len())
}

pub(crate) fn internal(error: impl fmt::Display) -> EngineError {
    EngineError::Internal(error.to_string())
}

fn initial_seed() -> u64 {
    // Tanpa sumber acak sistem, pengacak HashMap masih membedakan antar-Engine.
    getrandom::u64().unwrap_or_else(|_| RandomState::new().build_hasher().finish())
}

/// SplitMix64.
fn next_seed(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jalan pintas `CheckedShapes` tidak boleh meloloskan rumus yang ditolak parser.
    #[test]
    fn bentuk_rumus_sama_dengan_periksa_penuh() {
        let pola = [
            "=A#*2",
            "=$A$#+B#:C9",
            "=SUM(A9:A#)",
            "=LOG#(2)",
            "=LOG#",
            "=1E#",
            "=1.5E#+A1",
            "=ABCD#",
            "=XFE#",
            "=R#C#",
            "=A#B",
            "=A#.B",
            "=A#_B",
            "=\"A#",
            "=\"A#\"&A#",
            "=\"a\"\"A#\"\"b\"",
            "='S#'!A#",
            "='S''#'!A#",
            "=S#!A#",
            "=A#!B#",
            "=A##",
            "=A# A#",
            "=A#A",
            "=é#",
            "=#:#",
            "={#,2}",
            "=T[#]",
            "=[#]S!A1",
            "=A#(",
            "=(A#",
            "=A#%",
            "=A#:A",
        ];
        let baris = [
            "1",
            "2",
            "9",
            "10",
            "400",
            "1048576",
            "1048577",
            "0",
            "01",
            "99999999999",
            "",
        ];
        let lengkap = pola.iter().flat_map(|p| baris.map(|b| p.replace('#', b)));
        let mut shapes = CheckedShapes::default();
        for rumus in lengkap {
            assert_eq!(
                shapes.check(&rumus).ok(),
                check_formula(&rumus).ok(),
                "{rumus}"
            );
        }
        for (a, b) in [("=A1*2", "=A99*2"), ("=$B$7", "=$B$1048576")] {
            let mut shapes = CheckedShapes::default();
            shapes.check(a).unwrap();
            shapes.check(b).unwrap();
            assert_eq!(shapes.seen.len(), 1, "{a} dan {b}");
        }
    }

    /// Penyimpanan `preserve` nanti membutuhkan benih dan jam yang sama dengan hitung terakhir.
    #[test]
    fn benih_dan_jam_hitung_terakhir() {
        use formualizer_eval::traits::EvaluationContext;
        let mut e = Engine::new(EngineOptions::default());
        e.write_formulas(
            "Sheet1",
            1,
            1,
            vec![vec!["=RAND()".into(), "=NOW()".into()]],
        )
        .unwrap();
        let area = Rect {
            r1: 1,
            c1: 1,
            r2: 1,
            c2: 2,
        };
        let lama = e.values("Sheet1", area).unwrap();
        let (benih, jam) = (e.seed, e.wb.engine().clock().now());
        assert_eq!(
            LiteralValue::DateTime(jam).as_serial_number(),
            match lama[0][1] {
                Value::Date(d) => Some(d.serial),
                _ => None,
            }
        );
        assert_eq!(e.values("Sheet1", area).unwrap(), lama);
        assert_eq!(e.seed, benih);

        let mut salinan = Engine::new(EngineOptions::default());
        salinan
            .write_formulas("Sheet1", 1, 1, vec![vec!["=RAND()".into()]])
            .unwrap();
        salinan.wb.set_workbook_seed(benih);
        salinan.wb.evaluate_all().unwrap();
        assert_eq!(salinan.value_at("Sheet1", 1, 1).unwrap(), lama[0][0]);
    }
}

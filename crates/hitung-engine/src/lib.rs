//! Pembungkus Formualizer untuk Hitung.
//!
//! Semua perilaku berbahaya mesin ditutup di sini, dan tipe Formualizer tidak keluar dari crate ini.
//! Baris dan kolom selalu mulai dari 1. Kode M/F/B di komentar merujuk ke
//! `docs/superpowers/reports/2026-12-23-riset-0.1.md`.

mod engine;
mod value;

pub use engine::{
    CellPatch, Content, Engine, EngineError, EngineOptions, MAX_COLS, MAX_ROWS, Rect, Result,
    SpillRole,
};
pub use value::{CellError, DateKind, DateValue, ErrorCode, Value};

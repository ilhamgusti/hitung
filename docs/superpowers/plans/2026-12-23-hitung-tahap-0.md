# Hitung Tahap 0 (Pembuktian) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Menjawab tujuh pertanyaan di bagian 12 desain dengan bukti yang bisa dijalankan ulang, lalu melaporkan mana bagian desain yang tetap dan mana yang berubah.

**Architecture:** Satu crate Rust sekali pakai di `spikes/tahap0` memanggil Formualizer langsung untuk undo, rumus array, `LAMBDA` bernama, dan file XLSX. Skrip Node di `spikes/tahap0/bench` mengukur memori dan waktu. Skrip shell membangun WASM lengkap dan `lite` dari clone Formualizer v0.18.0. Kode ini tidak menjadi kode produk.

**Tech Stack:** Rust 1.100.1 (mise), Formualizer 0.18.0, Node 24, wasm-pack, Binaryen, Python lewat `uv` dengan openpyxl.

**Spec:** `docs/superpowers/specs/2026-12-22-hitung-design.md`

**Cakupan:** hanya tahap 0. Rencana rilis 0.1 ditulis setelah laporan tahap ini disetujui, karena jawaban nomor 1, 2, dan 6 menentukan bentuk `hitung-engine` dan riwayat undo.

## Global Constraints

- Versi Formualizer persis `=0.18.0`. Clone sumbernya di commit `8acc18ce5fe973333daad9ff05ecac34b98c2b56`.
- Source HyperFormula tidak dibuka dan kodenya tidak dipakai.
- Changelog dan undo bawaan Formualizer dimatikan (`enable_changelog = false`, default-nya).
- Tes menyatakan perilaku yang diinginkan. **Tes yang gagal karena Formualizer adalah temuan:** jangan ubah harapannya. Beri `#[ignore = "temuan: <gejala>"]`, catat di `HASIL.md`, dan lanjutkan. Tes yang gagal karena kode pembuktian harus diperbaiki.
- `HASIL.md` mencatat perintah, angka, tanggal, dan mesin. Hal yang tidak diuji ditulis "tidak diuji".
- Perintah pengukuran dijalankan sendirian, masing-masing sekitar satu menit. Build dibatasi `CARGO_BUILD_JOBS=2` karena RAM Raspberry Pi sering hampir penuh.
- Repo GitHub publik, lisensi MIT (keputusan pemilik, 23 Desember 2026). Pekerjaan dilakukan di branch `tahap-0`. Merge ke `main` menunggu pemilik.

## Review Focus

1. Baris yang dihapus dirujuk rumus di sheet lain: rumus menjadi `#REF!`, lalu undo mengembalikan teks dan nilainya (Task 2).
2. Setelah undo, sel sumber diubah: rumus ikut berubah dengan benar, bukan membaca sel tetangga seperti #303 (Task 2).
3. Undo di sheet yang punya hasil spill: sel spill tidak ditulis ulang sebagai angka biasa, yang akan memblokir spill (Task 2).
4. Nama sheet memakai spasi, seperti `'Data Gaji'`: undo dan rujukannya tetap benar (Task 2).
5. `ARRAYFORMULA` pada range yang memuat sel kosong: jumlah baris hasil tetap sama (Task 3).

## Struktur file

| File | Tugas |
|---|---|
| `.gitignore`, `mise.toml` | Repo dan versi Rust |
| `spikes/tahap0/Cargo.toml` | Crate terpisah dengan `[workspace]` kosong sendiri |
| `spikes/tahap0/src/lib.rs` | `Snapshot`, `capture`, `rebuild` |
| `spikes/tahap0/src/undo.rs` | `Edit`, `UndoStep`, `apply`, `undo` |
| `spikes/tahap0/src/bin/ukur_undo.rs` | Waktu undo di 100 ribu rumus |
| `spikes/tahap0/src/bin/simpan.rs` | Menyimpan dengan `rebuild` atau `preserve` |
| `spikes/tahap0/tests/{snapshot,undo,rumus}.rs` | Bukti nomor 1, 2, 6 |
| `spikes/tahap0/xlsx/{buat.py,banding.py}` | File contoh dan pembanding, nomor 3 |
| `spikes/tahap0/bench/bench.mjs` | Memori dan waktu, nomor 5 |
| `spikes/tahap0/wasm/{build.sh,cek.cjs}` | Ukuran WASM, nomor 4 dan 7 |
| `spikes/tahap0/HASIL.md` | Catatan mentah, satu judul per pertanyaan |
| `docs/superpowers/reports/2026-12-23-tahap-0.md` | Laporan akhir |

---

### Task 1: Repo, crate, dan snapshot workbook

**Files:** Create `.gitignore`, `mise.toml`, `spikes/tahap0/Cargo.toml`, `spikes/tahap0/src/lib.rs`, `spikes/tahap0/HASIL.md`. Test: `spikes/tahap0/tests/snapshot.rs`

**Interfaces:**
- Produces:
  - `pub enum Cell { Formula(String), Literal(LiteralValue) }`
  - `pub type Key = (String, u32, u32)` (sheet, baris, kolom, mulai dari 1)
  - `pub struct Snapshot { pub sheets: Vec<String>, pub cells: BTreeMap<Key, Cell>, pub names: BTreeMap<String, RangeAddress> }`
  - `pub fn new_book() -> Workbook`, konfigurasi `WorkbookConfig::interactive()`
  - `pub fn capture(wb: &Workbook) -> Snapshot`
  - `pub fn rebuild(s: &Snapshot) -> Result<Workbook, IoError>`, sudah dihitung
  - `pub fn values(wb: &Workbook) -> BTreeMap<Key, String>`, termasuk hasil rumus dan spill

- [ ] **Step 1: Siapkan repo**

```bash
cd hitung
git init -b main
printf 'target/\nnode_modules/\n*.wasm\nspikes/tahap0/xlsx/out/\nspikes/tahap0/wasm/src/\nspikes/tahap0/wasm/out/\n' > .gitignore
printf '[tools]\nrust = "1.100.1"\n' > mise.toml
mise trust mise.toml && mise install
rustc --version          # rustc 1.100.1
git add .gitignore mise.toml docs && git commit -m "docs: desain Hitung dan rencana tahap 0"
```

- [ ] **Step 2: Buat `spikes/tahap0/Cargo.toml`**

```toml
[package]
name = "tahap0"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
formualizer-workbook = "=0.18.0"
formualizer-eval = "=0.18.0"
formualizer-common = "=4.5.0"
formualizer-parse = "=4.5.0"

[profile.dev]
opt-level = 1
```

- [ ] **Step 3: Tulis tes yang gagal, `tests/snapshot.rs`**

```rust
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
```

- [ ] **Step 4: Jalankan, pastikan gagal**

Run: `cd spikes/tahap0 && CARGO_BUILD_JOBS=2 cargo test --test snapshot`
Expected: gagal compile, `new_book` tidak ditemukan.

- [ ] **Step 5: Implementasikan `src/lib.rs`**

  - `capture` memindai `sheet_names()` × `sheet_dimensions()`. Urutan keputusan per sel: `get_formula` ada → `Formula`; `engine().cell_has_spill_projection(sheet, row, col)` → lewati; nilai selain `Empty` → `Literal`.
  - Named range diambil dari `engine().named_ranges_iter()` dan `named_range_address(name)`. Cukup cakupan workbook.
  - `values` memakai bentuk teks: `Int` dan `Number` sama-sama `format!("{}", f64)`, semua `Error` menjadi `#ERROR`, dan `Empty` tidak dimasukkan. Jenis error sengaja disamakan: nama yang selnya terhapus tidak punya alamat, jadi `rebuild` bisa memberi `#NAME?` di tempat `#REF!`.
  - `rebuild` membuat semua sheet dulu, lalu nilai, named range, rumus, dan `evaluate_all()`. Sheet bawaan yang tidak ada di `sheets` dihapus.

- [ ] **Step 6: Jalankan, pastikan lulus**

Run: `CARGO_BUILD_JOBS=2 cargo test --test snapshot`
Expected: `1 passed`

- [ ] **Step 7: Commit**

`HASIL.md` diawali tanggal, `uname -m`, versi Rust, dan judul kosong untuk pertanyaan 1 sampai 7.

```bash
git add spikes && git commit -m "spike: snapshot dan rebuild workbook"
```

---

### Task 2: Sisip/hapus baris dan undo (pertanyaan 1)

**Files:** Create `spikes/tahap0/src/undo.rs`, `spikes/tahap0/src/bin/ukur_undo.rs`. Modify `src/lib.rs` (`pub mod undo;`), `HASIL.md`. Test: `tests/undo.rs`

**Interfaces:**
- Consumes: `Snapshot`, `Cell`, `Key`, `new_book`, `capture`, `rebuild`, `values`
- Produces:
  - `pub enum Edit { InsertRows { sheet: String, before: u32, count: u32 }, DeleteRows { sheet: String, start: u32, count: u32 }, InsertCols { sheet: String, before: u32, count: u32 }, DeleteCols { sheet: String, start: u32, count: u32 }, SetValue { key: Key, value: LiteralValue }, SetFormula { key: Key, formula: String } }`
  - `pub struct UndoStep { pub edit: Edit, pub before: Snapshot }`
  - `pub fn apply(wb: &mut Workbook, edit: Edit) -> Result<UndoStep, String>`, menghitung ulang setelah edit
  - `pub fn undo(wb: &mut Workbook, step: UndoStep) -> Result<(), String>`, menghitung ulang setelah undo

- [ ] **Step 1: Tulis tes yang gagal, `tests/undo.rs`**

Fixture `buku()`: sheet `Data Gaji` dengan A1:A6 = 10, 20, 30, 40, 50, 60, dan B1:B6 `=A{r}*2`. Sheet `Ringkas` dengan A1 `='Data Gaji'!A3*2`, A2 `=SUM('Data Gaji'!A2:A5)`, A3 `=TOTAL_GAJI`, C1 `=SEQUENCE(3)`. Named range `TOTAL_GAJI` = `'Data Gaji'!A6`.

Pembantu yang dipakai semua tes:

```rust
fn bolak_balik(wb: &mut Workbook, edits: Vec<Edit>) {
    let (awal, nilai_awal) = (capture(wb), values(wb));
    let mut langkah = vec![];
    for e in edits {
        langkah.push(apply(wb, e).unwrap());
        // hasil bertahap harus sama dengan workbook yang dibangun dari nol
        assert_eq!(values(wb), values(&rebuild(&capture(wb)).unwrap()));
    }
    while let Some(l) = langkah.pop() { undo(wb, l).unwrap(); }
    assert_eq!(capture(wb), awal);
    assert_eq!(values(wb), nilai_awal);
    // sel sumber yang diubah setelah undo tetap sampai ke pembacanya (#303)
    for r in 1..=6 {
        wb.set_value("Data Gaji", r, 1, V::Number(1000.0 + r as f64)).unwrap();
        wb.evaluate_all().unwrap();
        assert_eq!(values(wb), values(&rebuild(&capture(wb)).unwrap()));
    }
}
```

Tes, masing-masing dimulai dari `buku()`:

| Nama tes | Edit | Pemeriksaan tambahan |
|---|---|---|
| `sisip_baris_menggeser_rujukan` | InsertRows `Data Gaji` before 1 count 2 | Setelah edit, `Ringkas!A1` = `60`, dan rumusnya memuat `A5` |
| `hapus_baris_yang_dirujuk` | DeleteRows `Data Gaji` start 3 count 1 | Setelah edit, teks rumus `Ringkas!A1` memuat `#REF!`, dan `Ringkas!A2` = `110` |
| `hapus_ujung_range` | DeleteRows `Data Gaji` start 5 count 2 | Setelah edit, `Ringkas!A2` = `90`, dan `Ringkas!A3` = `#ERROR` |
| `kolom_sisip_dan_hapus` | InsertCols before 1 count 1, lalu DeleteCols start 2 count 1 | |
| `spill_tetap_hidup` | InsertRows `Ringkas` before 2 count 1 | Setelah undo, `Ringkas!C3` = `3` dan bukan isi pengguna di `capture` |
| `rumus_di_sel_baru_ter_undo` (#412) | SetFormula `Data Gaji!D1` `=A1+A2` | Setelah undo, `D1` tidak ada di `capture` |
| `acak_200_kali` | 200 putaran, 8 edit acak dari semua jenis | LCG dengan seed tetap 1 sampai 200, dicetak saat gagal. Baris 1–8, kolom 1–4, count 1–2. `SetFormula` hanya di kolom 3–4 dengan `=A{r}+1`, supaya tidak ada rujukan melingkar |

`capture(wb) == awal` butuh `#[derive(PartialEq, Debug, Clone)]` di `Snapshot` dan `Cell`.

- [ ] **Step 2: Jalankan, pastikan gagal**

Run: `CARGO_BUILD_JOBS=2 cargo test --test undo`
Expected: gagal compile, `tahap0::undo` tidak ditemukan.

- [ ] **Step 3: Implementasikan `src/undo.rs`**

`apply` mengambil `capture`, menjalankan edit lewat `wb.engine_mut().insert_rows(...)` dan sejenisnya (posisi mulai dari 1), atau `wb.set_value`/`set_formula`, lalu `evaluate_all`. Algoritma `undo`:

1. Jalankan operasi kebalikan untuk edit struktural. `SetValue` dan `SetFormula` tidak punya langkah ini.
2. Ambil `capture` sekarang, lalu bandingkan dengan `before`.
3. Kosongkan (`LiteralValue::Empty`) sel yang ada sekarang tapi tidak ada di `before`.
4. Pulihkan named range yang berbeda dengan `update_named_range`, atau `define_named_range` kalau hilang. Hapus yang tidak ada di `before`.
5. Tulis ulang hanya sel yang berbeda: nilai dulu, lalu rumus.
6. `evaluate_all`.

- [ ] **Step 4: Jalankan semua tes**

Run: `CARGO_BUILD_JOBS=2 cargo test --test undo`
Expected: `7 passed`. Kegagalan mengikuti aturan temuan di Global Constraints.

- [ ] **Step 5: Ukur di 100 ribu rumus**

`ukur_undo.rs`: 50.000 baris, kolom A angka, B `=A{r}*2`, C `=B{r}+A{r}`, diisi lewat `set_values` dan `set_formulas`. Setelah `DeleteRows` start 2 count 1, cetak satu baris JSON: `capture_ms`, `apply_ms` (tanpa capture), `undo_ms`, `rebuild_ms`, `sel_ditulis_ulang`.

Run: `CARGO_BUILD_JOBS=2 cargo build --release --bin ukur_undo && for i in 1 2 3; do ./target/release/ukur_undo; done`
Expected: tiga baris JSON. Masukkan median ke `HASIL.md`.

- [ ] **Step 6: Catat keputusan nomor 1 dan commit**

- Semua tes lulus → undo dengan operasi kebalikan dan pemulihan sel yang berbeda.
- Tes struktural gagal, tapi `rebuild` benar → undo struktural memakai `rebuild` dari snapshot, dengan `rebuild_ms` sebagai biayanya.
- Pemeriksaan "bertahap sama dengan dari nol" gagal **sebelum** undo → sisip/hapus Formualizer sendiri salah. Buat contoh terkecil dan laporkan sebagai penghalang.

```bash
git add spikes && git commit -m "spike: undo sisip dan hapus baris"
```

---

### Task 3: `ARRAYFORMULA` dan `LAMBDA` bernama (pertanyaan 2 dan 6)

**Files:** Modify `spikes/tahap0/HASIL.md`. Test: `spikes/tahap0/tests/rumus.rs`

**Interfaces:**
- Consumes: `new_book`, `values`
- Produces: keputusan nomor 2 dan 6 di `HASIL.md`

- [ ] **Step 1: Tulis tes `ARRAYFORMULA`**

Daftarkan lewat `wb.register_custom_function("ARRAYFORMULA", CustomFnOptions { min_args: 1, max_args: Some(1), ..Default::default() }, handler)`. Handler mengembalikan `args[0].clone()`. Data: A1:A3 = 1, 2, 3; B1:B3 = 10, 20, 30; A4 kosong. Rumus ditulis di D1 workbook baru.

| Nama tes | Rumus | Harapan |
|---|---|---|
| `af_if` | `=ARRAYFORMULA(IF(A1:A3>1,"ya","tidak"))` | D1:D3 = `tidak`, `ya`, `ya` |
| `af_kali` | `=ARRAYFORMULA(A1:A3*B1:B3)` | D1:D3 = `10`, `40`, `90` |
| `af_sum` | `=SUM(ARRAYFORMULA(A1:A3*B1:B3))` | D1 = `140`, D2 kosong |
| `af_kosong` | `=ARRAYFORMULA(IF(A1:A4="","kosong",A1:A4*2))` | D1:D4 = `2`, `4`, `6`, `kosong` |
| `af_dihitung_ulang` | `af_kali`, lalu A2 menjadi 5 | D2 = `100` |
| `tanpa_pembungkus` | `=IF(A1:A3>1,"ya","tidak")` | D1:D3 = `tidak`, `ya`, `ya` |

`tanpa_pembungkus` membuktikan jalan cadangan: `ARRAYFORMULA(x)` ditulis ulang menjadi `x`.

- [ ] **Step 2: Tulis tes `LAMBDA` bernama**

Definisikan nama lewat `wb.engine_mut().define_name("DISKON", NamedDefinition::Formula { ast, dependencies: vec![], range_deps: vec![] }, NameScope::Workbook)`. `ast` berasal dari `formualizer_parse::parser::parse("=LAMBDA(harga,persen,harga*(1-persen))")`. Tipe nama ada di `formualizer_eval::engine::named_range`.

| Nama tes | Isi | Harapan |
|---|---|---|
| `lambda_bernama` | A1 = 100, B1 `=DISKON(A1,10%)` | B1 = `90` |
| `lambda_bernama_dihitung_ulang` | lalu A1 = 200 | B1 = `180` |
| `lambda_bernama_didefinisikan_belakangan` | B1 ditulis sebelum nama ada | B1 = `90` |
| `lambda_disisipkan` | B1 `=LAMBDA(harga,persen,harga*(1-persen))(A1,10%)` | B1 = `90` (jalan cadangan) |
| `lambda_bernama_lewat_xlsx` | `to_xlsx_bytes()`, lalu buka dengan `NativeXlsxAdapter::open_bytes` dan `Workbook::from_reader(adapter, LoadStrategy::EagerAll, WorkbookConfig::interactive())`, hitung ulang | B1 = `90` |

- [ ] **Step 3: Jalankan**

Run: `CARGO_BUILD_JOBS=2 cargo test --test rumus`
Expected: hasil per tes, tanpa error compile. `tanpa_pembungkus` dan `lambda_disisipkan` harus lulus. Kalau salah satunya gagal, jalan cadangannya tidak berlaku dan desain harus dibahas ulang.

- [ ] **Step 4: Catat keputusan dan commit**

- Nomor 2: semua `af_*` lulus → fungsi kustom. Selain itu → tulis ulang rumus.
- Nomor 6: semua `lambda_bernama*` lulus → pakai nama asli. Selain itu → sisipkan isi `LAMBDA`. Kalau hanya `lambda_bernama_lewat_xlsx` yang gagal, catat bahwa ekspor nama rumus perlu dibuat Hitung.

```bash
git add spikes && git commit -m "spike: ARRAYFORMULA dan LAMBDA bernama"
```

---

### Task 4: Yang hilang di mode `rebuild` (pertanyaan 3)

**Files:** Create `spikes/tahap0/xlsx/buat.py`, `spikes/tahap0/xlsx/banding.py`, `spikes/tahap0/src/bin/simpan.rs`. Modify `HASIL.md`

**Interfaces:**
- Produces: `simpan <rebuild|preserve> <masuk.xlsx> <keluar.xlsx>` dan `banding.py <asli.xlsx> <hasil.xlsx>`

- [ ] **Step 1: Buat file contoh dengan `buat.py <keluar.xlsx>`**

Memakai openpyxl, dua sheet (`Data`, `Ringkasan`), dan memuat tepat satu dari tiap hal ini: nilai, teks, boolean, tanggal, rumus, rumus antar-sheet, named range, tabel, format angka, font tebal, warna isi, border, lebar kolom, tinggi baris, baris tersembunyi, sel merge, freeze panes, format kondisional, validasi data, komentar, hyperlink, chart batang, gambar PNG kecil, area cetak, dan proteksi sheet.

- [ ] **Step 2: Buat `banding.py`**

Membuka kedua file dengan openpyxl dan mencetak tabel Markdown `| Fitur | Asli | Hasil | Status |`, satu baris per hal di Step 1. Status: `utuh`, `berubah`, atau `hilang`. Setelah itu, cetak daftar part ZIP yang hilang, baru, atau berbeda isinya.

- [ ] **Step 3: Periksa pembandingnya**

```bash
cd spikes/tahap0/xlsx && mkdir -p out
uv run --with openpyxl==3.1.5 --with pillow python buat.py out/asli.xlsx
uv run --with openpyxl==3.1.5 --with pillow python banding.py out/asli.xlsx out/asli.xlsx
```
Expected: semua baris `utuh`, dan tidak ada part yang berbeda.

- [ ] **Step 4: Buat `simpan.rs` dan jalankan kedua mode**

`rebuild`: `NativeXlsxAdapter::open_bytes` → `Workbook::from_reader` → `Data!A2` menjadi 123 → `evaluate_all` → `to_xlsx_bytes`. `preserve`: `Workbook::open_preserving(bytes, XlsxRecalculateOptions::default())` → perubahan yang sama → `evaluate_all` → `save_preserving(path)`.

```bash
cd .. && CARGO_BUILD_JOBS=2 cargo build --bin simpan
for m in rebuild preserve; do
  ./target/debug/simpan $m xlsx/out/asli.xlsx xlsx/out/$m.xlsx &&
  uv run --with openpyxl==3.1.5 --with pillow python xlsx/banding.py xlsx/out/asli.xlsx xlsx/out/$m.xlsx
done
```
Expected: dua tabel. Untuk `preserve`, hanya nilai `Data!A2` dan hasil rumus yang boleh berubah. Kalau `preserve` menolak file, catat pesan dan fitur penyebabnya, lalu ulangi tanpa fitur itu.

- [ ] **Step 5: Catat dan commit**

Salin kedua tabel ke `HASIL.md`. Catat bahwa file contoh dibuat openpyxl, dan file dari Excel asli tidak diuji.

```bash
git add spikes && git commit -m "spike: isi file yang bertahan di rebuild dan preserve"
```

---

### Task 5: Memori dan waktu untuk rumus yang berbeda-beda (pertanyaan 5)

**Files:** Create `spikes/tahap0/bench/bench.mjs`, `spikes/tahap0/bench/package.json`. Modify `HASIL.md`

**Interfaces:**
- Produces: `node --expose-gc bench.mjs <fz|hf> <salinan|unik> <N>`, mencetak satu baris JSON: `eng`, `pola`, `N`, `buildMs`, `editTopMs`, `editLastMs`, `rssMB`, `peakMB`, `hasil`

- [ ] **Step 1: Buat bench**

Dependensi persis `formualizer` 0.18.0 dan `hyperformula` 3.5.0, `"type": "module"`. HyperFormula hanya dipanggil lewat API publiknya, sebagai pembanding angka. Data: A = `i%97+1`, B = `i%13+1`.

- `salinan`: C `=A{i}*B{i}`, D `=D{i-1}+C{i}` (baris 1: `=C1`). Sama dengan bagian 14 desain.
- `unik`: D sama seperti di atas. C bergantung `i%4`, dengan konstanta `i` supaya tidak ada dua rumus yang sama:
  - 0: `=A{i}*{i}.5+B{i}`
  - 1: `=IF(A{i}>B{i},A{i}+{i},B{i}-{i})`
  - 2: `=SUM(A{max(1,i-9)}:A{i})+{i}`
  - 3: `=ROUND(A{i}/B{i},2)+{i}`

Edit: A1 dan A{N}, masing-masing lima kali, ambil median. `hasil` adalah nilai akhir D{N}.

- [ ] **Step 2: Uji cepat, kedua mesin harus sepakat**

```bash
cd spikes/tahap0/bench && npm install
for p in salinan unik; do for e in fz hf; do node --expose-gc bench.mjs $e $p 1000; done; done
```
Expected: `hasil` sama untuk `fz` dan `hf` pada tiap pola, dengan toleransi relatif 1e-9.

- [ ] **Step 3: Ukur**

```bash
for p in salinan unik; do for e in fz hf; do for i in 1 2 3; do
  timeout 60 node --expose-gc bench.mjs $e $p 200000 || echo "{\"eng\":\"$e\",\"pola\":\"$p\",\"gagal\":true}"
done; done; done | tee /dev/stderr > hasil.jsonl
```
Expected: 12 baris. `gagal` berarti lewat 60 detik atau crash, dan dicatat apa adanya.

- [ ] **Step 4: Catat dan commit**

Tabel median per mesin dan pola di `HASIL.md`, plus rasio `unik`/`salinan` untuk memori dan waktu bangun. Rasio memori Formualizer di atas 2 dilaporkan sebagai risiko baru untuk bagian 14.

```bash
git add spikes && git commit -m "spike: biaya rumus unik dibanding salinan"
```

---

### Task 6: Ukuran WASM lengkap dan `lite` (pertanyaan 4 dan 7)

**Files:** Create `spikes/tahap0/wasm/build.sh`, `spikes/tahap0/wasm/cek.cjs`, `spikes/tahap0/wasm/lite.patch`. Modify `HASIL.md`

**Interfaces:**
- Produces: `build.sh <full|full-z|lite>`, menghasilkan `wasm/out/<varian>/` dan mencetak `varian raw gzip brotli` dalam byte

- [ ] **Step 1: Periksa RAM dan pasang alat**

```bash
free -m                                   # kolom available
rustup target add wasm32-unknown-unknown --toolchain 1.100.1
cargo install wasm-pack --locked
```
Kalau `available` di bawah 4000 MB, atau build mati karena kehabisan memori, **berhenti dan tanya pemilik**: tutup program lain, build di Mac, atau pakai GitHub Actions. Jangan mematikan proses yang bukan milik rencana ini.

- [ ] **Step 2: Siapkan sumber dan patch**

Clone `https://github.com/PSU3D0/formualizer` ke `wasm/src`, checkout commit di Global Constraints, lalu set `MISE_TRUSTED_CONFIG_PATHS` ke folder itu dan `RUSTUP_TOOLCHAIN=1.100.1`. `lite.patch` hanya mengubah pendaftaran fungsi:

- `crates/formualizer-eval/src/builtins/mod.rs`, `register_all_builtins`: hapus baris `database`, `engineering`, dan `financial`.
- `crates/formualizer-eval/src/builtins/stats/mod.rs`, `register_builtins`: hapus `legacy::register_builtins()` dan semua pendaftaran mulai komentar `// Covariance and correlation functions`, **kecuali** `AverageAFn`, `MaxAFn`, `MinAFn`, `StdevAFn`, `StdevPAFn`, `VarAFn`, dan `VarPAFn`. Hapus juga `ForecastLinearFn` dan `LinestFn`.

- [ ] **Step 3: Tulis `cek.cjs`**

Memuat paket hasil `--target nodejs`, menulis rumus, menghitung, dan membandingkan dengan `assert`:

| Rumus | `full`, `full-z` | `lite` |
|---|---|---|
| `=SUM(1,2,3)` | 6 | 6 |
| `=XLOOKUP(2,{1,2,3},{10,20,30})` | 20 | 20 |
| `=MEDIAN(1,5,9)` | 5 | 5 |
| `=TEXT(0.5,"0%")` | `50%` | `50%` |
| `=ROUND(PMT(0.01,12,-1000),2)` | 88.85 | `#NAME?` |
| `=NORM.S.DIST(0,TRUE)` | 0.5 | `#NAME?` |
| `=BIN2DEC("101")` | 5 | `#NAME?` |

- [ ] **Step 4: Tulis `build.sh`**

Dari `bindings/wasm`, dengan `CARGO_BUILD_JOBS=2`:

- `full`: `wasm-pack build --target nodejs --release --no-opt`
- `full-z`: sama, dengan `CARGO_PROFILE_RELEASE_OPT_LEVEL=z`
- `lite`: patch diterapkan, `CARGO_PROFILE_RELEASE_OPT_LEVEL=z`, dan `-- --no-default-features --features console_panic,json`. Patch dilepas setelah selesai, termasuk saat build gagal (`trap`).

Lalu untuk semua varian: `npx --yes -p binaryen wasm-opt -Oz --all-features` pada file `_bg.wasm`, `node cek.cjs <varian>`, `gzip -9`, dan `brotli -q 11`.

- [ ] **Step 5: Bangun satu per satu**

Run: `for v in full full-z lite; do ./build.sh $v || break; done`, di latar belakang.
Expected: tiga baris ukuran, dan `cek.cjs` lulus untuk ketiganya. Catat ukuran npm 0.18.0 sebagai pembanding: 15,2 MB, gzip 4,7 MB, brotli 3,6 MB.

- [ ] **Step 6: Catat keputusan dan commit**

- Nomor 4: varian terkecil yang lulus `cek.cjs`. Kalau `full-z` dipilih, waktu hitungnya wajib diukur di tahap 2.
- Nomor 7: `lite` lolos kalau brotli-nya paling besar setengah dari `full-z`. Kalau tidak, `lite` dikeluarkan dari rilis 0.3. Bandingkan dengan `full-z` supaya optimasinya sama.

```bash
git add spikes && git commit -m "spike: ukuran WASM lengkap dan lite"
```

---

### Task 7: Laporan dan pembaruan desain

**Files:** Create `docs/superpowers/reports/2026-12-23-tahap-0.md`. Modify `docs/superpowers/specs/2026-12-22-hitung-design.md`

**Interfaces:**
- Consumes: `HASIL.md` dari Task 2 sampai 6
- Produces: dasar untuk rencana rilis 0.1

- [ ] **Step 1: Jalankan ulang semua tes Rust**

Run: `cd spikes/tahap0 && CARGO_BUILD_JOBS=2 cargo test --no-fail-fast`
Expected: hasilnya sama dengan `HASIL.md`. Jumlah tes yang di-`ignore` sama dengan jumlah temuan.

- [ ] **Step 2: Tulis laporan, paling panjang dua halaman**

Urutannya: tabel tujuh pertanyaan (`Pertanyaan | Jawaban | Bukti | Akibat pada desain`), temuan bug beserta contoh terkecilnya, hal yang tidak diuji, dan keputusan yang perlu diambil pemilik.

- [ ] **Step 3: Perbarui desain**

Ubah bagian 4, 6, 7, 8, 9, 11, dan 14 hanya kalau buktinya berbeda dari isinya. Ganti kalimat "Belum diuji dengan menjalankannya" di bagian 4 dengan tautan ke laporan. Perubahan pada hal yang sudah disetujui ditandai **[usulan]**.

- [ ] **Step 4: Commit, lalu berhenti**

```bash
git add docs && git commit -m "docs: laporan tahap 0 dan pembaruan desain"
```

Sampaikan laporan ke pemilik. Rencana rilis 0.1 dan kode produk menunggu persetujuannya. `spikes/tahap0` dihapus saat rilis 0.1 selesai, setelah kasus ujinya dipindahkan.

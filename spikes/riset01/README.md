# Uji coba riset 0.1

Sekali pakai, dihapus bersama `spikes/tahap0` di akhir rilis 0.1. Hasilnya ada di
[`riset-0.1.md`](../../docs/superpowers/reports/2026-12-23-riset-0.1.md).

Untuk menjalankan: salin file `.rs` ke `spikes/tahap0/tests/`, ganti `probe_engine`, `probe_xlsx`, atau
`probe_fungsi` dengan `tahap0`, lalu `cargo test --test NAMA -- --nocapture`. Uji `file/` membaca contoh
dari `contoh/in/`, yang dibuat `raw*.py` (butuh openpyxl). `ops.rs`, `kustom.rs`, `nama.rs`, dan
`lanjut.rs` memuat tes yang gagal: sebagian sengaja memicu panic mesin, sebagian memakai nama yang ditolak.

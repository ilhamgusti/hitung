# Hasil mentah tahap 0

23 Desember 2026 · Raspberry Pi 5 (aarch64), mesin juga dipakai proses lain · rustc 1.100.1 (20ddd0171 2026-11-25) · Formualizer 0.18.0

Load mesin 12 sampai 14 di 4 core selama pengukuran, jadi angka waktu lebih lambat dari mesin yang senggang. Bandingkan antarbaris, bukan dengan bagian 14 desain.

## 1. Sisip/hapus dan undo

`cargo test --test undo`, dan `SEED_AWAL`/`SEED_AKHIR` untuk seed 1 sampai 1000: 1000 dari 1000 urutan (8 edit per urutan) lulus.

Tes itu membandingkan mesin dengan hasil `rebuild` atas isi mesin sendiri, jadi sel yang salah letak tidak terlihat. `letak_dan_nilai_setelah_edit_struktural_acak` menutupnya: 300 seed, 6 edit struktural per seed, dengan letak sel yang dihitung tanpa mesin. Lulus, dan gagal saat posisi sisip sengaja digeser.

Tanpa jalan keluar di `tulis_rumus`, 5 dari 1000 gagal (seed 104, 356, 359, 801, 812). Kelimanya gagal saat menulis rumus baru, sebelum undo. Contoh terkecil, ada di tes `rumus_setelah_hapus_kolom_mesin_langsung`:

1. `A2` = 20, `B2` = `=A2*2`
2. sisip 1 kolom sebelum B, hapus 2 kolom mulai B, sisip 1 kolom sebelum C
3. `D2` = `=A2+1` → kosong, seharusnya 21. Tetap kosong setelah dihitung ulang, dan `evaluate_cell` memberi `Empty` tanpa error.

Terjadi juga di `WorkbookConfig::ephemeral()`, tanpa paralel, dan dengan `family_execution=false`. Mengosongkan sel sebelum menulis rumus menghindarinya.

`ukur_undo`, 100 ribu rumus, hapus 1 baris, median 3 kali: capture 384 ms, edit 89 ms, undo 627 ms (termasuk satu capture), rebuild 607 ms. Hanya 3 sel yang perlu ditulis ulang.

## 2. ARRAYFORMULA

`cargo test --test rumus`: semua `af_*` lulus sebagai fungsi kustom, dengan range terbatas seperti `A1:A3`. Percobaan reviewer: `A2:A*2` jalan, tapi `=ARRAYFORMULA(A:A*2)` di D1 menjadi `#SPILL!`. `tanpa_pembungkus` juga lulus.

## 3. Yang hilang di `rebuild`

File contoh dibuat openpyxl. File dari Excel asli tidak diuji.

| Fitur | `rebuild` | `preserve` |
|---|---|---|
| Nilai, teks, boolean, rumus biasa, rumus antar-sheet | utuh | utuh |
| **Rumus yang memakai named range** | **`=TOTAL` menjadi `=@TOTAL`** | utuh |
| Named range, tabel, area cetak, baris tersembunyi | utuh | utuh |
| **Tanggal** | **menjadi angka 46379** | utuh |
| Format angka, font, warna isi, border | hilang | utuh |
| Lebar kolom, tinggi baris, sel merge, freeze panes | hilang | utuh |
| Format kondisional, validasi data, proteksi sheet | hilang | utuh |
| Komentar, hyperlink, chart, gambar | hilang | utuh |

`preserve` hanya mengubah dua file sheet di dalam ZIP. Hasil rumus ikut tertulis di kedua mode. Sel yang diubah tidak dibaca rumus mana pun, jadi pembaruan nilai lewat file tidak diuji.

## 4 dan 7. Ukuran WASM

GitHub Actions run 51212759727, ubuntu-24.04. Ketiganya lulus `cek.cjs`.

| Varian | Asli | gzip | brotli |
|---|---|---|---|
| npm 0.18.0 | 15,2 MB | 4,7 MB | 3,6 MB |
| `full` | 14.841.062 | 4.670.007 | 3.106.508 |
| `full-z` | 9.817.746 | 3.288.176 | 2.319.083 |
| `lite` (juga `z`) | 7.373.552 | 2.423.161 | 1.702.486 |

`lite` / `full-z` = 73% brotli. Batasnya 50%. Kecepatan hitung `full-z` tidak diuji.

## 5. Rumus unik

400 ribu rumus + 400 ribu angka, median 3 kali, data mentah di `bench/hasil.jsonl`.

| Mesin | Pola | Bangun | Edit A1 | Memori | Puncak |
|---|---|---|---|---|---|
| Formualizer | salinan | 7,8 s | 195 ms | 374 MB | 374 MB |
| Formualizer | unik | 32,8 s | 178 ms | 709 MB | 709 MB |
| HyperFormula | salinan | 19,7 s | 3.691 ms | 699 MB | 1.142 MB |
| HyperFormula | unik | 19,3 s (1 kali) | 2.986 ms | 1.120 MB | 1.775 MB |

Dua dari tiga percobaan HyperFormula `unik` lewat batas 60 detik.
Rasio unik/salinan Formualizer: memori 1,9 kali, waktu bangun 4,2 kali.

## 6. LAMBDA bernama

`define_name` menolak `LAMBDA` (`Undefined name: harga`). `define_caller_relative_name`, yang dipakai pembaca XLSX dan disembunyikan dari dokumentasi, menerimanya: hasil benar, dihitung ulang saat input atau sel yang dibaca `LAMBDA` berubah, dan bertahan lewat simpan-buka XLSX. Nama yang dibuat setelah rumusnya tidak menghidupkan rumus itu sampai rumusnya dikirim ulang.

File hasil `rebuild` menulis `_XLFN.LAMBDA` dengan huruf besar. Apakah Excel menerimanya tidak diuji.

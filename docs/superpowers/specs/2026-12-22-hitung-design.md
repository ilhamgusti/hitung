# Desain Hitung

Status: disetujui 23 Desember 2026, termasuk perubahan setelah tahap 0 · perubahan bertanda **[usulan 0.1]** menunggu persetujuan

Tanda **[usulan 0.1]** berarti perubahan dari [riset rilis 0.1](../reports/2026-12-23-riset-0.1.md) yang belum disetujui. Rencananya: [bagian 1](../plans/2026-12-23-hitung-0.1-bagian-1-rust.md) dan [bagian 2](../plans/2026-12-23-hitung-0.1-bagian-2-npm.md).

## 1. Tujuan

Hitung adalah toolkit spreadsheet tanpa UI. Developer, script, dan AI agent memakainya untuk membuka atau membuat workbook, mengubah isinya, menghitung rumus Excel dan Google Sheets, lalu membaca atau menyimpan hasilnya.

Ide awalnya: gabungan kemampuan Formualizer, HyperFormula, dan GridCraft, dengan hasil akhir alat headless serbaguna seperti Formualizer. "Gabungan" berarti kemampuannya, bukan kodenya.

Alasan memakai Hitung dan bukan Formualizer langsung:

1. API edit lengkap di JavaScript, senyaman HyperFormula.
2. Undo-redo yang benar, termasuk setelah sisip atau hapus baris.
3. Fungsi khas Google Sheets.
4. Input angka dan rumus format Indonesia.
5. Rumus kustom yang plug and play, untuk pengguna biasa maupun developer.

Kalau rilis 0.1 sampai 0.3 tidak lebih baik di lima hal itu, Hitung tidak punya alasan untuk ada.

## 2. Batasan

**Tidak dibuat:** UI spreadsheet, layanan hosted, kolaborasi real-time, makro/VBA.

**Dianggap gagal kalau:**
- mengeluarkan angka salah tanpa peringatan;
- menghilangkan format atau chart dari file pengguna tanpa peringatan;
- memakai kode HyperFormula, sehingga lisensinya bermasalah.

**Lisensi:** MIT. Formualizer dan GridCraft (MIT OR Apache-2.0) boleh dipakai di dalamnya. Kode yang diambil dari GridCraft dicatat di `NOTICE`. Source HyperFormula tidak dibuka saat menulis kode. Acuannya hanya dokumentasi publik, dan API Hitung dirancang sendiri.

## 3. Pendekatan yang dipertimbangkan

| Pilihan | Untung | Rugi |
|---|---|---|
| **A. Lapisan di atas Formualizer (dipilih)** | Cepat jadi, performa tinggi, rilis tersedia sebagai paket | Bergantung pada project yang sebagian besar dikerjakan satu orang |
| B. Fork mesin GridCraft | Pivot, chart, dan format tersedia sejak awal | Alpha, tidak ada di crates.io, harus merawat fork besar |
| C. Mesin sendiri | Kendali penuh | Paling lama, mengulang yang sudah gratis |

A dipilih karena tenaga masuk ke hal yang belum ada, bukan ke mesin hitung.

## 4. Fakta Formualizer yang membentuk desain

Dibaca dari source v0.18.0, dan sebagian diuji di [tahap 0](../reports/2026-12-23-tahap-0.md).

- Sisip dan hapus baris/kolom ada di mesin Rust, tapi tidak terlihat di API JS. **Akibat:** Hitung membungkus crate Rust-nya, bukan paket npm-nya. Salin dan pindah range bawaan menghilangkan nilai biasa, jadi Hitung membuatnya sendiri **[usulan 0.1]**.
- Undo punya bug terbuka: #303 (nilai salah setelah undo sisip baris) dan #412 (rumus baru tidak ter-undo). **Akibat:** Hitung punya riwayat sendiri dan mematikan changelog Formualizer.
- Mode simpan yang menjaga isi file asli hanya menerima perubahan **nilai**. Mengubah rumus, menyisipkan baris, atau mengubah sheet memutus mode itu. **Akibat:** ada dua mode simpan yang eksplisit (bagian 7).
- Fungsi kustom menerima nilai yang sudah dihitung dan bisa mengembalikan `LiteralValue`. **Akibat:** `SPLIT` dan `QUERY` cukup lewat jalur ini: hasil array sudah diuji dan bisa spill. `ARRAYFORMULA` juga jalan lewat jalur ini untuk range terbatas. Kolom penuh seperti `A:A` bisa menjadi `#SPILL!`.
- Rumus baru bisa tetap kosong, tanpa error, setelah kolom berisi rumus dihapus. **Akibat:** `hitung-engine` mengosongkan sel sebelum menulis rumus, dan tes acak tahap 0 dibawa ke produk, termasuk pemeriksaan letak sel yang dihitung terpisah dari mesin.
- Menghapus baris berisi rumus bisa membuat rumus lain berubah menjadi nilai di operasi berikutnya. **Akibat:** `hitung-engine` mengosongkan rumus di area yang dihapus lebih dulu **[usulan 0.1]**.
- Tabel tidak ikut bergeser saat baris atau kolom disisipkan. **Akibat:** kalau ada tabel yang bergeser, Hitung membangun ulang workbook. Perkiraan biayanya 0,6 detik di 100 ribu rumus **[usulan 0.1]**.
- Mesin hanya mengenal desimal titik. **Akibat:** format Indonesia ditangani Hitung sebelum masuk mesin.

## 5. Arsitektur

```
   plugin       CLI     MCP
        \        |       /
         JS/TypeScript (npm)      Rust
                 |                 |
                 +--------+--------+
                          |
                     hitung-core
            API workbook · riwayat · locale
                          |
                    hitung-engine
         satu-satunya yang mengenal Formualizer
                          |
             formualizer (versi dikunci)
```

| Bagian | Tugas |
|---|---|
| `hitung-engine` | Menerjemahkan operasi Hitung ke Formualizer. Tipe Formualizer tidak boleh keluar dari sini. |
| `hitung-core` | Workbook, sheet, alamat A1, edit, sort, riwayat, locale, diagnosis. |
| `hitung-wasm` + paket npm | API TypeScript untuk Node dan browser. |
| `hitung/sheets` | `SPLIT` dan `QUERY` sebagai plugin TypeScript bawaan. Otomatis aktif di paket lengkap, CLI, dan MCP. `ARRAYFORMULA` ditangani `hitung-core`. Pengguna Rust belum mendapat `SPLIT` dan `QUERY`. |
| `hitung-cli` | Perintah terminal, termasuk `hitung mcp`. Ditulis dengan TypeScript di atas paket npm, supaya plugin yang sama jalan di aplikasi, CLI, dan MCP. Akibatnya CLI butuh Node dan tidak multi-thread. |

Versi Formualizer dikunci persis (`=0.18.0`) karena breaking change-nya sering. Upgrade dilakukan sengaja, setelah semua tes lulus.

## 6. API

Alamat memakai gaya A1. Contoh bentuknya, nama final boleh disesuaikan:

```ts
import { Workbook } from "hitung";

const wb = await Workbook.open(bytes);        // atau Workbook.create()
const s = wb.sheet("Asumsi");

s.set("B3", 0.07);
s.set("B4", "=B3*12");
s.insertRows(5, 2);                           // 2 baris sebelum baris 5
s.sort("A2:D100", [{ column: "C", desc: true }]);

wb.get("Ringkasan!B5");                       // hasil, otomatis dihitung ulang
wb.undo();

wb.batch(() => { /* banyak edit, satu langkah undo */ });
const out = wb.save({ mode: "preserve" });
```

**Aturan perilaku:**
- Membaca nilai setelah edit selalu memberi hasil terbaru. Perhitungan ditunda sampai ada yang membaca atau menyimpan.
- String berawalan `=` adalah rumus. `setText` menyimpan teks apa adanya.
- Edit yang gagal tidak mengubah apa pun. `batch` yang gagal dibatalkan seluruhnya.
- Error rumus (`#REF!`, `#N/A`, dan lainnya) adalah nilai. Kesalahan pemakaian API adalah exception dengan kode.
- `wb.check()` melaporkan fungsi yang tidak didukung beserta letak selnya. Rumus seperti itu menghasilkan error, tidak pernah angka perkiraan.

**Undo-redo:** setiap langkah menyimpan keadaan sebelum perubahan: nilai, teks rumus, named range, dan tabel yang terdampak. Undo mengembalikan data itu, bukan sekadar menjalankan operasi kebalikan, karena menghapus baris dapat merusak referensi secara permanen. Riwayat dibatasi 100 langkah atau 64 MB, mana yang tercapai dulu, dan bisa diatur. Langkah terlama dibuang lebih dulu. Kalau satu edit saja melebihi batas, edit tetap jalan, tapi langkah itu dan semua langkah sebelumnya tidak bisa di-undo lagi. Pemanggil diberi tahu **[usulan 0.1]**.

**Sort:** baris dipindah utuh. Referensi relatif ke baris yang sama ikut barisnya, seperti Excel. Range yang berisi hasil spill atau sel merge ditolak dengan error.

## 7. Membuka dan menyimpan

Format versi pertama: XLSX dan CSV.

| Mode | Menjaga | Syarat |
|---|---|---|
| `preserve` | Format, chart, dan isi lain dari file asli | Hanya nilai sel yang berubah |
| `rebuild` | Nilai, rumus, sheet, named range, tabel, baris tersembunyi, area cetak | Selalu bisa. Format, sel merge, komentar, validasi, gambar, dan chart hilang |

- `save()` tanpa mode memakai `preserve` untuk file yang dibuka dan `rebuild` untuk workbook baru.
- Kalau `preserve` tidak mungkin, penyimpanan **gagal dengan alasan**. Hitung tidak pernah pindah ke `rebuild` diam-diam.
- Formualizer menulis tanggal sebagai angka biasa di `rebuild`. Hitung menulis format tanggalnya sendiri, supaya tanggal tetap tampil sebagai tanggal.
- Formualizer juga mengubah `=TOTAL` menjadi `=@TOTAL` di `rebuild`. Hitung menulis rumus aslinya, dan tes membandingkan semua rumus sebelum dan sesudah simpan.
- `preserve` bekerja dari salinan file asli: perubahan nilai diterapkan saat menyimpan. Kalau edit rumus atau sisip baris di-undo, `preserve` tersedia lagi **[usulan 0.1]**.
- Penulis XLSX Formualizer juga merusak rumus array, misalnya `=SUM(A1:A3*A1:A3)` berubah dari 14 menjadi 1. Hitung memakai penulis XLSX sendiri untuk `rebuild`. Format tanggal khusus seperti `dd/mm/yyyy` menjadi format tanggal bawaan **[usulan 0.1]**.
- CSV: angka lebih dari 15 digit atau berawalan nol dibaca sebagai teks, supaya NIK dan nomor rekening tidak berubah. Isi berawalan `=` dibaca sebagai teks kecuali diminta **[usulan 0.1]**.
- `wb.saveStatus()` memberi tahu mode apa yang masih tersedia, sebelum pengguna menyimpan.
- Rumus khas Google Sheets tidak dikenal Excel. Ekspor XLSX yang memuatnya gagal secara default dan menyebut selnya. Opsi `sheetsFormulas: "values"` menggantinya dengan hasil hitung.

## 8. Standar rumus, Google Sheets, dan format Indonesia

**Acuan utama: Excel (Microsoft 365).** Kalau Excel, Google Sheets, dan OpenFormula berbeda, Hitung mengikuti Excel. OpenFormula bukan target tersendiri, dan file ODS tidak didukung di versi pertama.

Cakupan Formualizer 0.18.0, dihitung dari nama fungsi (belum menguji kebenaran hasilnya):

| Daftar | Tersedia |
|---|---|
| Excel, 523 fungsi | 459 (88%) |
| OpenFormula 1.3, 389 fungsi | 344 (88%), 11 dari 45 yang kurang hanya beda nama |

Yang ditambahkan Hitung di `hitung-core`, diadaptasi dari GridCraft kalau tersedia di sana:
- **Rilis 0.1:** `MMULT`, `MINVERSE`, `MDETERM`, `MUNIT`, `REGEXTEST`, `REGEXREPLACE`.
- **Rilis 0.2:** 23 fungsi finance (obligasi, kupon, dan penyusutan seperti `VDB`), `PROB`, `PERMUTATIONA`, `PERCENTOF`, `TRIMRANGE`.
- **Tidak direncanakan:** fungsi yang butuh layanan luar atau fitur Excel lain, seperti `STOCKHISTORY`, `TRANSLATE`, `WEBSERVICE`, `CUBE*`, dan `RTD`.

Fungsi regex tidak mendukung lookaround dan backreference, yang didukung Excel. Pola seperti itu menghasilkan `#VALUE!` dengan penjelasan **[usulan 0.1]**.

Daftar fungsi yang didukung dibuat otomatis dari kode dan diterbitkan di dokumentasi.

**Google Sheets, versi pertama:** `ARRAYFORMULA`, `SPLIT`, dan `QUERY`.

`QUERY` mendukung `select`, `where`, `group by`, `order by`, `limit`, `offset`, `label`, serta agregat `sum`, `avg`, `count`, `min`, `max`. Klausa lain, misalnya `pivot` dan `format`, menghasilkan error yang menyebut nama klausanya.

**Menyusul:** `IMPORTRANGE`, karena butuh akses jaringan dan izin. Nanti datanya disediakan aplikasi pemakai. Hitung tidak mengakses jaringan sendiri.

**Locale `id`:** opsi saat membuat atau membuka workbook.
- Input `1.234,56` dibaca sebagai angka 1234.56.
- Rumus boleh ditulis `=SUM(A1;2,5)`. Nama fungsi tetap bahasa Inggris.
- `getFormula` memberi bentuk standar, atau bentuk Indonesia kalau diminta.
- Penyimpanan selalu memakai bentuk standar supaya file tetap terbaca di Excel.
- Fungsi yang mengubah teks menjadi angka di dalam rumus, seperti `VALUE("1.234,56")`, belum mengikuti locale di versi pertama. Ini dicatat di dokumentasi.

## 9. Rumus kustom

Tiga tingkat, dari yang paling mudah:

**1. Pengguna biasa: rumus bernama, tanpa kode.**
```ts
wb.defineFormula("DISKON", "=LAMBDA(harga, persen, harga*(1-persen))");
// di sel: =DISKON(A1, 10%)
```
Tersimpan di dalam workbook sebagai named range, cara yang juga dipakai Excel. Formualizer hanya menerimanya lewat fungsi yang tidak didokumentasikan (`define_caller_relative_name`). Versinya dikunci dan perilakunya dijaga tes, jadi cara cadangan dengan menyisipkan isi `LAMBDA` tidak dibuat di 0.1. Isi rumus bernama tidak boleh memakai fungsi acak atau waktu, karena mesin tidak menghitungnya ulang, dan referensinya harus absolut dengan nama sheet **[usulan 0.1]**. Bisa dibuat lewat API, CLI, dan MCP.

**2. Developer: fungsi dari kode.**
```ts
wb.defineFunction("PPN", {
  args: [{ name: "harga", type: "number" }],
  description: "PPN dari harga",
  run: (harga) => harga * 0.11,
});
```

**3. Pengembang: plugin yang dibagikan sebagai paket npm.**
```ts
import pajak from "hitung-plugin-pajak";   // contoh
wb.use(pajak);                             // memberi =PAJAK.PPN(...)
```
```sh
hitung recalc gaji.xlsx --plugin hitung-plugin-pajak --out hasil.xlsx
```

Plugin adalah objek berisi nama, versi, dan daftar fungsi, dibuat dengan `definePlugin()`. Fungsi Google Sheets bawaan memakai format yang sama, sebagai bukti formatnya cukup.

**Aturan:**
- Fungsi plugin memakai awalan nama plugin. Nama yang bentrok ditolak. Fungsi bawaan hanya bisa diganti dengan opsi eksplisit.
- Tipe dan jumlah argumen diperiksa Hitung sebelum `run` dipanggil. Range diterima sebagai array dua dimensi, dan hasil array akan spill.
- Fungsi harus sinkron dan memberi hasil sama untuk input sama. Yang tidak, seperti waktu atau acak, ditandai `volatile`. Data dari jaringan diambil aplikasi lebih dulu, lalu dimasukkan ke sel.
- Fungsi `async` ditolak saat didaftarkan. Fungsi biasa yang ternyata mengembalikan Promise menghasilkan `#VALUE!`, dengan penjelasan di `wb.check()` **[usulan 0.1]**. Error dari `run` menjadi nilai error di sel, dengan pesan aslinya di `wb.check()`.
- Fungsi atau rumus bernama yang didaftarkan setelah rumusnya ditulis harus langsung menghidupkan rumus itu. Formualizer 0.18.0 membiarkannya `#NAME?`, jadi Hitung mengirim ulang rumus yang terdampak.
- Daftar fungsi beserta deskripsinya bisa dibaca lewat `wb.functions()`, CLI, dan MCP, supaya UI bisa membuat autocomplete dan AI agent tahu fungsi yang tersedia.

**Keamanan:** plugin adalah kode dengan akses penuh seperti paket npm lain. File workbook tidak pernah memuat plugin sendiri, hanya disebut nama fungsi yang kurang. AI agent lewat MCP boleh membuat rumus bernama, tapi tidak bisa memasang plugin. Plugin MCP ditentukan orang yang menjalankannya.

**Kompatibilitas:** rumus standar selalu jadi pilihan utama, dan fungsi kustom hanya tambahan. `wb.check({ target: "excel" })` atau `"sheets"` menyebut sel yang rumusnya tidak akan jalan di aplikasi itu, sebelum file dibagikan. Rumus bernama harus diuji dengan membuka hasil ekspornya di Excel dan Google Sheets asli.

**Ekspor XLSX:** rumus bernama ikut tersimpan. Fungsi dari kode tidak dikenal Excel, jadi mengikuti aturan yang sama dengan fungsi Google Sheets di bagian 7.

## 10. CLI dan MCP

```sh
hitung get model.xlsx 'Ringkasan!B5'
hitung set model.xlsx 'Asumsi!B3=0.07' --out hasil.xlsx
hitung recalc model.xlsx --out hasil.xlsx
hitung eval '=PMT(0.045/12, 360, -250000)'
hitung check model.xlsx
hitung mcp --root ./workbooks
```

- `--json` tersedia di semua perintah. Exit code: 0 berhasil, 1 kesalahan, 2 ditolak karena tidak didukung.
- File asli tidak ditimpa kecuali diberi `--in-place`.
- Tool MCP: buka, lihat struktur, baca range, tulis range, sisip/hapus baris-kolom, sort, cek, undo, simpan.
- MCP hanya boleh membaca dan menulis di dalam `--root`, termasuk setelah symlink diikuti. Hasil baca dibatasi ukurannya dan memberi tahu kalau terpotong.

## 11. Ukuran paket

Hanya ada satu paket. Rencana awal menyebut `hitung/lite`, dengan syarat ukurannya paling besar setengah paket lengkap. Di tahap 0, `lite` tanpa XLSX, finance, engineering, database, dan statistik lanjutan masih 73% (1,7 dari 2,3 MB brotli), jadi tidak dirilis.

- Paket lengkap di-build dengan optimasi ukuran (`opt-level=z` dan `wasm-opt -Oz`), 2,3 MB brotli dibanding 3,6 MB di npm Formualizer, belum termasuk kode Hitung. Kecepatannya diukur di tahap 2. Kalau waktu hitungnya bertambah lebih dari 10%, pakai optimasi biasa (3,1 MB).
- WASM dimuat saat dibutuhkan, bukan saat halaman dibuka.
- Paket membutuhkan Node 22.12 atau lebih baru. Node 20 sudah tidak didukung sejak 30 April 2026 **[usulan 0.1]**.
- Tanpa `lite`, Formualizer tidak perlu di-fork untuk memilah grup rumus.

## 12. Urutan pengerjaan

**Tahap 0: pembuktian. Selesai, lihat [laporan](../reports/2026-12-23-tahap-0.md).** Kode sekali pakai untuk menjawab pertanyaan yang bisa mengubah desain:
1. Apakah sisip/hapus baris lewat crate Rust benar, dan apakah keadaan semula bisa dikembalikan dengan cara di bagian 6?
2. Apakah `ARRAYFORMULA(IF(A1:A3>1,"ya","tidak"))` bisa jalan sebagai fungsi kustom?
3. Apa saja yang benar-benar hilang di mode `rebuild`?
4. Berapa ukuran paket WASM, dan seberapa kecil bisa dibuat? Versi Formualizer 15,2 MB, atau 4,7 MB setelah gzip.
5. Berapa memori dan waktu untuk rumus yang semuanya berbeda? Pengukuran di bagian 14 memakai rumus salinan, kasus terbaik Formualizer.
6. Apakah named range berisi `LAMBDA` bisa dipanggil seperti fungsi? `LAMBDA` langsung di sel sudah terbukti jalan.
7. Berapa ukuran `lite` yang sebenarnya?

Kalau nomor 1 gagal, undo struktural memakai pembangunan ulang workbook dari snapshot. Kalau nomor 2 gagal, `ARRAYFORMULA` ditangani dengan menulis ulang rumus sebelum masuk mesin. Kalau nomor 6 gagal, Hitung mengganti `DISKON(...)` dengan isi `LAMBDA`-nya sebelum masuk mesin. Hasil tahap ini dilaporkan sebelum lanjut.

**Tahap 1:** `hitung-engine` dan `hitung-core`: edit, multi-sheet, named range, sort, undo-redo, XLSX/CSV.
**Tahap 2:** paket JS/TypeScript, rumus bernama, dan fungsi dari kode. **Rilis 0.1.**
**Tahap 3:** format plugin, fungsi Google Sheets di atasnya, dan locale `id`. **Rilis 0.2.**
**Tahap 4:** CLI dan MCP dengan dukungan plugin. **Rilis 0.3.**

**Setelah itu, masing-masing dengan desain sendiri:** paket Python, format sel, `IMPORTRANGE`, pivot, dan chart dari GridCraft.

## 13. Pengujian

- **Undo:** urutan edit acak, lalu undo semuanya. Nilai dan rumus harus sama persis dengan awal, dan redo harus sama dengan akhir. Kasus #303 dan #412 wajib masuk.
- **Hasil edit:** setelah edit acak, hasil hitung bertahap harus sama dengan workbook yang dibangun ulang dari nol.
- **Rumus:** jawaban acuan direkam dari Excel dan Google Sheets asli, lengkap dengan tanggal dan versinya. Jawaban dari Hitung sendiri tidak boleh jadi acuan.
- **File:** buka lalu simpan dengan `preserve` tanpa edit tidak boleh mengubah bagian selain cache hasil rumus.
- **Kesamaan pintu masuk:** skenario yang sama dijalankan lewat Rust, JS, CLI, dan MCP, dengan hasil sama, kecuali `SPLIT` dan `QUERY` di Rust.
- **Plugin:** satu plugin contoh dijalankan di JS, CLI, dan MCP tanpa perubahan. Pemasangan sebelum dan sesudah rumus ditulis harus memberi hasil sama.

Build rilis dan WASM memakai GitHub Actions. Raspberry Pi dipakai untuk pengembangan harian.

## 14. Memori dan CPU

Pengukuran awal, 22 Desember 2026: Raspberry Pi 5, Node 24, satu kali jalan per ukuran, mesin sedang dipakai proses lain. Isi: dua kolom angka, kolom perkalian, dan saldo berjalan.

| 400 ribu rumus + 400 ribu angka | Formualizer 0.18.0 WASM | HyperFormula 3.5.0 |
|---|---|---|
| Memori proses setelah selesai | 350 MB | 727 MB |
| Puncak memori | 351 MB | 1.259 MB |
| Bangun dan hitung pertama | 3,6 detik | 9,6 detik |
| Edit yang memengaruhi 200 ribu saldo | 91 ms | 1.979 ms |
| Edit yang memengaruhi 2 rumus | 0,7 ms | 0,4 ms |

Angka memori mencakup Node dan data uji. Ini indikasi, bukan jaminan.

Tabel di atas memakai rumus salinan, kasus terbaik Formualizer. Kalau 400 ribu rumus itu berbeda-beda, memori Formualizer naik 1,9 kali dan waktu bangunnya 4,2 kali. Memorinya masih di bawah HyperFormula. Waktu bangunnya belum bisa dibandingkan: dua dari tiga percobaan HyperFormula lewat batas 60 detik.

**Anggaran Hitung**, dibandingkan Formualizer langsung pada beban yang sama:
- memori tambahan paling banyak 25%, di luar riwayat undo;
- waktu tambahan paling banyak 10% untuk isi massal dan hitung.

**Aturan:**
- Hitung tidak menyimpan salinan kedua dari isi sel.
- Isi massal dikirim sekaligus ke mesin, tidak per sel.
- Tidak ada proses latar. CPU hanya dipakai saat ada panggilan.
- Jumlah thread bisa dibatasi di versi native.
- Memori WASM tidak menyusut setelah workbook ditutup. Untuk browser dan server, disediakan mode worker yang bisa dimatikan supaya sebagian memorinya kembali (di satu uji, 259 MB turun ke 197 MB). Di 0.1, `defineFunction` tidak tersedia di mode ini; rumus bernama tersedia **[usulan 0.1]**.
- Crash di WASM merusak semua workbook di proses yang sama. Panggilan berikutnya ditolak dengan error yang jelas, tidak pernah memberi angka **[usulan 0.1]**.
- MCP membatasi jumlah workbook terbuka. Workbook dengan perubahan yang belum disimpan tidak pernah ditutup otomatis.
- Kalau nanti ada paket native, misalnya Python, paket itu harus jalan di Linux ARM64 dengan page size 16 KB. Paket Python Formualizer 0.18.0 crash di sana karena jemalloc.

Benchmark dijalankan di CI dan dibandingkan dengan rilis sebelumnya.

## 15. Risiko

| Risiko | Penanganan |
|---|---|
| Formualizer berhenti dirawat atau berubah drastis | Versi dikunci, semua akses lewat `hitung-engine`, lisensinya mengizinkan fork |
| Bug hitung dari Formualizer ikut terbawa | Diuji terhadap jawaban acuan, perbaikan dikirim ke Formualizer |
| Undo struktural lambat di workbook besar | Benar dulu. Diukur di 100 ribu rumus sebelum dioptimalkan |
| Paket terlalu besar untuk browser | Dasar 2,3 MB brotli sebelum kode Hitung, WASM dimuat saat dibutuhkan |
| Fungsi Formualizer yang tidak didokumentasikan berubah | Versi dikunci dan ada tes yang gagal kalau perilakunya berubah **[usulan 0.1]** |

## 16. Diserahkan ke pembuat

Struktur data riwayat, nama modul internal, library CLI dan MCP, serta detail pesan error, selama aturan di atas dipenuhi.

//! Biaya `Engine` dibanding `Workbook` Formualizer langsung, untuk isi massal dan hitung pertama:
//! 400 ribu angka dan 400 ribu rumus salinan.
//!
//! `cargo run --release -p hitung-engine --example ukur_isi [ULANG]`, bawaannya 5 kali.
//!
//! Setiap pengukuran memakai proses sendiri supaya puncak memorinya tidak tercampur.
use std::process::Command;
use std::time::Instant;

use formualizer_workbook::{LiteralValue, Workbook};
use hitung_engine::{Engine, EngineOptions, Value};

const BARIS: u32 = 200_000;
const S: &str = "Sheet1";

fn angka<T>(jadikan: impl Fn(f64) -> T) -> Vec<Vec<T>> {
    (1..=BARIS)
        .map(|r| vec![jadikan(f64::from(r)), jadikan(2.0)])
        .collect()
}

/// Perkalian per baris dan saldo berjalan.
fn rumus() -> Vec<Vec<String>> {
    let saldo = |r: u32| {
        if r == 1 {
            "=C1".to_string()
        } else {
            format!("=D{}+C{r}", r - 1)
        }
    };
    (1..=BARIS)
        .map(|r| vec![format!("=A{r}*B{r}"), saldo(r)])
        .collect()
}

/// Milidetik untuk angka, rumus, dan hitung pertama.
fn lewat_engine() -> [f64; 3] {
    let (angka, rumus) = (angka(Value::Number), rumus());
    let mut e = Engine::new(EngineOptions::default());
    let t = Instant::now();
    e.write_values(S, 1, 1, angka).unwrap();
    let a = t.elapsed();
    e.write_formulas(S, 1, 3, rumus).unwrap();
    let b = t.elapsed();
    let akhir = e.value(S, BARIS, 4).unwrap();
    let c = t.elapsed();
    assert_eq!(akhir, Value::Number(jawaban()));
    [a, b - a, c - b].map(|d| d.as_secs_f64() * 1e3)
}

fn langsung() -> [f64; 3] {
    let (angka, rumus) = (angka(LiteralValue::Number), rumus());
    let mut wb = Workbook::new();
    let t = Instant::now();
    wb.set_values(S, 1, 1, &angka).unwrap();
    drop(angka);
    let a = t.elapsed();
    wb.set_formulas(S, 1, 3, &rumus).unwrap();
    drop(rumus);
    let b = t.elapsed();
    wb.evaluate_all().unwrap();
    let akhir = wb.get_value(S, BARIS, 4);
    let c = t.elapsed();
    assert_eq!(akhir, Some(LiteralValue::Number(jawaban())));
    [a, b - a, c - b].map(|d| d.as_secs_f64() * 1e3)
}

fn jawaban() -> f64 {
    f64::from(BARIS) * f64::from(BARIS + 1)
}

/// Puncak memori proses ini dalam MB (hanya Linux).
fn puncak() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let baris = status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .unwrap();
    baris.trim().trim_end_matches(" kB").parse::<f64>().unwrap() / 1024.0
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let waktu = match std::env::args().nth(1).as_deref() {
        Some("engine") => lewat_engine(),
        Some("langsung") => langsung(),
        ulang => return bandingkan(ulang.map_or(5, |n| n.parse().unwrap())),
    };
    println!("{} {} {} {}", waktu[0], waktu[1], waktu[2], puncak());
}

fn bandingkan(ulang: usize) {
    let cara = ["langsung", "engine"];
    let mut hasil = [vec![], vec![]];
    println!(
        "{:>8}  {:>7} {:>7} {:>7} {:>7} ms  {:>6} MB",
        "", "angka", "rumus", "hitung", "total", "puncak"
    );
    for i in 0..ulang * 2 {
        // langsung, engine, engine, langsung, ...
        let k = (i + i / 2) % 2;
        let keluar = Command::new(std::env::current_exe().unwrap())
            .arg(cara[k])
            .output()
            .unwrap();
        assert!(
            keluar.status.success(),
            "{}",
            String::from_utf8_lossy(&keluar.stderr)
        );
        let teks = String::from_utf8(keluar.stdout).unwrap();
        let n: Vec<f64> = teks
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect();
        let total = n[..3].iter().sum::<f64>();
        println!(
            "{:>8}  {:7.0} {:7.0} {:7.0} {total:7.0}     {:6.0}",
            cara[k], n[0], n[1], n[2], n[3]
        );
        hasil[k].push((total, n[3]));
    }
    // Di mesin yang sibuk, waktu tercepat lebih stabil daripada median.
    let tercepat = |v: Vec<f64>| v.into_iter().fold(f64::INFINITY, f64::min);
    let [waktu, puncak] = [|x: &(f64, f64)| x.0, |x: &(f64, f64)| x.1];
    let cetak = |nama: &str, ambil: fn(&(f64, f64)) -> f64, ringkas: &dyn Fn(Vec<f64>) -> f64| {
        let [a, b] = hasil
            .each_ref()
            .map(|h| ringkas(h.iter().map(ambil).collect()));
        println!(
            "{nama}: langsung {a:.0}, engine {b:.0}, {:+.1}%",
            (b / a - 1.0) * 100.0
        );
    };
    cetak("waktu median, ms (batas +10%) ", waktu, &median);
    cetak("waktu tercepat, ms            ", waktu, &tercepat);
    cetak("puncak median, MB (batas +25%)", puncak, &median);
}

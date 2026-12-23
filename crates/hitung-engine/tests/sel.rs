//! Tulis-baca sel lewat `Engine`.
use hitung_engine::*;

const S: &str = "Sheet1";

fn mesin() -> Engine {
    Engine::new(EngineOptions::default())
}

fn patch(row: u32, col: u32, content: Content) -> CellPatch {
    CellPatch {
        sheet: S.into(),
        row,
        col,
        content,
    }
}

fn angka(row: u32, col: u32, n: f64) -> CellPatch {
    patch(row, col, Content::Value(Value::Number(n)))
}

fn rumus(row: u32, col: u32, f: &str) -> CellPatch {
    patch(row, col, Content::Formula(f.into()))
}

fn error(code: ErrorCode) -> Value {
    Value::Error(CellError {
        code,
        message: None,
    })
}

#[test]
fn tulis_baca() {
    let mut e = mesin();
    e.write(&[angka(1, 1, 2.0), rumus(1, 2, "=A1*2")]).unwrap();
    // Bentuk normal, sebelum maupun sesudah rumus masuk graph.
    assert_eq!(e.content(S, 1, 2), Ok(Content::Formula("=A1 * 2".into())));
    assert_eq!(e.value(S, 1, 2), Ok(Value::Number(4.0)));
    assert_eq!(e.content(S, 1, 2), Ok(Content::Formula("=A1 * 2".into())));
    assert_eq!(e.content(S, 1, 1), Ok(Content::Value(Value::Number(2.0))));
    assert_eq!(e.content(S, 9, 9), Ok(Content::Empty));
    assert_eq!(e.value(S, 9, 9), Ok(Value::Empty));

    e.write(&[angka(1, 1, 5.0)]).unwrap();
    assert_eq!(e.value(S, 1, 2), Ok(Value::Number(10.0)));
    e.write(&[patch(1, 2, Content::Empty)]).unwrap();
    assert_eq!(e.content(S, 1, 2), Ok(Content::Empty));
    assert_eq!(e.value(S, 1, 2), Ok(Value::Empty));
    e.write(&[rumus(1, 2, "=A1+1")]).unwrap();
    assert_eq!(e.value(S, 1, 2), Ok(Value::Number(6.0)));
    e.write(&[angka(1, 2, 7.0)]).unwrap();
    assert_eq!(e.content(S, 1, 2), Ok(Content::Value(Value::Number(7.0))));
    assert_eq!(e.value(S, 1, 2), Ok(Value::Number(7.0)));
}

#[test]
fn teks_apa_adanya() {
    let mut e = mesin();
    e.write(&[patch(1, 1, Content::Value(Value::Text("=1+1".into())))])
        .unwrap();
    e.write_values(S, 2, 1, vec![vec![Value::Text("=1+1".into())]])
        .unwrap();
    for r in 1..=2 {
        assert_eq!(e.value(S, r, 1), Ok(Value::Text("=1+1".into())));
        assert_eq!(
            e.content(S, r, 1),
            Ok(Content::Value(Value::Text("=1+1".into())))
        );
    }
}

#[test]
fn error_bukan_teks() {
    let mut e = mesin();
    e.write(&[
        rumus(1, 1, "=1/0"),
        patch(1, 2, Content::Value(Value::Text("#DIV/0!".into()))),
    ])
    .unwrap();
    assert_eq!(e.value(S, 1, 1), Ok(error(ErrorCode::Div0)));
    assert_eq!(e.value(S, 1, 2), Ok(Value::Text("#DIV/0!".into())));
}

/// Setiap jenis error yang ditulis sebagai nilai kembali sebagai error yang sama.
#[test]
fn semua_kode_error() {
    use ErrorCode::*;
    let semua = [
        (Null, "#NULL!"),
        (Ref, "#REF!"),
        (Name, "#NAME?"),
        (Value, "#VALUE!"),
        (Div0, "#DIV/0!"),
        (Na, "#N/A"),
        (Num, "#NUM!"),
        (Spill, "#SPILL!"),
        (Calc, "#CALC!"),
        (Circular, "#CIRC!"),
        (Unsupported, "#N/IMPL!"),
        (Other, "#ERROR!"),
    ];
    let mut e = mesin();
    for (i, (code, teks)) in semua.into_iter().enumerate() {
        let r = i as u32 + 1;
        assert_eq!(code.as_str(), teks);
        e.write(&[patch(r, 1, Content::Value(error(code)))])
            .unwrap();
        assert_eq!(e.value(S, r, 1), Ok(error(code)));
        assert_eq!(e.content(S, r, 1), Ok(Content::Value(error(code))));
    }
    e.write(&[rumus(20, 1, "=A20")]).unwrap();
    assert_eq!(e.value(S, 20, 1), Ok(error(Circular)));
    // Pesan tidak ikut dibandingkan.
    assert_eq!(
        CellError {
            code: Na,
            message: Some("x".into())
        },
        CellError {
            code: Na,
            message: None
        }
    );
}

#[test]
fn rumus_salah_ditolak() {
    let mut e = mesin();
    e.write(&[angka(1, 1, 2.0)]).unwrap();
    for salah in ["=SUM(", "", "=", "1+1", "SUM(A1)"] {
        // Sel lama, lalu sel baru (M10).
        for (r, isi) in [(1, Content::Value(Value::Number(2.0))), (5, Content::Empty)] {
            let hasil = e.write(&[rumus(r, 1, salah)]);
            assert!(
                matches!(hasil, Err(EngineError::BadFormula(_))),
                "{salah:?}: {hasil:?}"
            );
            assert_eq!(e.content(S, r, 1), Ok(isi));
        }
        assert!(
            matches!(Engine::normalize(salah), Err(EngineError::BadFormula(_))),
            "{salah:?}"
        );
    }
    let hasil = e.write_formulas(S, 1, 1, vec![vec!["=1".into()], vec!["=SUM(".into()]]);
    assert!(matches!(hasil, Err(EngineError::BadFormula(_))));
    assert_eq!(e.value(S, 1, 1), Ok(Value::Number(2.0)));
}

#[test]
fn sheet_tak_ada() {
    let mut e = mesin();
    let x = || Err(EngineError::NoSheet("X".into()));
    let p = CellPatch {
        sheet: "X".into(),
        ..angka(1, 1, 1.0)
    };
    assert_eq!(e.write(&[p]), x());
    assert_eq!(
        e.write_values("X", 1, 1, vec![vec![Value::Bool(true)]]),
        x()
    );
    assert_eq!(e.write_formulas("X", 1, 1, vec![vec!["=1".into()]]), x());
    assert_eq!(e.value("X", 1, 1).map(drop), x());
    assert_eq!(
        e.values(
            "X",
            Rect {
                r1: 1,
                c1: 1,
                r2: 1,
                c2: 1
            }
        )
        .map(drop),
        x()
    );
    assert_eq!(e.content("X", 1, 1).map(drop), x());
    assert_eq!(e.spill("X", 1, 1).map(drop), x());
    assert_eq!(e.occupied("X").map(drop), x());
    assert_eq!(e.sheets(), ["Sheet1"]);
}

/// Mesin mengenali nama sheet tanpa membedakan huruf besar, tapi penyimpan nilainya tidak.
#[test]
fn nama_sheet_beda_huruf() {
    let mut e = mesin();
    e.write(&[CellPatch {
        sheet: "SHEET1".into(),
        ..angka(1, 1, 3.0)
    }])
    .unwrap();
    e.write_formulas("sheet1", 1, 2, vec![vec!["=A1*2".into()]])
        .unwrap();
    assert_eq!(e.value("sheeT1", 1, 2), Ok(Value::Number(6.0)));
    assert_eq!(e.content(S, 1, 2), Ok(Content::Formula("=A1 * 2".into())));
    assert_eq!(e.occupied("SHEET1"), Ok(vec![(1, 1), (1, 2)]));
    assert_eq!(e.sheets(), ["Sheet1"]);
}

#[test]
fn alamat_di_luar_grid() {
    let mut e = mesin();
    for (r, c) in [
        (0, 1),
        (1, 0),
        (1_048_577, 1),
        (1, 16_385),
        (u32::MAX, u32::MAX),
    ] {
        let salah = |h: Result<()>| {
            assert!(
                matches!(h, Err(EngineError::BadAddress(_))),
                "{r},{c}: {h:?}"
            )
        };
        salah(e.write(&[angka(r, c, 1.0)]));
        salah(e.write(&[rumus(r, c, "=1")]));
        salah(e.write_values(S, r, c, vec![vec![Value::Number(1.0)]]));
        salah(e.write_formulas(S, r, c, vec![vec!["=1".into()]]));
        salah(e.value(S, r, c).map(drop));
        salah(e.content(S, r, c).map(drop));
        salah(e.spill(S, r, c).map(drop));
        salah(
            e.values(
                S,
                Rect {
                    r1: 1,
                    c1: 1,
                    r2: r,
                    c2: c,
                },
            )
            .map(drop),
        );
    }
    let dua = || vec![vec![Value::Number(1.0); 2]; 2];
    assert!(matches!(
        e.write_values(S, MAX_ROWS, 1, dua()),
        Err(EngineError::BadAddress(_))
    ));
    assert!(matches!(
        e.write_values(S, 1, MAX_COLS, dua()),
        Err(EngineError::BadAddress(_))
    ));
    assert!(matches!(
        e.values(
            S,
            Rect {
                r1: 2,
                c1: 1,
                r2: 1,
                c2: 1
            }
        ),
        Err(EngineError::BadAddress(_))
    ));
    assert_eq!(e.occupied(S), Ok(vec![]));

    e.write(&[angka(MAX_ROWS, MAX_COLS, 1.0)]).unwrap();
    assert_eq!(e.value(S, MAX_ROWS, MAX_COLS), Ok(Value::Number(1.0)));
    // Terlalu besar untuk dibaca sekaligus: ditolak, bukan kehabisan memori (M12).
    let semua = Rect {
        r1: 1,
        c1: 1,
        r2: MAX_ROWS,
        c2: MAX_COLS,
    };
    assert!(matches!(
        e.values(S, semua),
        Err(EngineError::Unsupported(_))
    ));
}

#[test]
fn patch_atomik() {
    let mut e = mesin();
    e.write(&[angka(1, 1, 2.0)]).unwrap();
    assert!(matches!(
        e.write(&[angka(1, 1, 5.0), rumus(1, 2, "=SUM(")]),
        Err(EngineError::BadFormula(_))
    ));
    assert_eq!(e.value(S, 1, 1), Ok(Value::Number(2.0)));
    let x = CellPatch {
        sheet: "X".into(),
        ..angka(1, 1, 1.0)
    };
    assert!(e.write(&[angka(1, 1, 5.0), x]).is_err());
    assert!(e.write(&[angka(1, 1, 5.0), angka(0, 1, 1.0)]).is_err());
    let tanggal = Value::Date(DateValue {
        serial: -5.0,
        kind: DateKind::Date,
    });
    assert!(
        e.write(&[
            angka(1, 1, 5.0),
            patch(1, 2, Content::Value(tanggal.clone()))
        ])
        .is_err()
    );
    assert!(
        e.write_values(S, 1, 1, vec![vec![Value::Number(5.0), tanggal]])
            .is_err()
    );
    assert_eq!(e.value(S, 1, 1), Ok(Value::Number(2.0)));
    assert_eq!(e.occupied(S), Ok(vec![(1, 1)]));
}

#[test]
fn spill() {
    let mut e = mesin();
    e.write(&[rumus(1, 1, "=SEQUENCE(4)"), rumus(1, 3, "=A3+1")])
        .unwrap();
    assert_eq!(e.value(S, 1, 3), Ok(Value::Number(4.0))); // M4
    assert_eq!(
        e.spill(S, 1, 1),
        Ok(SpillRole::Anchor(Rect {
            r1: 1,
            c1: 1,
            r2: 4,
            c2: 1
        }))
    );
    assert_eq!(e.spill(S, 3, 1), Ok(SpillRole::Member { row: 1, col: 1 }));
    assert_eq!(e.spill(S, 1, 3), Ok(SpillRole::None));
    assert_eq!(e.value(S, 3, 1), Ok(Value::Number(3.0)));
    assert_eq!(e.content(S, 3, 1), Ok(Content::Empty));
    assert_eq!(e.occupied(S), Ok(vec![(1, 1), (1, 3)]));

    // Mengosongkan anggota tidak mengubah apa pun; mengisinya menghalangi spill.
    e.write(&[patch(3, 1, Content::Empty)]).unwrap();
    assert_eq!(e.value(S, 3, 1), Ok(Value::Number(3.0)));
    e.write(&[angka(3, 1, 9.0)]).unwrap();
    assert_eq!(e.value(S, 1, 1), Ok(error(ErrorCode::Spill)));
    assert_eq!(e.value(S, 2, 1), Ok(Value::Empty));
    e.write(&[patch(3, 1, Content::Empty)]).unwrap();
    assert_eq!(e.value(S, 4, 1), Ok(Value::Number(4.0)));

    // Jangkar yang diganti membawa pergi semua anggotanya.
    e.write(&[rumus(1, 1, "=7")]).unwrap();
    assert_eq!(e.value(S, 2, 1), Ok(Value::Empty));
    assert_eq!(e.spill(S, 1, 1), Ok(SpillRole::None));
}

#[test]
fn spill_terhalang() {
    let mut e = mesin();
    e.write(&[
        angka(2, 1, 9.0),
        rumus(1, 1, "=SEQUENCE(3)"),
        rumus(1, 3, "=A1"),
    ])
    .unwrap();
    assert_eq!(e.value(S, 1, 1), Ok(error(ErrorCode::Spill)));
    assert_eq!(e.spill(S, 1, 1), Ok(SpillRole::Blocked));
    // Hanya meneruskan error, tidak punya hasil yang terhalang.
    assert_eq!(e.value(S, 1, 3), Ok(error(ErrorCode::Spill)));
    assert_eq!(e.spill(S, 1, 3), Ok(SpillRole::None));
}

#[test]
fn massal() {
    let mut e = mesin();
    let nilai = |k: f64| {
        (1..=1000)
            .map(|r| vec![Value::Number(r as f64 * k), Value::Number(2.0)])
            .collect()
    };
    let rumus = || {
        (1..=1000)
            .map(|r| vec![format!("=A{r}*B{r}")])
            .collect::<Vec<_>>()
    };
    // Putaran kedua menimpa sel yang sudah terisi.
    for k in [1.0, 3.0] {
        e.write_values(S, 1, 1, nilai(k)).unwrap();
        e.write_formulas(S, 1, 3, rumus()).unwrap();
        assert_eq!(e.value(S, 1000, 3), Ok(Value::Number(2000.0 * k)));
        assert_eq!(
            e.content(S, 1000, 3),
            Ok(Content::Formula("=A1000 * B1000".into()))
        );
    }
    let akhir = e
        .values(
            S,
            Rect {
                r1: 999,
                c1: 2,
                r2: 1001,
                c2: 3,
            },
        )
        .unwrap();
    let n = Value::Number;
    assert_eq!(
        akhir,
        [
            [n(2.0), n(5994.0)],
            [n(2.0), n(6000.0)],
            [Value::Empty, Value::Empty]
        ]
    );
    assert_eq!(e.occupied(S).unwrap().len(), 3000);

    // Rumus menimpa nilai, nilai menimpa rumus.
    e.write_formulas(S, 1, 1, vec![vec!["=40+2".into()]])
        .unwrap();
    assert_eq!(e.value(S, 1, 3), Ok(n(84.0)));
    e.write_values(S, 1, 3, vec![vec![n(1.0)], vec![Value::Empty]])
        .unwrap();
    assert_eq!(e.content(S, 1, 3), Ok(Content::Value(n(1.0))));
    assert_eq!(e.content(S, 2, 3), Ok(Content::Empty));
    assert_eq!(e.occupied(S).unwrap().len(), 2999);
}

#[test]
fn massal_baris_tidak_sama_panjang() {
    let mut e = mesin();
    e.write_values(S, 1, 1, vec![vec![Value::Number(9.0); 3]; 3])
        .unwrap();
    e.write_values(
        S,
        1,
        1,
        vec![
            vec![Value::Bool(true)],
            vec![],
            vec![Value::Empty, Value::Text("x".into())],
        ],
    )
    .unwrap();
    e.write_formulas(S, 1, 3, vec![vec![], vec!["=1+1".into()]])
        .unwrap();
    let n = Value::Number;
    assert_eq!(
        e.values(
            S,
            Rect {
                r1: 1,
                c1: 1,
                r2: 3,
                c2: 3
            }
        )
        .unwrap(),
        [
            [Value::Bool(true), n(9.0), n(9.0)],
            [n(9.0), n(9.0), n(2.0)],
            [Value::Empty, Value::Text("x".into()), n(9.0)],
        ]
    );
    e.write_values(S, 1, 1, vec![]).unwrap();
    e.write_formulas(S, 1, 1, vec![vec![]]).unwrap();
    e.write(&[]).unwrap();
}

#[test]
fn tanggal() {
    let t = |serial, kind| Value::Date(DateValue { serial, kind });
    let semua = [
        t(46_379.0, DateKind::Date),
        t(60.0, DateKind::Date), // 29 Februari 1900, hanya ada di Excel
        t(46_379.123_456_789, DateKind::DateTime),
        t(0.75, DateKind::Time),
        t(1.5, DateKind::Duration),
    ];
    let mut e = mesin();
    e.write_values(S, 1, 1, vec![semua.to_vec()]).unwrap();
    for (i, v) in semua.iter().enumerate() {
        let c = i as u32 + 1;
        e.write(&[patch(2, c, Content::Value(v.clone()))]).unwrap();
        for r in 1..=2 {
            assert_eq!(e.value(S, r, c).as_ref(), Ok(v));
            assert_eq!(e.content(S, r, c), Ok(Content::Value(v.clone())));
        }
    }
    assert_eq!(
        e.values(
            S,
            Rect {
                r1: 1,
                c1: 1,
                r2: 1,
                c2: 5
            }
        )
        .unwrap(),
        [semua]
    );
    e.write(&[rumus(3, 1, "=DATE(2026,12,23)"), rumus(3, 2, "=A1+1")])
        .unwrap();
    assert_eq!(e.value(S, 3, 1), Ok(t(46_379.0, DateKind::Date)));
    assert_eq!(e.value(S, 3, 2), Ok(t(46_380.0, DateKind::Date)));
    // Nilai biasa menghapus format tanggal lama.
    e.write(&[angka(2, 1, 5.0)]).unwrap();
    assert_eq!(e.value(S, 2, 1), Ok(Value::Number(5.0)));
}

#[test]
fn angka_tak_hingga() {
    let mut e = mesin();
    e.write(&[angka(1, 1, f64::NAN)]).unwrap();
    e.write_values(S, 2, 1, vec![vec![Value::Number(f64::INFINITY)]])
        .unwrap();
    assert_eq!(e.value(S, 1, 1), Ok(error(ErrorCode::Num)));
    assert_eq!(e.value(S, 2, 1), Ok(error(ErrorCode::Num)));
}

#[test]
fn rand() {
    let baru = || {
        let mut e = mesin();
        e.write(&[rumus(1, 1, "=RAND()")]).unwrap();
        e
    };
    let mut a = baru();
    let pertama = a.value(S, 1, 1).unwrap();
    assert!(matches!(pertama, Value::Number(n) if (0.0..1.0).contains(&n)));
    assert_eq!(a.value(S, 1, 1).unwrap(), pertama);
    a.write(&[angka(5, 5, 1.0)]).unwrap();
    let kedua = a.value(S, 1, 1).unwrap();
    assert_ne!(kedua, pertama);
    assert_ne!(baru().value(S, 1, 1).unwrap(), pertama);
}

#[test]
fn batas_thread() {
    let isi = |max_threads| {
        let mut e = Engine::new(EngineOptions { max_threads });
        e.write_values(
            S,
            1,
            1,
            (1..=500).map(|r| vec![Value::Number(r as f64)]).collect(),
        )
        .unwrap();
        e.write_formulas(
            S,
            1,
            2,
            (1..=500).map(|r| vec![format!("=SUM(A$1:A{r})")]).collect(),
        )
        .unwrap();
        let hasil = e
            .values(
                S,
                Rect {
                    r1: 1,
                    c1: 2,
                    r2: 500,
                    c2: 2,
                },
            )
            .unwrap();
        (e.max_threads_for_test(), hasil)
    };
    let (satu, hasil_satu) = isi(Some(1));
    let (semua, hasil_semua) = isi(None);
    assert_eq!((satu, semua), (Some(1), None));
    assert_eq!(hasil_satu, hasil_semua);
    assert_eq!(hasil_satu[499], [Value::Number(125_250.0)]);
}

#[test]
fn setelah_panic() {
    let mut e = mesin();
    e.write(&[angka(1, 1, 2.0)]).unwrap();
    let rusak = |h: Result<()>| assert!(matches!(h, Err(EngineError::Crashed(_))), "{h:?}");
    rusak(e.panic_for_test());
    for _ in 0..2 {
        rusak(e.value(S, 1, 1).map(drop));
        rusak(
            e.values(
                S,
                Rect {
                    r1: 1,
                    c1: 1,
                    r2: 1,
                    c2: 1,
                },
            )
            .map(drop),
        );
        rusak(e.content(S, 1, 1).map(drop));
        rusak(e.spill(S, 1, 1).map(drop));
        rusak(e.occupied(S).map(drop));
        rusak(e.write(&[angka(1, 1, 3.0)]));
        rusak(e.write(&[]));
        rusak(e.write_values(S, 1, 1, vec![vec![Value::Bool(true)]]));
        rusak(e.write_formulas(S, 1, 1, vec![vec!["=1".into()]]));
        // Alamat yang salah pun tidak menutupi kerusakan.
        rusak(e.value("X", 0, 0).map(drop));
    }
}

#[test]
fn bentuk_normal() {
    for (asal, normal) in [
        ("=A1*2", "=A1 * 2"),
        ("=sum(a1:a2)", "=SUM(A1:A2)"),
        ("='It''s Ok'!A1", "='It''s Ok'!A1"),
        ("=IF(A1>1,\"a\",)", "=IF(A1 > 1, \"a\",)"),
    ] {
        assert_eq!(Engine::normalize(asal).as_deref(), Ok(normal));
        assert_eq!(Engine::normalize(normal).as_deref(), Ok(normal));
    }
}

/// Rumus yang lolos pemeriksaan tidak boleh membuat pembacaan gagal, dan teksnya tidak berubah
/// setelah masuk graph.
#[test]
fn rumus_ganjil_tidak_merusak_pembacaan() {
    let ganjil = [
        "=Tak!A1",
        "=TAKADA(1)",
        "=NAMA+1",
        "=Tb[x]",
        "=SUM(Sheet1:Sheet9!A5)",
        "=#REF!+1",
        "=A1048577",
        "=XFE1",
        "=SUM(A:A)",
        "=A1#",
        "=@A1:A3",
        "=LAMBDA(x,x+1)",
        "=LAMBDA(x,x+1)(2)",
        "={1,2;3,4}",
        "=OFFSET(A1,-5,0)",
        "=INDIRECT(\"zz\")",
        "=1e999",
        "=A1:B2 C1:D3",
        "=(A1,A2)",
        "=TODAY()",
    ];
    for f in ganjil {
        let mut e = mesin();
        if let Err(salah) = e.write(&[rumus(2, 30, f), angka(1, 1, 1.0)]) {
            assert!(
                matches!(salah, EngineError::BadFormula(_)),
                "{f}: {salah:?}"
            );
            assert_eq!(e.occupied(S), Ok(vec![]), "{f}");
            continue;
        }
        let sebelum = e.content(S, 2, 30).unwrap();
        assert!(e.value(S, 2, 30).is_ok(), "{f}: {:?}", e.value(S, 2, 30));
        assert_eq!(e.value(S, 1, 1), Ok(Value::Number(1.0)), "{f}");
        assert_eq!(e.content(S, 2, 30), Ok(sebelum), "{f}");
        // Rumus kedua di sel yang sama lewat jalur graph.
        e.write(&[rumus(2, 30, "=A1+1")]).unwrap();
        e.write(&[rumus(2, 30, f)]).unwrap();
        assert!(e.value(S, 2, 30).is_ok(), "{f}");
    }
}

#[test]
fn patch_terakhir_menang() {
    let mut e = mesin();
    e.write(&[
        rumus(1, 1, "=1+1"),
        angka(1, 1, 5.0),
        angka(1, 2, 5.0),
        rumus(1, 2, "=A1*2"),
    ])
    .unwrap();
    assert_eq!(e.content(S, 1, 1), Ok(Content::Value(Value::Number(5.0))));
    assert_eq!(e.value(S, 1, 2), Ok(Value::Number(10.0)));
    assert_eq!(e.occupied(S), Ok(vec![(1, 1), (1, 2)]));
}

/// Mesin menerima rumus ini, lalu setiap perhitungan berikutnya gagal untuk seluruh workbook.
#[test]
fn rumus_yang_mengunci_mesin_ditolak() {
    let mut e = mesin();
    e.write(&[angka(1, 1, 2.0), rumus(1, 2, "=A1*2")]).unwrap();
    for f in [
        "=[1]Lain!A1",
        "=SUM([1]Lain!A1:B2)",
        "=[@x]+1",
        "=[#This Row]",
    ] {
        let satu = e.write(&[angka(1, 1, 5.0), rumus(3, 1, f)]);
        let massal = e.write_formulas(S, 1, 1, vec![vec!["=9".into()], vec![f.into()]]);
        for hasil in [satu, massal] {
            let ditolak = matches!(
                hasil,
                Err(EngineError::Unsupported(_) | EngineError::BadFormula(_))
            );
            assert!(ditolak, "{f}: {hasil:?}");
        }
        assert_eq!(e.value(S, 1, 2), Ok(Value::Number(4.0)), "{f}");
        assert_eq!(e.occupied(S), Ok(vec![(1, 1), (1, 2)]), "{f}");
    }
}

#[test]
fn rumus_melingkar() {
    let mut e = mesin();
    // Lewat sel baru, sel lama, dan range yang memuat selnya sendiri.
    e.write(&[
        angka(1, 2, 1.0),
        rumus(1, 1, "=A1+1"),
        rumus(1, 2, "=B1"),
        rumus(3, 3, "=SUM(C1:C9)"),
    ])
    .unwrap();
    e.write(&[rumus(5, 1, "=A6"), rumus(6, 1, "=A5"), angka(7, 1, 7.0)])
        .unwrap();
    for (r, c) in [(1, 1), (1, 2), (3, 3), (5, 1), (6, 1)] {
        assert_eq!(e.value(S, r, c), Ok(error(ErrorCode::Circular)), "{r},{c}");
    }
    assert_eq!(e.value(S, 7, 1), Ok(Value::Number(7.0)));
    e.write(&[rumus(1, 1, "=A7+1")]).unwrap();
    assert_eq!(e.value(S, 1, 1), Ok(Value::Number(8.0)));
}

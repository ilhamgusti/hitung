//! Nilai sel dan penerjemahannya dari dan ke `LiteralValue`.

use formualizer_common::{
    DateSystem, ExcelError, ExcelErrorKind, LiteralValue, max_excel_serial_for,
    validate_excel_serial,
};
use formualizer_workbook::BulkCellTag;

use crate::engine::{EngineError, Result};

/// Nilai satu sel. Error rumus adalah nilai, bukan `Err`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Date(DateValue),
    Error(CellError),
}

/// Tanggal, jam, atau durasi sebagai serial Excel sistem 1900, apa pun sistem tanggal workbook-nya.
///
/// Jenisnya mengikuti isinya saat dibaca kembali: `Date` yang punya jam menjadi `DateTime`, dan
/// `Time` di luar 0 sampai 1 menjadi `Duration`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DateValue {
    pub serial: f64,
    pub kind: DateKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateKind {
    Date,
    DateTime,
    Time,
    Duration,
}

/// Error rumus. Perbandingan hanya melihat kodenya, bukan pesannya.
#[derive(Clone, Debug)]
pub struct CellError {
    pub code: ErrorCode,
    pub message: Option<String>,
}

impl PartialEq for CellError {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}

impl Eq for CellError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    Null,
    Ref,
    Name,
    Value,
    Div0,
    Na,
    Num,
    Spill,
    Calc,
    Circular,
    Unsupported,
    Other,
}

impl ErrorCode {
    /// Teks yang tampil di sel.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Null => "#NULL!",
            Self::Ref => "#REF!",
            Self::Name => "#NAME?",
            Self::Value => "#VALUE!",
            Self::Div0 => "#DIV/0!",
            Self::Na => "#N/A",
            Self::Num => "#NUM!",
            Self::Spill => "#SPILL!",
            Self::Calc => "#CALC!",
            Self::Circular => "#CIRC!",
            Self::Unsupported => "#N/IMPL!",
            Self::Other => "#ERROR!",
        }
    }

    fn kind(self) -> ExcelErrorKind {
        match self {
            Self::Null => ExcelErrorKind::Null,
            Self::Ref => ExcelErrorKind::Ref,
            Self::Name => ExcelErrorKind::Name,
            Self::Value => ExcelErrorKind::Value,
            Self::Div0 => ExcelErrorKind::Div,
            Self::Na => ExcelErrorKind::Na,
            Self::Num => ExcelErrorKind::Num,
            Self::Spill => ExcelErrorKind::Spill,
            Self::Calc => ExcelErrorKind::Calc,
            Self::Circular => ExcelErrorKind::Circ,
            Self::Unsupported => ExcelErrorKind::NImpl,
            Self::Other => ExcelErrorKind::Error,
        }
    }
}

/// Selisih serial tanggal yang sama di sistem 1900 dan 1904.
const DAYS_1904: f64 = 1462.0;

/// Nilai dalam bentuk yang disimpan mesin.
pub(crate) enum Stored {
    Literal(LiteralValue),
    /// Serial menurut sistem tanggal workbook. Ditulis langsung, tidak lewat tipe tanggal `chrono`
    /// yang membulatkan dan tidak mengenal 29 Februari 1900.
    Serial(BulkCellTag, f64),
}

pub(crate) fn to_stored(value: Value, system: DateSystem) -> Result<Stored> {
    Ok(Stored::Literal(match value {
        Value::Empty => LiteralValue::Empty,
        Value::Number(n) => LiteralValue::Number(n),
        Value::Text(t) => LiteralValue::Text(t),
        Value::Bool(b) => LiteralValue::Boolean(b),
        Value::Error(e) => LiteralValue::Error(ExcelError::new(e.code.kind())),
        Value::Date(d) => return date_to_stored(d, system),
    }))
}

fn date_to_stored(date: DateValue, system: DateSystem) -> Result<Stored> {
    let (tag, calendar) = match date.kind {
        DateKind::Date => (BulkCellTag::Date, true),
        DateKind::DateTime => (BulkCellTag::DateTime, true),
        DateKind::Time => (BulkCellTag::Time, false),
        DateKind::Duration => (BulkCellTag::Duration, false),
    };
    let serial = match system {
        DateSystem::Excel1904 if calendar => date.serial - DAYS_1904,
        _ => date.serial,
    };
    if !serial.is_finite() || (calendar && validate_excel_serial(system, serial).is_err()) {
        return Err(EngineError::Unsupported(format!(
            "serial tanggal {} di luar jangkauan sistem {system} (paling besar {})",
            date.serial,
            max_excel_serial_for(DateSystem::Excel1900),
        )));
    }
    Ok(Stored::Serial(tag, serial))
}

/// `serial` memberi serial yang tersimpan, dan hanya dipanggil untuk tanggal, jam, dan durasi.
pub(crate) fn from_literal(
    value: LiteralValue,
    system: DateSystem,
    serial: impl FnOnce() -> Option<f64>,
) -> Result<Value> {
    let kind = match value {
        LiteralValue::Empty => return Ok(Value::Empty),
        LiteralValue::Int(i) => return Ok(Value::Number(i as f64)),
        LiteralValue::Number(n) => return Ok(Value::Number(n)),
        LiteralValue::Text(t) => return Ok(Value::Text(t)),
        LiteralValue::Boolean(b) => return Ok(Value::Bool(b)),
        LiteralValue::Error(e) => return from_error(e).map(Value::Error),
        LiteralValue::Pending => {
            return Err(EngineError::Internal("nilai belum selesai dihitung".into()));
        }
        LiteralValue::Array(_) => {
            return Err(EngineError::Internal("array di dalam satu sel".into()));
        }
        LiteralValue::Date(_) => DateKind::Date,
        LiteralValue::DateTime(_) => DateKind::DateTime,
        LiteralValue::Time(_) => DateKind::Time,
        LiteralValue::Duration(_) => DateKind::Duration,
    };
    let serial = serial()
        .or_else(|| value.as_serial_number_for(system))
        .ok_or_else(|| EngineError::Internal("tanggal tanpa serial".into()))?;
    let serial = match (system, kind) {
        (DateSystem::Excel1904, DateKind::Date | DateKind::DateTime) => serial + DAYS_1904,
        _ => serial,
    };
    Ok(Value::Date(DateValue { serial, kind }))
}

fn from_error(error: ExcelError) -> Result<CellError> {
    let code = match error.kind {
        ExcelErrorKind::Null => ErrorCode::Null,
        ExcelErrorKind::Ref => ErrorCode::Ref,
        ExcelErrorKind::Name => ErrorCode::Name,
        ExcelErrorKind::Value => ErrorCode::Value,
        ExcelErrorKind::Div => ErrorCode::Div0,
        ExcelErrorKind::Na => ErrorCode::Na,
        ExcelErrorKind::Num => ErrorCode::Num,
        ExcelErrorKind::Spill => ErrorCode::Spill,
        ExcelErrorKind::Calc => ErrorCode::Calc,
        ExcelErrorKind::Circ => ErrorCode::Circular,
        ExcelErrorKind::NImpl => ErrorCode::Unsupported,
        ExcelErrorKind::Cancelled => {
            return Err(EngineError::Internal("perhitungan dibatalkan".into()));
        }
        _ => ErrorCode::Other,
    };
    Ok(CellError {
        code,
        message: error.message().map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Engine::new` selalu memakai sistem 1900; workbook 1904 baru ada setelah pembaca XLSX.
    #[test]
    fn tanggal_1904_menjadi_serial_1900() {
        let system = DateSystem::Excel1904;
        for (kind, serial, stored) in [
            (DateKind::Date, 46_379.0, 44_917.0),
            (DateKind::DateTime, 46_379.25, 44_917.25),
            (DateKind::Time, 0.25, 0.25),
            (DateKind::Duration, 2.25, 2.25),
        ] {
            let date = DateValue { serial, kind };
            let Ok(Stored::Serial(_, n)) = to_stored(Value::Date(date), system) else {
                panic!("{kind:?}")
            };
            assert_eq!(n, stored);
        }
        for stored in [44_917.0, 44_917.25] {
            let literal = LiteralValue::try_from_serial_number_for(system, stored).unwrap();
            for serial in [None, Some(stored)] {
                let Ok(Value::Date(d)) = from_literal(literal.clone(), system, || serial) else {
                    panic!()
                };
                assert_eq!(d.serial, stored + 1462.0);
            }
        }
        // 1 Januari 1904 adalah tanggal pertama sistem 1904.
        let date = |serial| {
            Value::Date(DateValue {
                serial,
                kind: DateKind::Date,
            })
        };
        assert!(to_stored(date(1462.0), system).is_ok());
        assert!(matches!(
            to_stored(date(1461.0), system),
            Err(EngineError::Unsupported(_))
        ));
    }

    #[test]
    fn nilai_mesin_yang_bukan_nilai_sel() {
        let baca = |v| from_literal(v, DateSystem::Excel1900, || None);
        assert_eq!(baca(LiteralValue::Int(3)), Ok(Value::Number(3.0)));
        let batal = LiteralValue::Error(ExcelError::new(ExcelErrorKind::Cancelled));
        for v in [LiteralValue::Pending, batal, LiteralValue::Array(vec![])] {
            assert!(matches!(baca(v), Err(EngineError::Internal(_))));
        }
        let pesan = ExcelError::new(ExcelErrorKind::Value).with_message("kenapa");
        let Ok(Value::Error(e)) = baca(LiteralValue::Error(pesan)) else {
            panic!()
        };
        assert_eq!(
            (e.code, e.message.as_deref()),
            (ErrorCode::Value, Some("kenapa"))
        );
    }
}

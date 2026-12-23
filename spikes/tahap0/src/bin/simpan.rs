//! simpan <rebuild|preserve> <masuk.xlsx> <keluar.xlsx> — ubah Data!A2 menjadi 123 lalu simpan
use formualizer_common::LiteralValue as V;
use formualizer_workbook::{
    LoadStrategy, NativeXlsxAdapter, SpreadsheetReader, Workbook, WorkbookConfig, XlsxRecalculateOptions,
};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, mode, masuk, keluar] = &a[..] else { panic!("pakai: simpan <mode> <masuk> <keluar>") };
    let bytes = std::fs::read(masuk).unwrap();
    let mut wb = match mode.as_str() {
        "rebuild" => {
            let adapter = NativeXlsxAdapter::open_bytes(bytes).unwrap();
            Workbook::from_reader(adapter, LoadStrategy::EagerAll, WorkbookConfig::interactive()).unwrap()
        }
        "preserve" => Workbook::open_preserving(bytes, XlsxRecalculateOptions::default()).unwrap(),
        m => panic!("mode tidak dikenal: {m}"),
    };
    wb.set_value("Data", 2, 1, V::Number(123.0)).unwrap();
    wb.evaluate_all().unwrap();
    if mode == "rebuild" {
        std::fs::write(keluar, wb.to_xlsx_bytes().unwrap()).unwrap();
    } else {
        println!("{:?}", wb.preservation_status());
        wb.save_preserving(std::path::Path::new(keluar)).unwrap();
    }
}

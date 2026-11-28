use std::error::Error;
use std::fs::{self, File};

// Чтение csv файла
pub fn read_csv(file_path: &str) -> Result<Vec<csv::StringRecord>, Box<dyn Error>> {
    // "?"" — это оператор проброса ошибки. Он читается так:
    // «если значение Ok — распакуй его и продолжай;
    // если Err — немедленно верни эту ошибку из текущей функции».
    let file = File::open(file_path)?;
    let mut rdr = csv::Reader::from_reader(file);

    let records = rdr.records().collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

pub fn inspect_csv(path: &str) -> Result<(), Box<dyn Error>> {
    let metadata = fs::metadata(path)?;
    let size_mb = metadata.len() as f64 / (1024.0 * 1024.0);
    println!("File size: {} megabytes", size_mb);

    let file = File::open(path)?;
    let mut rdr = csv::Reader::from_reader(file);

    let headers = rdr.headers()?;
    println!("Headers: {:?}", headers);

    Ok(())
}

// Запись csv файла
pub fn write_csv(
    output_path: &str,
    headers: &[&str],
    data: &[csv::StringRecord],
) -> Result<(), Box<dyn Error>> {
    let mut wtr = csv::Writer::from_path(output_path)?;
    wtr.write_record(headers)?;

    for row in data {
        wtr.write_record(row)?;
    }

    wtr.flush()?;
    Ok(())
}

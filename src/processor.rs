use csv::StringRecord;
use rayon::prelude::*;
use std::error::Error;

pub fn mean(data: &[StringRecord], col_index: usize) -> Option<f64> {
    let mut sum = 0.0;
    let mut count = 0;

    for row in data {
        let Some(cell) = row.get(col_index) else {
            continue;
        };
        let Ok(value) = cell.trim().parse::<f64>() else {
            continue;
        };

        sum += value;
        count += 1;
    }

    if count > 0 {
        Some(sum / count as f64)
    } else {
        None
    }
}

pub fn var(data: &[StringRecord], col_index: usize) -> Option<f64> {
    let mean = mean(data, col_index)?;

    let mut sum_sq = 0.0;
    let mut count = 0usize;

    for row in data {
        let Some(cell) = row.get(col_index) else {
            continue;
        };
        let Ok(value) = cell.trim().parse::<f64>() else {
            continue;
        };

        let diff = value - mean;
        sum_sq += diff * diff;
        count += 1;
    }

    if count > 0 {
        Some(sum_sq / count as f64)
    } else {
        None
    }
}

pub fn calc_sqrt(
    data: &[StringRecord],
    col_index: usize,
) -> Result<Vec<StringRecord>, Box<dyn Error>> {
    let mut updated_data = Vec::with_capacity(data.len());

    for row in data {
        let value = row
            .get(col_index)
            .ok_or_else(|| format!("row has no column {col_index}: {row:?}"))?
            .trim()
            .parse::<f64>()?;

        let squared = (value * value).to_string();

        let new_row = row
            .iter()
            .chain(std::iter::once(squared.as_str()))
            .collect::<StringRecord>();

        updated_data.push(new_row);
    }

    Ok(updated_data)
}

pub fn calc_log(
    data: &[StringRecord],
    col_index: usize,
) -> Result<Vec<StringRecord>, Box<dyn Error>> {
    let mut updated_data = Vec::with_capacity(data.len());

    for row in data {
        let value = row
            .get(col_index)
            .ok_or_else(|| format!("row has no column {col_index}: {row:?}"))?
            .trim()
            .parse::<f64>()?;

        let log_value = value.log10().to_string();

        let new_row = row
            .iter()
            .chain(std::iter::once(log_value.as_str()))
            .collect::<StringRecord>();

        updated_data.push(new_row);
    }

    Ok(updated_data)
}

pub fn processed(
    data: &[StringRecord],
    col_index: usize,
) -> Result<Vec<StringRecord>, Box<dyn Error>> {
    let with_sqrt = calc_sqrt(data, col_index)?;
    let with_log = calc_log(&with_sqrt, col_index)?;
    Ok(with_log)
}

//*
//* МЕТОДЫ МНОГОПОТОЧНОЙ ОБРАБОТКИ ДАННЫХ
//*

pub fn multi_threading_sqrt(
    data: &[StringRecord],
    col_index: usize,
) -> Result<Vec<StringRecord>, Box<dyn Error + Send + Sync>> {
    data.par_iter()
        .map(
            |record| -> Result<StringRecord, Box<dyn Error + Send + Sync>> {
                let value = record
                    .get(col_index)
                    .ok_or_else(|| format!("row has no column {col_index}"))?
                    .trim()
                    .parse::<f64>()?;

                let squared = (value * value).to_string();

                Ok(record
                    .iter()
                    .chain(std::iter::once(squared.as_str()))
                    .collect::<StringRecord>())
            },
        )
        .collect()
}

pub fn multi_threading_log(
    data: &[StringRecord],
    col_index: usize,
) -> Result<Vec<StringRecord>, Box<dyn Error + Send + Sync>> {
    data.par_iter()
        .map(
            |record| -> Result<StringRecord, Box<dyn Error + Send + Sync>> {
                let value = record
                    .get(col_index)
                    .ok_or_else(|| format!("row has no column {col_index}"))?
                    .trim()
                    .parse::<f64>()?;

                let log = value.log10().to_string();

                Ok(record
                    .iter()
                    .chain(std::iter::once(log.as_str()))
                    .collect::<StringRecord>())
            },
        )
        .collect()
}

use csv::StringRecord;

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

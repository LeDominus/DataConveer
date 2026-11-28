use csv::StringRecord;

use data_conveer::pipeline::processed_par;
use data_conveer::processor::{
    calc_log, calc_sqrt, mean, multi_threading_log, multi_threading_sqrt, processed, var,
};

fn record(fields: &[&str]) -> StringRecord {
    StringRecord::from(fields.to_vec())
}

fn records(rows: &[&[&str]]) -> Vec<StringRecord> {
    rows.iter().map(|fields| record(fields)).collect()
}

fn field(record: &StringRecord, index: usize) -> &str {
    record.get(index).expect("field must exist")
}

fn assert_close(actual: &str, expected: f64) {
    let actual: f64 = actual
        .parse()
        .unwrap_or_else(|_| panic!("not a number: '{actual}'"));
    assert!(
        (actual - expected).abs() < 1e-12,
        "expected {expected}, got {actual}"
    );
}

// -------------------------------------------------------------------- mean

#[test]
fn mean_of_known_values() {
    let data = records(&[&["1"], &["2"], &["3"], &["4"]]);
    assert_eq!(mean(&data, 0), Some(2.5));
}

#[test]
fn mean_skips_non_numeric_values() {
    let data = records(&[&["1"], &["abc"], &["3"]]);
    assert_eq!(mean(&data, 0), Some(2.0));
}

#[test]
fn mean_is_none_without_numbers() {
    let data = records(&[&["a"], &["b"]]);
    assert_eq!(mean(&data, 0), None);
}

#[test]
fn mean_is_none_when_column_missing() {
    let data = records(&[&["only-one-field"]]);
    assert_eq!(mean(&data, 1), None);
}

#[test]
fn mean_is_none_for_empty_data() {
    assert_eq!(mean(&[], 0), None);
}

// --------------------------------------------------------------------- var

#[test]
fn var_of_known_values() {
    let data = records(&[&["1"], &["2"], &["3"], &["4"]]);
    assert_eq!(var(&data, 0), Some(1.25));
}

#[test]
fn var_of_constant_values_is_zero() {
    let data = records(&[&["5"], &["5"], &["5"]]);
    assert_eq!(var(&data, 0), Some(0.0));
}

#[test]
fn var_is_none_without_numbers() {
    let data = records(&[&["a"]]);
    assert_eq!(var(&data, 0), None);
}

#[test]
fn var_is_none_for_empty_data() {
    assert_eq!(var(&[], 0), None);
}

// ---------------------------------------------------------------- calc_sqrt

#[test]
fn calc_sqrt_appends_squared_value() {
    let data = records(&[&["t", "2"], &["t", "3"]]);
    let result = calc_sqrt(&data, 1).unwrap();

    assert_eq!(result.len(), 2);
    assert_eq!(field(&result[0], 0), "t");
    assert_eq!(field(&result[0], 1), "2");
    assert_close(field(&result[0], 2), 4.0);
    assert_close(field(&result[1], 2), 9.0);
}

#[test]
fn calc_sqrt_fails_on_missing_column() {
    let data = records(&[&["only-one"]]);
    assert!(calc_sqrt(&data, 1).is_err());
}

#[test]
fn calc_sqrt_fails_on_non_numeric_value() {
    let data = records(&[&["t", "abc"]]);
    assert!(calc_sqrt(&data, 1).is_err());
}

// ----------------------------------------------------------------- calc_log

#[test]
fn calc_log_appends_log10() {
    let data = records(&[&["t", "100"]]);
    let result = calc_log(&data, 1).unwrap();

    assert_eq!(result.len(), 1);
    assert_close(field(&result[0], 2), 2.0);
}

#[test]
fn calc_log_fails_on_missing_column() {
    let data = records(&[&["only-one"]]);
    assert!(calc_log(&data, 1).is_err());
}

// ---------------------------------------------------------------- processed

#[test]
fn processed_appends_square_then_log() {
    let data = records(&[&["t", "2"]]);
    let result = processed(&data, 1).unwrap();

    assert_eq!(result.len(), 1);
    assert_eq!(field(&result[0], 0), "t");
    assert_eq!(field(&result[0], 1), "2");
    assert_close(field(&result[0], 2), 4.0);
    assert_close(field(&result[0], 3), 2.0_f64.log10());
}

// ------------------------------------------------- многопоточные реализации

fn sample_rows(count: usize) -> Vec<StringRecord> {
    (0..count)
        .map(|i| {
            let value = i as f64 * 1.5 + 0.25;
            record(&["2026-01-01T00:00:00Z", &format!("{value:.4}")])
        })
        .collect()
}

#[test]
fn multi_threading_sqrt_matches_sequential() {
    let data = sample_rows(500);

    let sequential = calc_sqrt(&data, 1).unwrap();
    let parallel = multi_threading_sqrt(&data, 1).unwrap();

    assert_eq!(sequential, parallel, "order and values must be identical");
}

#[test]
fn multi_threading_log_matches_sequential() {
    let data = sample_rows(500);

    let sequential = calc_log(&data, 1).unwrap();
    let parallel = multi_threading_log(&data, 1).unwrap();

    assert_eq!(sequential, parallel, "order and values must be identical");
}

#[test]
fn processed_par_matches_sequential_processed() {
    let data = sample_rows(500);

    let sequential = processed(&data, 1).unwrap();
    let parallel = processed_par(&data, 1).unwrap();

    assert_eq!(sequential, parallel, "order and values must be identical");
}

#[test]
fn processed_par_propagates_errors() {
    let data = records(&[&["t", "abc"]]);
    assert!(processed_par(&data, 1).is_err());
}

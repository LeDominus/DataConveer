use csv::StringRecord;

use data_conveer::processor::{mean, var};

fn record(fields: &[&str]) -> StringRecord {
    StringRecord::from(fields.to_vec())
}

fn records(rows: &[&[&str]]) -> Vec<StringRecord> {
    rows.iter().map(|fields| record(fields)).collect()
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

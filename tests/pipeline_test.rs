mod common;

use std::path::Path;

use data_conveer::pipeline::{run, PipelineConfig};
use data_conveer::value::DataType;

const INPUT_CSV: &str = "\
Timestamp,Value,Category,Count,Ratio,Flag
2026-01-01T00:00:00Z,0.2500,A,0,0.0000,0
2026-01-01T00:00:01Z,1.7500,B,1,0.0100,1
2026-01-01T00:00:02Z,3.2500,C,2,0.0200,0
2026-01-01T00:00:03Z,4.7500,D,3,0.0300,1
2026-01-01T00:00:04Z,6.2500,E,4,0.0400,0
";

const OUTPUT_HEADER: &str =
    "Timestamp,Value,Category,Count,Ratio,Flag,Value_squared,Value_log10";

fn config(dir: &Path, input: &Path, output: &Path, chunk_size: usize) -> PipelineConfig {
    PipelineConfig {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        temp_dir: dir.join("tmp"),
        chunk_size,
        value_column: "Value".to_string(),
        dtypes: vec![
            DataType::Str,   // Timestamp
            DataType::Float, // Value
            DataType::Str,   // Category
            DataType::Int,   // Count
            DataType::Float, // Ratio
            DataType::Int,   // Flag
        ],
        keep_temp: false,
    }
}

fn field(line: &str, index: usize) -> &str {
    line.split(',').nth(index).expect("field must exist")
}

fn parse_field(line: &str, index: usize) -> f64 {
    field(line, index)
        .parse()
        .unwrap_or_else(|_| panic!("field #{index} is not a number: '{line}'"))
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn run_processes_all_rows_and_preserves_order() {
    let dir = common::temp_dir("pipeline_basic");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    common::write_file(&input, INPUT_CSV);

    let stats = run(&config(&dir, &input, &output, 2)).unwrap();

    assert_eq!(stats.rows, 5);
    assert_eq!(stats.chunks, 3, "5 rows with chunk_size 2 -> 3 chunks");

    let lines = common::read_lines(&output);
    assert_eq!(lines.len(), 6, "header + 5 rows");
    assert_eq!(lines[0], OUTPUT_HEADER);

    let values = [0.25_f64, 1.75, 3.25, 4.75, 6.25];

    for (index, line) in lines[1..].iter().enumerate() {
        assert_eq!(line.split(',').count(), 8, "8 fields in row {index}");

        // сквозные колонки должны остаться байт-в-байт
        assert_eq!(field(line, 0), format!("2026-01-01T00:00:0{index}Z"));

        let value = values[index];
        assert_close(parse_field(line, 1), value);
        assert_close(parse_field(line, 6), value * value);
        assert_close(parse_field(line, 7), value.log10());
    }

    let leftover = std::fs::read_dir(&config(&dir, &input, &output, 2).temp_dir)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(leftover, 0, "temp chunks must be cleaned up");

    common::cleanup(&dir);
}

#[test]
fn run_rejects_unknown_value_column() {
    let dir = common::temp_dir("pipeline_unknown_column");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    common::write_file(&input, INPUT_CSV);

    let mut cfg = config(&dir, &input, &output, 2);
    cfg.value_column = "Valu".to_string();

    let err = run(&cfg).unwrap_err();
    assert!(
        err.to_string().contains("Valu"),
        "error must mention the column name, got: {err}"
    );
    assert!(!output.exists(), "no output must be produced on error");

    common::cleanup(&dir);
}

#[test]
fn run_rejects_dtype_count_mismatch() {
    let dir = common::temp_dir("pipeline_dtypes");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    common::write_file(&input, INPUT_CSV);

    let mut cfg = config(&dir, &input, &output, 2);
    cfg.dtypes.pop();

    let err = run(&cfg).unwrap_err();
    assert!(
        err.to_string().contains("mismatch"),
        "error must explain schema mismatch, got: {err}"
    );

    common::cleanup(&dir);
}

#[test]
fn run_rejects_zero_chunk_size() {
    let dir = common::temp_dir("pipeline_zero_chunk");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    common::write_file(&input, INPUT_CSV);

    let err = run(&config(&dir, &input, &output, 0)).unwrap_err();
    assert!(
        err.to_string().contains("chunk_size"),
        "error must mention chunk_size, got: {err}"
    );

    common::cleanup(&dir);
}

#[test]
fn run_keeps_temp_files_when_requested() {
    let dir = common::temp_dir("pipeline_keep_temp");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    common::write_file(&input, INPUT_CSV);

    let mut cfg = config(&dir, &input, &output, 2);
    cfg.keep_temp = true;

    let stats = run(&cfg).unwrap();
    assert_eq!(stats.chunks, 3);

    let temp_files = std::fs::read_dir(&cfg.temp_dir)
        .expect("temp dir must exist")
        .count();
    assert_eq!(temp_files, 3, "keep_temp must preserve chunk files");

    common::cleanup(&dir);
}

#[test]
fn run_handles_header_only_file() {
    let dir = common::temp_dir("pipeline_empty");
    let input = dir.join("input.csv");
    let output = dir.join("output.csv");
    common::write_file(
        &input,
        "Timestamp,Value,Category,Count,Ratio,Flag\n",
    );

    let stats = run(&config(&dir, &input, &output, 2)).unwrap();

    assert_eq!(stats.rows, 0);
    assert_eq!(stats.chunks, 0);

    let lines = common::read_lines(&output);
    assert_eq!(lines, vec![OUTPUT_HEADER.to_string()]);

    common::cleanup(&dir);
}

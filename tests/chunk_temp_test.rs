use std::fs;
use std::path::{Path, PathBuf};

use data_conveer::pipeline::{PipelineConfig, run};
use data_conveer::value::DataType;

const CHUNK_SIZE: usize = 100;
const TOTAL_ROWS: usize = 1_500;
const BAD_ROW: usize = 950;

fn write_input(path: &Path) {
    let mut s = String::from("Timestamp,Value,Category,Count,Ratio,Flag\n");
    for i in 0..TOTAL_ROWS {
        let value = if i == BAD_ROW {
            "not_a_number".to_string()
        } else {
            format!("{}.5", i + 1)
        };
        s.push_str(&format!("2024-01-01T00:00:{i:05},{value},cat,{i},0.5,1\n"));
    }
    fs::write(path, s).unwrap();
}

fn config(root: &Path, keep_temp: bool) -> PipelineConfig {
    PipelineConfig {
        input: root.join("input.csv"),
        output: root.join("out").join("result.csv"),
        temp_dir: root.join("tmp"),
        chunk_size: CHUNK_SIZE,
        value_column: "Value".to_string(),
        dtypes: vec![
            DataType::Str,
            DataType::Float,
            DataType::Str,
            DataType::Int,
            DataType::Float,
            DataType::Int,
        ],
        keep_temp,
    }
}

fn setup() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("out")).unwrap();
    write_input(&root.path().join("input.csv"));
    root
}

fn list(dir: &Path) -> Vec<PathBuf> {
    match fs::read_dir(dir) {
        Ok(rd) => rd.map(|e| e.unwrap().path()).collect(),
        Err(_) => Vec::new(), // папки нет, значит и мусора нет
    }
}

fn name(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn error_in_middle_leaves_no_garbage() {
    let root = setup();
    let cfg = config(root.path(), false);

    let result = run(&cfg);
    assert!(result.is_err(), "ожидалась ошибка на битой строке");

    let tmp_files = list(&cfg.temp_dir);
    assert!(
        tmp_files.iter().all(|p| !name(p).starts_with("chunk_")),
        "остались chunk-файлы: {tmp_files:?}"
    );

    let out_files = list(cfg.output.parent().unwrap());
    assert!(!cfg.output.exists(), "итоговый файл не должен существовать");
    assert!(
        out_files
            .iter()
            .all(|p| !name(p).ends_with(".tmp") && !name(p).starts_with(".tmp")),
        "остался временный файл рядом с результатом: {out_files:?}"
    );
}

#[test]
fn keep_temp_preserves_chunks_written_before_error() {
    let root = setup();
    let cfg = config(root.path(), true);

    assert!(run(&cfg).is_err());

    let chunks = list(&cfg.temp_dir)
        .into_iter()
        .filter(|p| name(p).starts_with("chunk_"))
        .count();
    assert!(
        chunks >= 9,
        "ожидалось не меньше 9 записанных chunk, найдено {chunks}"
    );
    assert!(!cfg.output.exists());
}

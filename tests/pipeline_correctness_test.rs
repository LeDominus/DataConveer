use std::fs;
use std::path::{Path, PathBuf};

use data_conveer::pipeline::{PipelineConfig, run};
use data_conveer::value::DataType;

const CHUNK_SIZE: usize = 100;
const TOTAL_ROWS: usize = 1_050; // 10 полных chunk + неполный на 50 строк

fn write_input(path: &Path) {
    let mut s = String::from("Timestamp,Value,Category,Count,Ratio,Flag\n");
    for i in 0..TOTAL_ROWS {
        // Value = i + 1.5, Count = i: по ним проверяем и порядок, и вычисления
        s.push_str(&format!(
            "2024-01-01T00:00:{i:05},{}.5,cat,{i},0.5,1\n",
            i + 1
        ));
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

fn chunk_files(dir: &Path) -> Vec<PathBuf> {
    match fs::read_dir(dir) {
        Ok(rd) => rd
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("chunk_")
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn read_output(path: &Path) -> Vec<csv::StringRecord> {
    // has_headers(false): заголовок читаем как обычную строку и проверяем сами
    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_path(path)
        .unwrap()
        .records()
        .map(|r| r.unwrap())
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

#[test]
fn output_has_all_rows_in_order_with_correct_values() {
    let root = setup();
    let cfg = config(root.path(), false);

    let stats = run(&cfg).unwrap();
    assert_eq!(stats.rows, TOTAL_ROWS);
    assert_eq!(stats.chunks, TOTAL_ROWS.div_ceil(CHUNK_SIZE)); // 11

    let all = read_output(&cfg.output);

    // 1 заголовок + все строки данных
    assert_eq!(
        all.len(),
        TOTAL_ROWS + 1,
        "потеряны или продублированы строки"
    );

    // заголовок ровно один и стоит первым
    let header_count = all.iter().filter(|r| &r[0] == "Timestamp").count();
    assert_eq!(header_count, 1, "заголовок встречается {header_count} раз");
    assert_eq!(
        all[0].iter().collect::<Vec<_>>(),
        [
            "Timestamp",
            "Value",
            "Category",
            "Count",
            "Ratio",
            "Flag",
            "Value_squared",
            "Value_log10"
        ]
    );

    let rows = &all[1..];

    // порядок: Count (колонка 3) должен идти 0, 1, 2, ... без перестановок
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(
            r[3].parse::<usize>().unwrap(),
            i,
            "нарушен порядок на строке {i}"
        );
    }

    // значения на границах: первая, стык chunk #0/#1, стык с неполным, последняя
    for &i in &[
        0,
        CHUNK_SIZE - 1,
        CHUNK_SIZE,
        TOTAL_ROWS - CHUNK_SIZE / 2,
        TOTAL_ROWS - 1,
    ] {
        let v = i as f64 + 1.5;
        let squared: f64 = rows[i][6].parse().unwrap();
        let log10: f64 = rows[i][7].parse().unwrap();
        assert!(
            close(squared, v * v),
            "строка {i}: squared {squared} != {}",
            v * v
        );
        assert!(
            close(log10, v.log10()),
            "строка {i}: log10 {log10} != {}",
            v.log10()
        );
    }
}

#[test]
fn temp_dir_is_empty_after_success() {
    let root = setup();
    let cfg = config(root.path(), false);

    run(&cfg).unwrap();

    assert!(
        chunk_files(&cfg.temp_dir).is_empty(),
        "остались chunk-файлы"
    );
    assert!(cfg.output.exists());
}

#[test]
fn keep_temp_keeps_exactly_stats_chunks_files() {
    let root = setup();
    let cfg = config(root.path(), true);

    let stats = run(&cfg).unwrap();

    let mut names: Vec<String> = chunk_files(&cfg.temp_dir)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();

    assert_eq!(names.len(), stats.chunks);
    assert_eq!(names.first().unwrap(), "chunk_000000.csv");
    assert_eq!(
        names.last().unwrap(),
        &format!("chunk_{:06}.csv", stats.chunks - 1)
    );
}

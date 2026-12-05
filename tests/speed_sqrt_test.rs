//! Сравнение последовательной и параллельной обработки проекции.
//!
//! Запуск:
//!   cargo test --release -- --nocapture speed
//!
//! В debug-сборке тест работает на маленьком синтетическом наборе:
//! замерять скорость в debug бессмысленно, там оптимизации выключены.

use std::hint::black_box;
use std::time::{Duration, Instant};

use csv::StringRecord;

use data_conveer::expressions::{BinaryOp, Expr, UnaryOp};
use data_conveer::projection::Projection;
use data_conveer::schema::{Column, Schema};
use data_conveer::value::DataType;

/// Сколько строк генерировать в release-сборке.
const SYNTHETIC_ROWS_RELEASE: usize = 200_000;
/// Сколько строк генерировать в debug-сборке, чтобы `cargo test` не висел.
const SYNTHETIC_ROWS_DEBUG: usize = 20_000;
/// Сколько раз повторять замер, чтобы сгладить шум планировщика ОС.
const RUNS: usize = 3;
/// Номер колонки `Value` в тестовом наборе.
const VALUE_COLUMN: usize = 1;

fn schema() -> Schema {
    Schema::new(vec![
        Column::new("Timestamp", DataType::Str),
        Column::new("Value", DataType::Float),
    ])
    .expect("schema must be valid")
}

/// Та же проекция, что собирает `pipeline::run`.
fn projection() -> Projection {
    let value = || Expr::Col(VALUE_COLUMN);

    Projection::new(vec![
        ("Timestamp".into(), Expr::Col(0)),
        ("Value".into(), Expr::Col(VALUE_COLUMN)),
        (
            "Value_squared".into(),
            Expr::Binary(BinaryOp::Mul, Box::new(value()), Box::new(value())),
        ),
        (
            "Value_log10".into(),
            Expr::Unary(UnaryOp::Log10, Box::new(value())),
        ),
    ])
    .expect("projection must be valid")
}

fn rows_count() -> usize {
    if cfg!(debug_assertions) {
        SYNTHETIC_ROWS_DEBUG
    } else {
        SYNTHETIC_ROWS_RELEASE
    }
}

/// Тестовые данные: тот же формат, что у `data/test_csv.csv`.
fn synthetic_rows(n: usize) -> Vec<StringRecord> {
    (0..n)
        .map(|i| {
            let value = i as f64 * 1.5 + 0.25;
            StringRecord::from(vec![
                format!("2026-01-01T00:00:{:02}Z", i % 60),
                format!("{value:.4}"),
            ])
        })
        .collect()
}

/// Лучшее время из `runs` прогонов: минимум устойчивее среднего,
/// потому что шум планировщика только добавляет время.
fn best_of<T>(runs: usize, mut f: impl FnMut() -> T) -> (T, Duration) {
    let mut result = black_box(f()); // прогрев: страницы памяти, кеши, пул потоков
    let mut best = Duration::MAX;

    for _ in 0..runs {
        let started = Instant::now();
        result = black_box(f());
        best = best.min(started.elapsed());
    }

    (result, best)
}

#[test]
fn parallel_projection_matches_sequential() {
    let rows = synthetic_rows(rows_count());
    let projection = projection();
    let schema = schema();

    let sequential = projection
        .project_chunk(&schema, &rows)
        .expect("sequential projection failed");
    let parallel = projection
        .project_chunk_par(&schema, &rows)
        .expect("parallel projection failed");

    assert_eq!(sequential.len(), parallel.len(), "different row count");

    for (i, (a, b)) in sequential.iter().zip(parallel.iter()).enumerate() {
        assert_eq!(a, b, "row {i} differs");
    }
}

#[test]
fn projection_speed_comparison() {
    let rows = synthetic_rows(rows_count());
    let projection = projection();
    let schema = schema();
    let n = rows.len();

    let (sequential, seq_time) = best_of(RUNS, || {
        projection
            .project_chunk(&schema, &rows)
            .expect("sequential failed")
    });
    drop(sequential); // не держим в памяти оба результата одновременно

    let (parallel, par_time) = best_of(RUNS, || {
        projection
            .project_chunk_par(&schema, &rows)
            .expect("parallel failed")
    });
    drop(parallel);

    let seq_rate = n as f64 / seq_time.as_secs_f64();
    let par_rate = n as f64 / par_time.as_secs_f64();
    let speedup = seq_time.as_secs_f64() / par_time.as_secs_f64();

    println!("\n=== projection speed test ===");
    println!("rows:           {n}");
    println!("rayon threads:  {}", rayon::current_num_threads());
    println!("runs:           {RUNS} (best time)");
    println!("sequential:     {seq_time:.2?}   {seq_rate:.0} rows/s");
    println!("parallel:       {par_time:.2?}   {par_rate:.0} rows/s");
    println!("speedup:        {speedup:.2}x");
    println!("=============================\n");

    if cfg!(debug_assertions) {
        println!("NOTE: debug build — run `cargo test --release -- --nocapture speed`");
    }

    // Проверяем не скорость (она зависит от машины), а что замеры состоялись.
    assert!(seq_time > Duration::ZERO);
    assert!(par_time > Duration::ZERO);
}

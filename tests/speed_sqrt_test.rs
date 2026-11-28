//! Сравнение последовательной и параллельной обработки `calc_sqrt`.
//!
//! Запуск:
//!   cargo test --release -- --nocapture sqrt
//!
//! В debug-сборке тест работает на маленьком синтетическом наборе:
//! замерять скорость в debug бессмысленно, там оптимизации выключены.

use std::hint::black_box;
use std::time::{Duration, Instant};

use csv::StringRecord;

use data_conveer::processor::{calc_sqrt, multi_threading_sqrt};
use data_conveer::reader::read_csv;

/// Сколько строк генерировать, если реального файла нет (release).
const SYNTHETIC_ROWS_RELEASE: usize = 200_000;
/// Сколько строк генерировать в debug-сборке, чтобы `cargo test` не висел.
const SYNTHETIC_ROWS_DEBUG: usize = 20_000;
/// Сколько раз повторять замер, чтобы сгладить шум планировщика ОС.
const RUNS: usize = 3;
/// Номер колонки `Value` в тестовом CSV.
const VALUE_COLUMN: usize = 1;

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

/// Берём реальный файл, если он есть; иначе — синтетику.
fn load_rows() -> (Vec<StringRecord>, &'static str) {
    if cfg!(debug_assertions) {
        return (
            synthetic_rows(SYNTHETIC_ROWS_DEBUG),
            "synthetic (debug build, timings are meaningless)",
        );
    }

    match read_csv("data/test_csv.csv") {
        Ok(rows) if !rows.is_empty() => (rows, "data/test_csv.csv"),
        _ => (
            synthetic_rows(SYNTHETIC_ROWS_RELEASE),
            "synthetic (data/test_csv.csv not found)",
        ),
    }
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
fn parallel_sqrt_matches_sequential() {
    let (rows, source) = load_rows();

    let sequential = calc_sqrt(&rows, VALUE_COLUMN).expect("sequential calc_sqrt failed");
    let parallel = multi_threading_sqrt(&rows, VALUE_COLUMN).expect("parallel calc_sqrt failed");

    assert_eq!(
        sequential.len(),
        parallel.len(),
        "different row count (source: {source})"
    );

    for (i, (a, b)) in sequential.iter().zip(parallel.iter()).enumerate() {
        assert_eq!(a, b, "row {i} differs (source: {source})");
    }
}

#[test]
fn sqrt_speed_comparison() {
    let (rows, source) = load_rows();
    let n = rows.len();

    let (sequential, seq_time) = best_of(RUNS, || {
        calc_sqrt(&rows, VALUE_COLUMN).expect("sequential failed")
    });
    drop(sequential); // не держим в памяти оба результата одновременно

    let (parallel, par_time) = best_of(RUNS, || {
        multi_threading_sqrt(&rows, VALUE_COLUMN).expect("parallel failed")
    });
    drop(parallel);

    let seq_rate = n as f64 / seq_time.as_secs_f64();
    let par_rate = n as f64 / par_time.as_secs_f64();
    let speedup = seq_time.as_secs_f64() / par_time.as_secs_f64();

    println!("\n=== calc_sqrt speed test ===");
    println!("source:         {source}");
    println!("rows:           {n}");
    println!("rayon threads:  {}", rayon::current_num_threads());
    println!("runs:           {RUNS} (best time)");
    println!("sequential:     {seq_time:.2?}   {seq_rate:.0} rows/s");
    println!("parallel:       {par_time:.2?}   {par_rate:.0} rows/s");
    println!("speedup:        {speedup:.2}x");
    println!("============================\n");

    if cfg!(debug_assertions) {
        println!("NOTE: debug build — run `cargo test --release -- --nocapture sqrt`");
    }

    // Проверяем не скорость (она зависит от машины), а что замеры состоялись.
    assert!(seq_time > Duration::ZERO);
    assert!(par_time > Duration::ZERO);
}

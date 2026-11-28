use data_conveer::error::PipelineError;
use data_conveer::pipeline::{run, PipelineConfig};
use data_conveer::value::DataType;
use std::path::PathBuf;

fn main() -> Result<(), PipelineError> {
    let cfg = PipelineConfig {
        input: PathBuf::from("data/test_csv.csv"),
        output: PathBuf::from("data/processed_csv.csv"),
        temp_dir: PathBuf::from("data/tmp"),
        chunk_size: 100_000,
        dtypes: vec![
            DataType::Str,   // Timestamp
            DataType::Float, // Value
            DataType::Str,   // Category
            DataType::Int,   // Count
            DataType::Float, // Ratio
            DataType::Int,   // Flag,
            ],
        value_column: "Value".to_string(),
        keep_temp: false,
    };

    let stats = run(&cfg)?;
    let s = &stats.stages;
    let total = stats.elapsed.as_secs_f64();
    let sum = s.read + s.process + s.write + s.merge + s.cleanup;
    let other = stats.elapsed.saturating_sub(sum);

    let pct = |d: std::time::Duration| d.as_secs_f64() / total * 100.0;

    println!("Base info:");
    println!("chunks:  {}", stats.chunks);
    println!("rows:    {}", stats.rows);
    println!("elapsed: {:.2?}", stats.elapsed);

    println!("\nAdvantages metrics");
    println!("stage        time       share");
    println!("read      {:>9.2?}  {:>5.1}%", s.read, pct(s.read));
    println!("process   {:>9.2?}  {:>5.1}%", s.process, pct(s.process));
    println!("write     {:>9.2?}  {:>5.1}%", s.write, pct(s.write));
    println!("merge     {:>9.2?}  {:>5.1}%", s.merge, pct(s.merge));
    println!("cleanup   {:>9.2?}  {:>5.1}%", s.cleanup, pct(s.cleanup));
    println!("other     {:>9.2?}  {:>5.1}%", other, pct(other));
    println!("total     {:>9.2?}", stats.elapsed);
    println!("throughput {:.0} rows/s", stats.rows as f64 / total);
    println!("keep_temp: {}", cfg.keep_temp);

    Ok(())
}

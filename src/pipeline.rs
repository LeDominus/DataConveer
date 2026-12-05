use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use csv::StringRecord;

use crate::chunk::ChunkFiles;
use crate::error::PipelineError;
use crate::expressions::{BinaryOp, Expr, UnaryOp};
use crate::projection::Projection;
use crate::reader_impl::CsvSource;
use crate::schema::Schema;
use crate::storage::{merge_chunks, write_chunk};
use crate::value::DataType;

#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub input: PathBuf,
    pub output: PathBuf,
    pub temp_dir: PathBuf,
    pub chunk_size: usize,
    pub value_column: String,
    pub dtypes: Vec<DataType>,
    pub keep_temp: bool,
}
#[derive(Default, Debug)]
pub struct StageTimings {
    pub read: Duration,
    pub process: Duration,
    pub write: Duration,
    pub merge: Duration,
    pub cleanup: Duration,
}

#[derive(Debug)]
pub struct PipelineStats {
    pub chunks: usize,
    pub rows: usize,
    pub elapsed: Duration,
    pub stages: StageTimings,
}

fn build_projection(
    schema: &Schema,
    value_idx: usize,
    value_column: &str,
) -> Result<Projection, PipelineError> {
    let mut outputs: Vec<(String, Expr)> = schema
        .columns()
        .iter()
        .enumerate()
        .map(|(position, column)| (column.name().to_string(), Expr::Col(position)))
        .collect();

    let squared = Expr::Binary(
        BinaryOp::Mul,
        Box::new(Expr::Col(value_idx)),
        Box::new(Expr::Col(value_idx)),
    );
    let log10 = Expr::Unary(UnaryOp::Log10, Box::new(Expr::Col(value_idx)));

    outputs.push((format!("{value_column}_squared"), squared));
    outputs.push((format!("{value_column}_log10"), log10));

    Projection::new(outputs)
}

pub fn run(cfg: &PipelineConfig) -> Result<PipelineStats, PipelineError> {
    let started = Instant::now();
    fs::create_dir_all(&cfg.temp_dir)?;

    let mut chunks = ChunkFiles::new(cfg.keep_temp);
    let mut chunk_idx = 0usize;

    let mut source = CsvSource::open(&cfg.input, cfg.chunk_size, &cfg.dtypes)?;
    let schema = source.schema().clone();
    let value_idx = schema.index_of_or_err(&cfg.value_column)?;
    let projection = build_projection(&schema, value_idx, &cfg.value_column)?;
    let out_headers = StringRecord::from(projection.headers());

    let mut rows = 0usize;

    let mut timings = StageTimings::default();
    loop {
        let t = Instant::now();
        let Some(chunk) = source.next_chunk()? else {
            break;
        };
        timings.read += t.elapsed();

        rows += chunk.len();

        let t = Instant::now();
        let processed_chunk = projection.project_chunk_par(&schema, &chunk)?;
        timings.process += t.elapsed();

        let path = cfg.temp_dir.join(format!("chunk_{:06}.csv", chunk_idx));
        chunk_idx += 1;
        let path = chunks.register(path);

        let t = Instant::now();
        write_chunk(path, &out_headers, &processed_chunk)?;
        timings.write += t.elapsed();
    }

    let t = Instant::now();
    merge_chunks(&chunks.paths, &out_headers, &cfg.output)?;
    timings.merge = t.elapsed();

    let chunk_count = chunks.paths.len();
    let t = Instant::now();
    drop(chunks);
    timings.cleanup = t.elapsed();

    Ok(PipelineStats {
        chunks: chunk_count,
        rows,
        elapsed: started.elapsed(),
        stages: StageTimings {
            read: timings.read,
            process: timings.process,
            write: timings.write,
            merge: timings.merge,
            cleanup: timings.cleanup,
        },
    })
}

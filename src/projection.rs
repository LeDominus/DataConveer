use csv::StringRecord;
use std::collections::HashSet;

use rayon::prelude::*;

use crate::{
    error::PipelineError,
    expressions::Expr,
    schema::{Column, Schema},
    value::Value,
};

#[derive(Debug, Clone)]
pub struct Projection {
    outputs: Vec<(String, Expr)>,
}

#[derive(Default)]
pub struct RowBuffers {
    values: Vec<Value>,
    text: String,
    record: StringRecord,
}

impl Projection {
    pub fn new(outputs: Vec<(String, Expr)>) -> Result<Self, PipelineError> {
        let projection = Self { outputs };
        projection.validate()?;
        Ok(projection)
    }

    pub fn eval_into(&self, row: &[Value], out: &mut Vec<Value>) -> Result<(), PipelineError> {
        out.clear();
        for (name, expr) in &self.outputs {
            let value = expr
                .eval(row)
                .map_err(|e| format!("output column '{name}': {e}"))?;
            out.push(value);
        }
        Ok(())
    }

    pub fn eval(&self, row: &[Value]) -> Result<Vec<Value>, PipelineError> {
        let mut out = Vec::with_capacity(self.len());
        self.eval_into(row, &mut out)?;
        Ok(out)
    }

    pub fn project_chunk(
        &self,
        schema: &Schema,
        rows: &[StringRecord],
    ) -> Result<Vec<StringRecord>, PipelineError> {
        let mut out = Vec::with_capacity(rows.len());
        let mut bufs = RowBuffers::default();

        for (index, record) in rows.iter().enumerate() {
            out.push(self.project_row(schema, record, index, &mut bufs)?);
        }

        Ok(out)
    }

    pub fn project_chunk_par(
        &self,
        schema: &Schema,
        rows: &[StringRecord],
    ) -> Result<Vec<StringRecord>, PipelineError> {
        rows.par_iter()
            .enumerate()
            .map_init(RowBuffers::default, |bufs, (index, record)| {
                self.project_row(schema, record, index, bufs)
            })
            .collect()
    }

    pub fn project_into(
        &self,
        schema: &Schema,
        record: &StringRecord,
        index: usize,
        bufs: &mut RowBuffers,
    ) -> Result<(), PipelineError> {
        schema
            .parse_record_into(record, &mut bufs.values)
            .map_err(|e| format!("row {index}: {e}"))?;

        bufs.record.clear();
        for (name, expr) in &self.outputs {
            let value = expr
                .eval(&bufs.values)
                .map_err(|e| format!("row {index}: output column '{name}': {e}"))?;

            bufs.text.clear();
            value.write_field(&mut bufs.text);
            bufs.record.push_field(&bufs.text);
        }
        Ok(())
    }

    fn project_row(
        &self,
        schema: &Schema,
        record: &StringRecord,
        index: usize,
        bufs: &mut RowBuffers,
    ) -> Result<StringRecord, PipelineError> {
        self.project_into(schema, record, index, bufs)?;
        Ok(std::mem::take(&mut bufs.record))
    }

    pub fn len(&self) -> usize {
        self.outputs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.outputs.is_empty()
    }

    pub fn output_schema(&self, input: &Schema) -> Result<Schema, PipelineError> {
        let columns = self
            .outputs
            .iter()
            .map(|(name, expr)| Ok(Column::new(name.clone(), expr.data_type(input)?)))
            .collect::<Result<Vec<_>, PipelineError>>()?;
        Schema::new(columns)
    }

    pub fn headers(&self) -> Vec<&str> {
        self.outputs.iter().map(|(name, _)| name.as_str()).collect()
    }

    pub fn validate(&self) -> Result<(), PipelineError> {
        if self.outputs.is_empty() {
            return Err("projection must have at least one output".into());
        }

        let mut seen: HashSet<&str> = HashSet::with_capacity(self.len());
        for (position, (name, expr)) in self.outputs.iter().enumerate() {
            if name.is_empty() {
                return Err(format!("output #{position} has empty name").into());
            }

            if !seen.insert(name.as_str()) {
                return Err(format!("duplicate output name '{name}'").into());
            }

            if matches!(expr, Expr::Lit(Value::Null)) {
                return Err(
                    format!("output '{name}' is a Null literal without a data type").into(),
                );
            }
        }
        Ok(())
    }
}

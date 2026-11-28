use crate::{
    error::PipelineError,
    value::{DataType, Value},
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    name: String,
    data_type: DataType,
}

impl Column {
    pub fn new(name: impl Into<String>, data_type: DataType) -> Self {
        Self {
            name: name.into(),
            data_type,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn data_type(&self) -> DataType {
        self.data_type
    }
}

#[derive(Debug, Clone)]
pub struct Schema {
    columns: Vec<Column>,
    index: HashMap<String, usize>,
}

impl Schema {
    pub fn new(columns: Vec<Column>) -> Result<Self, PipelineError> {
        if columns.is_empty() {
            return Err("schema must contain at least one column".into());
        }

        let mut index = HashMap::with_capacity(columns.len());
        for (position, column) in columns.iter().enumerate() {
            if column.name.is_empty() {
                return Err(format!("column #{position} has empty name").into());
            }

            if index.insert(column.name.clone(), position).is_some() {
                return Err(format!("duplicate column name '{}'", column.name).into());
            }
        }
        Ok(Self { columns, index })
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.index.get(name).copied()
    }

    pub fn index_of_or_err(&self, name: &str) -> Result<usize, PipelineError> {
        self.index_of(name)
            .ok_or_else(|| format!("unknown column '{name}'").into())
    }

    pub fn len(&self) -> usize {
        self.columns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.index_of(name).map(|position| &self.columns[position])
    }

    pub fn dtype(&self, position: usize) -> Option<DataType> {
        self.columns.get(position).map(|column| column.data_type)
    }

    pub fn from_headers(
        headers: &csv::StringRecord,
        dtypes: &[DataType],
    ) -> Result<Self, PipelineError> {
        if headers.len() != dtypes.len() {
            return Err(format!(
                "schema mismatch: {} headers but {} types",
                headers.len(),
                dtypes.len()
            )
            .into());
        }

        let mut columns: Vec<Column> = Vec::<Column>::with_capacity(headers.len());
        for (col_name, dtype) in headers.iter().zip(dtypes.iter().copied()) {
            columns.push(Column::new(col_name, dtype));
        }

        Schema::new(columns)
    }

    pub fn to_headers(&self) -> csv::StringRecord {
        self.columns.iter().map(|column| column.name()).collect()
    }

    pub fn parse_record_into(
        &self,
        record: &csv::StringRecord,
        out: &mut Vec<Value>,
    ) -> Result<(), PipelineError> {
        if record.len() != self.columns.len() {
            return Err(format!(
                "expected {} fields, got {}",
                self.columns.len(),
                record.len()
            )
            .into());
        }

        out.clear();
        out.reserve(self.columns.len());

        for (col, raw) in self.columns.iter().zip(record.iter()) {
            let value = col
                .data_type()
                .parse(raw)
                .map_err(|e| format!("column '{}': {e}", col.name()))?;
            out.push(value);
        }
        Ok(())
    }

    pub fn parse_record(&self, record: &csv::StringRecord) -> Result<Vec<Value>, PipelineError> {
        let mut values = Vec::with_capacity(self.len());
        self.parse_record_into(record, &mut values)?;
        Ok(values)
    }
}

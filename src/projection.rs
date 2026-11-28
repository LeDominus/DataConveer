use crate::{
    error::PipelineError,
    expressions::Expr,
    schema::Schema,
    value::{DataType, Value},
};

#[derive(Debug, Clone)]
pub struct Projection {
    outputs: Vec<(String, Expr)>,
}

impl Projection {
    pub fn new(outputs: Vec<(String, Expr)>) -> Result<Self, PipelineError> {
        todo!()
    }

    pub fn output_schema(&self, input: &Schema) -> Schema {
        todo!()
    }

    pub fn headers(&self) -> Vec<&str> {
        todo!()
    }
}

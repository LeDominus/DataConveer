use crate::error::PipelineError;
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    Int,
    Float,
    Bool,
    Str,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
}

impl DataType {
    pub fn parse(self, raw: &str) -> Result<Value, PipelineError> {
        match self {
            DataType::Int if raw.trim().is_empty() => Ok(Value::Null),
            DataType::Int => raw
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|e| format!("cannot parse '{raw}' as Int: {e}").into()),

            DataType::Float if raw.trim().is_empty() => Ok(Value::Null),
            DataType::Float => {
                let v = raw
                    .trim()
                    .parse::<f64>()
                    .map_err(|e| format!("cannot parse '{raw}' as Float: {e}"))?;
                if !v.is_finite() {
                    return Err(format!("non-finite Float value '{raw}'").into());
                }
                Ok(Value::Float(v))
            }

            DataType::Bool if raw.trim().is_empty() => Ok(Value::Null),
            DataType::Bool => match raw.trim() {
                "true" | "1" => Ok(Value::Bool(true)),
                "false" | "0" => Ok(Value::Bool(false)),
                other => Err(format!("cannot parse '{other}' as Bool").into()),
            },

            DataType::Str => Ok(Value::Str(raw.to_string())),
        }
    }
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(v) => Some(*v as f64),
            Value::Float(v) => Some(*v),
            Value::Null | Value::Bool(_) | Value::Str(_) => None,
        }
    }

    pub fn write_field(&self, out: &mut String) {
        match self {
            Value::Null => {}
            Value::Int(v) => {
                let _ = write!(out, "{v}");
            }
            Value::Float(v) => {
                let _ = write!(out, "{v}");
            }
            Value::Bool(v) => {
                let _ = write!(out, "{v}");
            }
            Value::Str(v) => out.push_str(v),
        }
    }

    pub fn to_field(&self) -> String {
        let mut out = String::new();
        self.write_field(&mut out);
        out
    }
}

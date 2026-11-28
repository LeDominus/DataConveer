use crate::error::PipelineError;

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
    /// Пустая строка -> Value::Null.
    /// Несоответствие типу -> Err с понятным сообщением.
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

    /// Обратное преобразование в поле CSV. Для Float — ровно `to_string()`,
    /// чтобы формат совпадал с текущим выводом пайплайна.
    pub fn to_field(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Int(v) => v.to_string(),
            Value::Float(v) => v.to_string(),
            Value::Bool(v) => v.to_string(),
            Value::Str(v) => v.clone(),
        }
    }
}

use crate::{
    error::PipelineError,
    schema::Schema,
    value::{DataType, Value},
};

#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum UnaryOp {
    Neg,
    Abs,
    Sqrt,
    Log10,
    Log2,
    Exp,
}

#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Col(usize),
    Lit(Value),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
}

impl Expr {
    pub fn eval(&self, row: &[Value]) -> Result<Value, PipelineError> {
        match self {
            Expr::Col(i) => {
                let Some(value) = row.get(*i) else {
                    return Err(format!(
                        "column index {} out of bounds: row has {} values",
                        i,
                        row.len()
                    )
                    .into());
                };
                Ok(value.clone())
            }
            Expr::Lit(v) => Ok(v.clone()),
            Expr::Unary(op, inner) => {
                let v = inner.eval(row)?;
                apply_unary(*op, &v)
            }
            Expr::Binary(op, left, right) => {
                let l = left.eval(row)?;
                let r = right.eval(row)?;
                apply_binary(*op, &l, &r)
            }
        }
    }

    pub fn data_type(&self, input: &Schema) -> Result<DataType, PipelineError> {
        match self {
            Expr::Col(i) => input.dtype(*i).ok_or_else(|| {
                format!(
                    "column index {} out of bounds: schema has {} columns",
                    i,
                    input.len()
                )
                .into()
            }),
            Expr::Lit(Value::Null) => Err("literal Null has no data type".into()),
            Expr::Lit(Value::Int(_)) => Ok(DataType::Int),
            Expr::Lit(Value::Float(_)) => Ok(DataType::Float),
            Expr::Lit(Value::Bool(_)) => Ok(DataType::Bool),
            Expr::Lit(Value::Str(_)) => Ok(DataType::Str),
            Expr::Unary(op, inner) => {
                let t = inner.data_type(input)?;
                unary_type(*op, t)
            }
            Expr::Binary(op, left, right) => {
                let lt = left.data_type(input)?;
                let rt = right.data_type(input)?;
                binary_type(*op, lt, rt)
            }
        }
    }
}

fn unary_type(op: UnaryOp, t: DataType) -> Result<DataType, PipelineError> {
    let is_number = matches!(t, DataType::Int | DataType::Float);

    match op {
        UnaryOp::Neg | UnaryOp::Abs if is_number => Ok(t),
        UnaryOp::Sqrt | UnaryOp::Log10 | UnaryOp::Log2 | UnaryOp::Exp if is_number => {
            Ok(DataType::Float)
        }
        _ => Err(format!("unsupported unary op {op:?} for {t:?}").into()),
    }
}

fn binary_type(op: BinaryOp, l: DataType, r: DataType) -> Result<DataType, PipelineError> {
    let ln = matches!(l, DataType::Int | DataType::Float);
    let rn = matches!(r, DataType::Int | DataType::Float);
    if !(ln && rn) {
        return Err(format!("unsupported operand types for {op:?}: {l:?} and {r:?}").into());
    }

    match (op, l, r) {
        (BinaryOp::Div, _, _) => Ok(DataType::Float),
        (_, DataType::Int, DataType::Int) => Ok(DataType::Int),
        _ => Ok(DataType::Float),
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "Null",
        Value::Int(_) => "Int",
        Value::Float(_) => "Float",
        Value::Bool(_) => "Bool",
        Value::Str(_) => "Str",
    }
}

fn float_binary(op: BinaryOp, a: f64, b: f64) -> Result<Value, PipelineError> {
    let result = match op {
        BinaryOp::Add => a + b,
        BinaryOp::Sub => a - b,
        BinaryOp::Mul => a * b,
        BinaryOp::Div => {
            if b == 0.0 {
                return Err(format!("division by zero: {a} / {b}").into());
            }
            a / b
        }
    };
    if !result.is_finite() {
        return Err(format!("non-finite result of {op:?}: {a} and {b}").into());
    }
    Ok(Value::Float(result))
}

fn int_binary(op: BinaryOp, a: i64, b: i64) -> Result<Value, PipelineError> {
    match op {
        BinaryOp::Add => a.checked_add(b),
        BinaryOp::Sub => a.checked_sub(b),
        BinaryOp::Div => return float_binary(op, a as f64, b as f64),
        BinaryOp::Mul => a.checked_mul(b),
    }
    .map(Value::Int)
    .ok_or_else(|| format!("integer overflow in {op:?}: {a} and {b}").into())
}

fn numeric(v: &Value) -> Result<f64, PipelineError> {
    v.as_f64()
        .ok_or_else(|| format!("expected numeric value, got {}", type_name(v)).into())
}

fn apply_unary(op: UnaryOp, v: &Value) -> Result<Value, PipelineError> {
    match (op, v) {
        (_, Value::Null) => Ok(Value::Null),
        (UnaryOp::Neg, Value::Int(x)) => x
            .checked_neg()
            .map(Value::Int)
            .ok_or_else(|| format!("integer overflow in Neg: {x}").into()),
        (UnaryOp::Abs, Value::Int(x)) => x
            .checked_abs()
            .map(Value::Int)
            .ok_or_else(|| format!("integer overflow in Abs: {x}").into()),

        (UnaryOp::Neg, Value::Float(x)) => Ok(Value::Float(-x)),
        (UnaryOp::Abs, Value::Float(x)) => Ok(Value::Float(x.abs())),

        (UnaryOp::Sqrt, Value::Int(_) | Value::Float(_)) => {
            let x = numeric(v)?;
            if x < 0.0 {
                return Err(format!("Sqrt of negative value {x}").into());
            }
            Ok(Value::Float(x.sqrt()))
        }
        (UnaryOp::Log10, Value::Int(_) | Value::Float(_)) => {
            let x = numeric(v)?;
            if x <= 0.0 {
                return Err(format!("Log10 of negative value {x}").into());
            }
            Ok(Value::Float(x.log10()))
        }
        (UnaryOp::Log2, Value::Int(_) | Value::Float(_)) => {
            let x = numeric(v)?;
            if x <= 0.0 {
                return Err(format!("Log2 of negative value {x}").into());
            }
            Ok(Value::Float(x.log2()))
        }
        (UnaryOp::Exp, Value::Int(_) | Value::Float(_)) => {
            let x = numeric(v)?;
            let r = x.exp();
            if !r.is_finite() {
                return Err(format!("non-finite result of Exp: {x}").into());
            }
            Ok(Value::Float(r))
        }

        _ => Err(format!("unsupported unary op {op:?} for {}", type_name(v)).into()),
    }
}

fn apply_binary(op: BinaryOp, l: &Value, r: &Value) -> Result<Value, PipelineError> {
    match (l, r) {
        (Value::Null, _) | (_, Value::Null) => Ok(Value::Null),
        (Value::Int(a), Value::Int(b)) => int_binary(op, *a, *b),
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            float_binary(op, numeric(l)?, numeric(r)?)
        }
        _ => Err(format!(
            "unsupported operand types for {op:?}: {} and {}",
            type_name(l),
            type_name(r)
        )
        .into()),
    }
}

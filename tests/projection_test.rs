use data_conveer::{
    error::PipelineError,
    expressions::{BinaryOp, Expr, UnaryOp},
    projection::Projection,
    schema::{Column, Schema},
    value::{DataType, Value},
};

// ------------------------------------------------------------------ fixtures

fn schema() -> Schema {
    Schema::new(vec![
        Column::new("a", DataType::Int),
        Column::new("b", DataType::Float),
        Column::new("c", DataType::Str),
    ])
    .unwrap()
}

fn row() -> Vec<Value> {
    vec![Value::Int(10), Value::Float(2.5), Value::Str("x".into())]
}

fn projection(outputs: Vec<(&str, Expr)>) -> Result<Projection, PipelineError> {
    Projection::new(
        outputs
            .into_iter()
            .map(|(n, e)| (n.to_string(), e))
            .collect(),
    )
}

/// Схема, повторяющая первые две колонки пайплайна.
fn transform_schema() -> Schema {
    Schema::from_headers(
        &csv::StringRecord::from(vec!["Timestamp", "Value"]),
        &[DataType::Str, DataType::Float],
    )
    .unwrap()
}

/// Полная проекция: пасс-тру исходных колонок + `Value_squared` и `Value_log10`.
fn transform_projection() -> Projection {
    Projection::new(vec![
        ("Timestamp".into(), Expr::Col(0)),
        ("Value".into(), Expr::Col(1)),
        (
            "Value_squared".into(),
            Expr::Binary(
                BinaryOp::Mul,
                Box::new(Expr::Col(1)),
                Box::new(Expr::Col(1)),
            ),
        ),
        (
            "Value_log10".into(),
            Expr::Unary(UnaryOp::Log10, Box::new(Expr::Col(1))),
        ),
    ])
    .unwrap()
}

// ------------------------------------------------------------- expression DSL

fn int(v: i64) -> Expr {
    Expr::Lit(Value::Int(v))
}

fn null() -> Expr {
    Expr::Lit(Value::Null)
}

fn col(position: usize) -> Expr {
    Expr::Col(position)
}

fn add(left: Expr, right: Expr) -> Expr {
    Expr::Binary(BinaryOp::Add, Box::new(left), Box::new(right))
}

fn sub(left: Expr, right: Expr) -> Expr {
    Expr::Binary(BinaryOp::Sub, Box::new(left), Box::new(right))
}

fn div(left: Expr, right: Expr) -> Expr {
    Expr::Binary(BinaryOp::Div, Box::new(left), Box::new(right))
}

fn sqrt(inner: Expr) -> Expr {
    Expr::Unary(UnaryOp::Sqrt, Box::new(inner))
}

// --------------------------------------------------------------- csv helpers

fn record(fields: &[&str]) -> csv::StringRecord {
    csv::StringRecord::from(fields.to_vec())
}

fn records(rows: &[&[&str]]) -> Vec<csv::StringRecord> {
    rows.iter().map(|fields| record(fields)).collect()
}

fn field(record: &csv::StringRecord, index: usize) -> &str {
    record.get(index).expect("field must exist")
}

fn assert_close(actual: &str, expected: f64) {
    let parsed: f64 = actual
        .parse()
        .unwrap_or_else(|_| panic!("'{actual}' is not a number"));
    assert!(
        (parsed - expected).abs() < 1e-9,
        "expected {expected}, got {parsed}"
    );
}

// ---------------------------------------------------------------- Projection::new

#[test]
fn new_accepts_valid() {
    let p = projection(vec![("a", col(0)), ("b", col(1))]).unwrap();
    assert_eq!(p.len(), 2);
}

#[test]
fn new_rejects_empty() {
    let err = Projection::new(Vec::new()).unwrap_err();
    assert!(err.to_string().contains("at least one"), "message: {err}");
}

#[test]
fn new_rejects_empty_name() {
    let err = projection(vec![("", int(1))]).unwrap_err();
    assert!(err.to_string().contains("empty name"), "message: {err}");
}

#[test]
fn new_rejects_duplicate_names() {
    let err = projection(vec![("x", int(1)), ("x", int(2))]).unwrap_err();
    assert!(err.to_string().contains("duplicate"), "message: {err}");
}

#[test]
fn new_rejects_top_level_null() {
    let err = projection(vec![("x", null())]).unwrap_err();
    assert!(err.to_string().contains("Null"), "message: {err}");
}

#[test]
fn new_allows_nested_null() {
    // Вложенный Lit(Null) — забота output_schema, а не new.
    assert!(projection(vec![("x", add(null(), col(0)))]).is_ok());
}

// ------------------------------------------------------------------ eval

#[test]
fn eval_projects_columns() {
    let p = projection(vec![("a", col(0)), ("b", col(1))]).unwrap();
    assert_eq!(
        p.eval(&row()).unwrap(),
        vec![Value::Int(10), Value::Float(2.5)]
    );
}

#[test]
fn eval_computes_expression() {
    let p = projection(vec![("sum", add(col(0), int(5)))]).unwrap();
    assert_eq!(p.eval(&row()).unwrap(), vec![Value::Int(15)]);
}

#[test]
fn eval_preserves_output_order() {
    let p = projection(vec![("s", col(2)), ("i", col(0))]).unwrap();
    assert_eq!(
        p.eval(&row()).unwrap(),
        vec![Value::Str("x".into()), Value::Int(10)]
    );
}

#[test]
fn eval_error_mentions_output_name() {
    let p = projection(vec![("z", col(9))]).unwrap();
    let err = p.eval(&row()).unwrap_err().to_string();
    assert!(err.contains("'z'"), "message: {err}");
    assert!(err.contains("out of bounds"), "message: {err}");
}

#[test]
fn eval_propagates_expression_error() {
    let p = projection(vec![("s", sqrt(sub(col(0), int(20))))]).unwrap();
    let err = p.eval(&row()).unwrap_err().to_string();
    assert!(err.contains("'s'"), "message: {err}");
    assert!(err.contains("Sqrt"), "message: {err}");
}

#[test]
fn eval_is_repeatable() {
    let p = projection(vec![("a", col(0))]).unwrap();
    assert_eq!(p.eval(&row()).unwrap(), p.eval(&row()).unwrap());
}

// ------------------------------------------------------- headers / output_schema

#[test]
fn headers_follow_output_order() {
    assert_eq!(
        transform_projection().headers(),
        vec!["Timestamp", "Value", "Value_squared", "Value_log10"]
    );
}

#[test]
fn output_schema_types() {
    let p = projection(vec![
        ("i", col(0)),
        ("f", div(col(0), col(0))),
        ("s", col(2)),
    ])
    .unwrap();

    let out = p.output_schema(&schema()).unwrap();
    assert_eq!(out.dtype(0), Some(DataType::Int));
    assert_eq!(out.dtype(1), Some(DataType::Float));
    assert_eq!(out.dtype(2), Some(DataType::Str));
    assert_eq!(
        out.to_headers(),
        csv::StringRecord::from(vec!["i", "f", "s"])
    );
}

#[test]
fn output_schema_rejects_out_of_bounds() {
    let p = projection(vec![("x", col(3))]).unwrap();
    let err = p.output_schema(&schema()).unwrap_err().to_string();
    assert!(err.contains("out of bounds"), "message: {err}");
}

#[test]
fn output_schema_rejects_null_operand() {
    let p = projection(vec![("x", add(null(), col(0)))]).unwrap();
    let err = p.output_schema(&schema()).unwrap_err().to_string();
    assert!(err.contains("Null"), "message: {err}");
}

#[test]
fn output_schema_rejects_type_mismatch() {
    let p = projection(vec![("x", add(col(2), col(0)))]).unwrap();
    let err = p.output_schema(&schema()).unwrap_err().to_string();
    assert!(err.contains("Str"), "message: {err}");
}

// ------------------------------------------------------------- project_chunk

#[test]
fn project_chunk_matches_expected() {
    let rows = records(&[
        &["2026-01-01T00:00:00Z", "0.25"],
        &["2026-01-01T00:00:01Z", "1.75"],
        &["2026-01-01T00:00:02Z", "3.25"],
        &["2026-01-01T00:00:03Z", "4.75"],
    ]);

    let values = [0.25_f64, 1.75, 3.25, 4.75];
    let expected: Vec<csv::StringRecord> = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            record(&[
                &format!("2026-01-01T00:00:0{index}Z"),
                &value.to_string(),
                &(value * value).to_string(),
                &value.log10().to_string(),
            ])
        })
        .collect();

    let actual = transform_projection()
        .project_chunk(&transform_schema(), &rows)
        .unwrap();

    assert_eq!(actual, expected);
}

#[test]
fn project_chunk_preserves_order_and_count() {
    let rows = records(&[&["t0", "2.0"], &["t1", "3.0"], &["t2", "4.0"]]);

    let out = transform_projection()
        .project_chunk(&transform_schema(), &rows)
        .unwrap();

    assert_eq!(out.len(), 3);
    for (index, record) in out.iter().enumerate() {
        assert_eq!(record.len(), 4, "4 output fields in row {index}");
        assert_eq!(field(record, 0), format!("t{index}"));
    }

    assert_close(field(&out[0], 1), 2.0);
    assert_close(field(&out[0], 2), 4.0);
    assert_close(field(&out[0], 3), 2.0f64.log10());
}

#[test]
fn project_chunk_empty_input() {
    let out = transform_projection()
        .project_chunk(&transform_schema(), &[])
        .unwrap();
    assert!(out.is_empty());
}

#[test]
fn project_chunk_reports_row_index() {
    let rows = records(&[&["t0", "1.0"], &["t1", "abc"]]);
    let err = transform_projection()
        .project_chunk(&transform_schema(), &rows)
        .unwrap_err()
        .to_string();

    assert!(err.contains("row 1"), "message: {err}");
    assert!(err.contains("abc"), "message: {err}");
}

#[test]
fn project_chunk_rejects_wrong_arity() {
    let rows = records(&[&["only-one-field"]]);
    let err = transform_projection()
        .project_chunk(&transform_schema(), &rows)
        .unwrap_err()
        .to_string();

    assert!(err.contains("row 0"), "message: {err}");
    assert!(err.contains("expected 2 fields"), "message: {err}");
}

#[test]
fn project_chunk_is_repeatable() {
    let rows = records(&[&["t0", "1.5"], &["t1", "2.5"]]);
    let projection = transform_projection();
    let schema = transform_schema();

    let first = projection.project_chunk(&schema, &rows).unwrap();
    let second = projection.project_chunk(&schema, &rows).unwrap();

    assert_eq!(first, second, "buffer reuse must not leak between calls");
}

#[test]
fn project_chunk_null_propagates() {
    // Пустое поле Float-колонки парсится в Value::Null и остаётся пустым.
    let rows = records(&[&["t0", ""]]);
    let out = transform_projection()
        .project_chunk(&transform_schema(), &rows)
        .unwrap();

    assert_eq!(out[0], record(&["t0", "", "", ""]));
}

#[test]
fn project_chunk_normalizes_float_format() {
    // Пасс-тру идёт через Value, поэтому "1.7500" печатается канонически.
    let rows = records(&[&["t0", "1.7500"]]);
    let out = transform_projection()
        .project_chunk(&transform_schema(), &rows)
        .unwrap();

    assert_eq!(field(&out[0], 1), 1.75f64.to_string());
    assert_eq!(field(&out[0], 2), (1.75f64 * 1.75).to_string());
    assert_eq!(field(&out[0], 3), 1.75f64.log10().to_string());
}

#[test]
fn project_chunk_par_propagates_errors() {
    let rows = records(&[&["t0", "1.0"], &["t1", "abc"]]);
    let err = transform_projection()
        .project_chunk_par(&transform_schema(), &rows)
        .unwrap_err()
        .to_string();

    assert!(err.contains("row 1"), "message: {err}");
    assert!(err.contains("abc"), "message: {err}");
}

#[test]
fn project_chunk_par_matches_sequential() {
    let rows: Vec<csv::StringRecord> = (1..200)
        .map(|i| {
            let value = i as f64 * 0.5;
            record(&[&format!("t{i}"), &format!("{value}")])
        })
        .collect();

    let projection = transform_projection();
    let schema = transform_schema();

    let sequential = projection.project_chunk(&schema, &rows).unwrap();
    let parallel = projection.project_chunk_par(&schema, &rows).unwrap();

    assert_eq!(parallel, sequential);
}

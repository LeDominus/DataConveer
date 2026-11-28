use data_conveer::schema::{Column, Schema};
use data_conveer::value::{DataType, Value};

fn headers(fields: &[&str]) -> csv::StringRecord {
    csv::StringRecord::from(fields.to_vec())
}

fn record(fields: &[&str]) -> csv::StringRecord {
    csv::StringRecord::from(fields.to_vec())
}

fn sample_schema() -> Schema {
    Schema::from_headers(
        &headers(&["Timestamp", "Value"]),
        &[DataType::Str, DataType::Float],
    )
    .expect("sample schema must be valid")
}

// ---------------------------------------------------------------- Schema::new

#[test]
fn new_accepts_valid_columns() {
    let schema = Schema::new(vec![
        Column::new("Timestamp", DataType::Str),
        Column::new("Value", DataType::Float),
    ])
    .unwrap();

    assert_eq!(schema.len(), 2);
    assert!(!schema.is_empty());
    assert_eq!(schema.columns()[1].name(), "Value");
    assert_eq!(schema.columns()[1].data_type(), DataType::Float);
}

#[test]
fn new_rejects_empty_schema() {
    assert!(Schema::new(Vec::new()).is_err());
}

#[test]
fn new_rejects_duplicate_names() {
    let result = Schema::new(vec![
        Column::new("id", DataType::Int),
        Column::new("id", DataType::Int),
    ]);

    assert!(result.is_err());
}

#[test]
fn new_rejects_empty_name() {
    let result = Schema::new(vec![Column::new("", DataType::Str)]);
    assert!(result.is_err());
}

// ------------------------------------------------------------ index resolution

#[test]
fn index_of_resolves_positions() {
    let schema = sample_schema();

    assert_eq!(schema.index_of("Timestamp"), Some(0));
    assert_eq!(schema.index_of("Value"), Some(1));
    assert_eq!(schema.index_of("value"), None); // имена чувствительны к регистру
    assert_eq!(schema.index_of("nope"), None);
    assert_eq!(schema.index_of(""), None);
}

#[test]
fn index_of_or_err_reports_name() {
    let schema = sample_schema();

    assert_eq!(schema.index_of_or_err("Value").unwrap(), 1);

    let err = schema.index_of_or_err("Valu").unwrap_err();
    assert!(
        err.to_string().contains("Valu"),
        "error must mention the requested column, got: {err}"
    );
}

#[test]
fn column_and_dtype_accessors() {
    let schema = sample_schema();

    let column = schema.column("Value").expect("column must exist");
    assert_eq!(column.name(), "Value");
    assert_eq!(column.data_type(), DataType::Float);

    assert_eq!(schema.dtype(0), Some(DataType::Str));
    assert_eq!(schema.dtype(99), None);
    assert!(schema.column("nope").is_none());
}

// -------------------------------------------------------------- from_headers

#[test]
fn from_headers_preserves_order_and_types() {
    let schema = Schema::from_headers(
        &headers(&["Timestamp", "Value", "Category"]),
        &[DataType::Str, DataType::Float, DataType::Str],
    )
    .unwrap();

    let names: Vec<&str> = schema.columns().iter().map(Column::name).collect();
    assert_eq!(names, vec!["Timestamp", "Value", "Category"]);

    let types: Vec<DataType> = schema
        .columns()
        .iter()
        .map(|column| column.data_type())
        .collect();
    assert_eq!(types, vec![DataType::Str, DataType::Float, DataType::Str]);
}

#[test]
fn from_headers_rejects_length_mismatch() {
    let result = Schema::from_headers(&headers(&["a", "b", "c"]), &[DataType::Str]);

    let err = result.unwrap_err();
    let message = err.to_string();
    assert!(
        message.contains('3') && message.contains('1'),
        "error must contain both counts, got: {message}"
    );
}

#[test]
fn from_headers_delegates_validation_to_new() {
    // Дубликаты и пустые имена должны отвергаться так же, как в Schema::new.
    assert!(Schema::from_headers(
        &headers(&["id", "id"]),
        &[DataType::Int, DataType::Int]
    )
    .is_err());

    assert!(Schema::from_headers(&headers(&[""]), &[DataType::Str]).is_err());
}

// ---------------------------------------------------------------- to_headers

#[test]
fn headers_round_trip() {
    let original = headers(&["Timestamp", "Value", "Category", "Count", "Ratio", "Flag"]);
    let dtypes = [
        DataType::Str,
        DataType::Float,
        DataType::Str,
        DataType::Int,
        DataType::Float,
        DataType::Int,
    ];

    let schema = Schema::from_headers(&original, &dtypes).unwrap();
    assert_eq!(schema.to_headers(), original);
}

#[test]
fn to_headers_single_column() {
    let schema = Schema::new(vec![Column::new("only", DataType::Str)]).unwrap();
    assert_eq!(schema.to_headers(), headers(&["only"]));
}

// -------------------------------------------------------------- parse_record

#[test]
fn parse_record_parses_typed_values() {
    let schema = Schema::from_headers(
        &headers(&["Timestamp", "Value", "Category", "Count", "Ratio", "Flag"]),
        &[
            DataType::Str,
            DataType::Float,
            DataType::Str,
            DataType::Int,
            DataType::Float,
            DataType::Int,
        ],
    )
    .unwrap();

    let row = record(&[
        "2026-01-01T00:00:00Z",
        "0.2500",
        "A",
        "0",
        "0.0000",
        "0",
    ]);

    let values = schema.parse_record(&row).unwrap();

    assert_eq!(
        values,
        vec![
            Value::Str("2026-01-01T00:00:00Z".into()),
            Value::Float(0.25),
            Value::Str("A".into()),
            Value::Int(0),
            Value::Float(0.0),
            Value::Int(0),
        ]
    );
}

#[test]
fn parse_record_empty_numeric_is_null() {
    let schema = sample_schema();
    let row = record(&["2026-01-01T00:00:00Z", ""]);

    let values = schema.parse_record(&row).unwrap();
    assert_eq!(values[1], Value::Null);
}

#[test]
fn parse_record_rejects_wrong_arity() {
    let schema = sample_schema();

    let too_short = schema.parse_record(&record(&["only-one"])).unwrap_err();
    assert!(
        too_short.to_string().contains("expected"),
        "error must explain expected arity, got: {too_short}"
    );

    assert!(schema
        .parse_record(&record(&["a", "1", "extra"]))
        .is_err());
}

#[test]
fn parse_record_error_mentions_column_name() {
    let schema = sample_schema();
    let row = record(&["2026-01-01T00:00:00Z", "not-a-number"]);

    let err = schema.parse_record(&row).unwrap_err();
    assert!(
        err.to_string().contains("Value"),
        "error must mention the column, got: {err}"
    );
}

#[test]
fn parse_record_into_reuses_buffer_without_leftovers() {
    let schema = sample_schema();
    let mut buffer = Vec::new();

    schema
        .parse_record_into(&record(&["t1", "1.5"]), &mut buffer)
        .unwrap();
    assert_eq!(buffer, vec![Value::Str("t1".into()), Value::Float(1.5)]);

    schema
        .parse_record_into(&record(&["t2", "2.5"]), &mut buffer)
        .unwrap();
    assert_eq!(buffer, vec![Value::Str("t2".into()), Value::Float(2.5)]);
}

#[test]
fn parse_record_into_keeps_buffer_on_arity_error() {
    let schema = sample_schema();
    let mut buffer = vec![Value::Int(42)];

    let result = schema.parse_record_into(&record(&["only-one"]), &mut buffer);

    assert!(result.is_err());
    assert_eq!(
        buffer,
        vec![Value::Int(42)],
        "buffer must not be modified when arity check fails"
    );
}

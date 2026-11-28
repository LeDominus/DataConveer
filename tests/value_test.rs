use data_conveer::value::{DataType, Value};

#[test]
fn float_parses() {
    assert_eq!(DataType::Float.parse("0.2500").unwrap(), Value::Float(0.25));
}

#[test]
fn empty_is_null() {
    assert_eq!(DataType::Float.parse("").unwrap(), Value::Null);
    assert_eq!(DataType::Str.parse("").unwrap(), Value::Str(String::new()));
}

#[test]
fn bad_float_is_error() {
    assert!(DataType::Float.parse("abc").is_err());
}

#[test]
fn int_parses() {
    assert_eq!(DataType::Int.parse("42").unwrap(), Value::Int(42));
    assert!(DataType::Int.parse("42.5").is_err());
}

#[test]
fn formatting_is_lossless() {
    assert_eq!(Value::Float(0.0625).to_field(), "0.0625");
    assert_eq!(
        Value::Float(-0.6020599913279624).to_field(),
        "-0.6020599913279624"
    );
    assert_eq!(Value::Null.to_field(), "");
    assert_eq!(Value::Int(42).to_field(), "42");
    assert_eq!(Value::Bool(true).to_field(), "true");
}

#[test]
fn as_f64_only_for_numbers() {
    assert_eq!(Value::Int(3).as_f64(), Some(3.0));
    assert_eq!(Value::Float(0.5).as_f64(), Some(0.5));
    assert_eq!(Value::Str("1".into()).as_f64(), None);
    assert_eq!(Value::Null.as_f64(), None);
}

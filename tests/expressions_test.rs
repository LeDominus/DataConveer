use data_conveer::expressions::{BinaryOp, Expr, UnaryOp};
use data_conveer::schema::{Column, Schema};
use data_conveer::value::{DataType, Value};

// ------------------------------------------------------------------ helpers

fn int(v: i64) -> Expr {
    Expr::Lit(Value::Int(v))
}

fn float(v: f64) -> Expr {
    Expr::Lit(Value::Float(v))
}

fn string(v: &str) -> Expr {
    Expr::Lit(Value::Str(v.to_string()))
}

fn boolean(v: bool) -> Expr {
    Expr::Lit(Value::Bool(v))
}

fn null() -> Expr {
    Expr::Lit(Value::Null)
}

fn col(position: usize) -> Expr {
    Expr::Col(position)
}

fn bin(op: BinaryOp, left: Expr, right: Expr) -> Expr {
    Expr::Binary(op, Box::new(left), Box::new(right))
}

fn un(op: UnaryOp, inner: Expr) -> Expr {
    Expr::Unary(op, Box::new(inner))
}

fn add(left: Expr, right: Expr) -> Expr {
    bin(BinaryOp::Add, left, right)
}

fn sub(left: Expr, right: Expr) -> Expr {
    bin(BinaryOp::Sub, left, right)
}

fn mul(left: Expr, right: Expr) -> Expr {
    bin(BinaryOp::Mul, left, right)
}

fn div(left: Expr, right: Expr) -> Expr {
    bin(BinaryOp::Div, left, right)
}

fn neg(inner: Expr) -> Expr {
    un(UnaryOp::Neg, inner)
}

fn abs(inner: Expr) -> Expr {
    un(UnaryOp::Abs, inner)
}

fn sqrt(inner: Expr) -> Expr {
    un(UnaryOp::Sqrt, inner)
}

fn log10(inner: Expr) -> Expr {
    un(UnaryOp::Log10, inner)
}

fn log2(inner: Expr) -> Expr {
    un(UnaryOp::Log2, inner)
}

fn exp(inner: Expr) -> Expr {
    un(UnaryOp::Exp, inner)
}

/// Строка всех вариантов Value; индекс совпадает с позицией в `schema()`.
fn row() -> Vec<Value> {
    vec![
        Value::Int(10),
        Value::Float(2.5),
        Value::Str("x".into()),
        Value::Bool(true),
        Value::Null,
    ]
}

fn schema() -> Schema {
    Schema::new(vec![
        Column::new("a", DataType::Int),
        Column::new("b", DataType::Float),
        Column::new("c", DataType::Str),
        Column::new("d", DataType::Bool),
    ])
    .expect("test schema must be valid")
}

fn eval_err(expr: &Expr, row: &[Value]) -> String {
    expr.eval(row).unwrap_err().to_string()
}

fn type_err(expr: &Expr) -> String {
    expr.data_type(&schema()).unwrap_err().to_string()
}

// ------------------------------------------------------------ Col / Lit eval

#[test]
fn col_returns_value() {
    assert_eq!(col(0).eval(&row()).unwrap(), Value::Int(10));
    assert_eq!(col(1).eval(&row()).unwrap(), Value::Float(2.5));
    assert_eq!(col(2).eval(&row()).unwrap(), Value::Str("x".into()));
    assert_eq!(col(3).eval(&row()).unwrap(), Value::Bool(true));
}

#[test]
fn col_returns_null() {
    assert_eq!(col(4).eval(&row()).unwrap(), Value::Null);
}

#[test]
fn lit_ignores_row() {
    let expr = float(1.25);
    assert_eq!(expr.eval(&row()).unwrap(), Value::Float(1.25));
    assert_eq!(expr.eval(&[]).unwrap(), Value::Float(1.25));
}

#[test]
fn col_out_of_bounds_is_err() {
    let message = eval_err(&col(5), &row());
    assert!(message.contains('5'), "message: {message}");
    assert!(message.contains("5 values"), "message: {message}");
}

#[test]
fn empty_row_is_err() {
    assert!(col(0).eval(&[]).is_err());
}

// ------------------------------------------------------- binary: int arithmetic

#[test]
fn int_add() {
    assert_eq!(add(int(2), int(3)).eval(&[]).unwrap(), Value::Int(5));
}

#[test]
fn int_sub_negative() {
    assert_eq!(sub(int(2), int(5)).eval(&[]).unwrap(), Value::Int(-3));
}

#[test]
fn int_mul() {
    assert_eq!(mul(int(3), int(4)).eval(&[]).unwrap(), Value::Int(12));
}

#[test]
fn int_add_overflow_is_err() {
    let message = eval_err(&add(int(i64::MAX), int(1)), &[]);
    assert!(message.contains("overflow"), "message: {message}");
}

#[test]
fn int_sub_underflow_is_err() {
    let message = eval_err(&sub(int(i64::MIN), int(1)), &[]);
    assert!(message.contains("overflow"), "message: {message}");
}

#[test]
fn int_mul_overflow_is_err() {
    let message = eval_err(&mul(int(i64::MAX), int(2)), &[]);
    assert!(message.contains("overflow"), "message: {message}");
}

#[test]
fn int_div_is_float() {
    assert_eq!(div(int(7), int(2)).eval(&[]).unwrap(), Value::Float(3.5));
}

#[test]
fn int_arithmetic_keeps_precision() {
    // 2^53 + 1 не представимо в f64; если бы Add шёл через f64, получили бы 2^53.
    let big = 9_007_199_254_740_993i64;
    assert_eq!(add(int(big), int(0)).eval(&[]).unwrap(), Value::Int(big));
}

// ---------------------------------------------------------- binary: division

#[test]
fn int_div_by_zero_is_err() {
    let message = eval_err(&div(int(1), int(0)), &[]);
    assert!(message.contains("division by zero"), "message: {message}");
}

#[test]
fn float_div_by_zero_is_err() {
    let message = eval_err(&div(float(1.0), float(0.0)), &[]);
    assert!(message.contains("division by zero"), "message: {message}");
}

#[test]
fn float_div_by_negative_zero_is_err() {
    // -0.0 == 0.0, поэтому проверка делителя должна ловить и его.
    let message = eval_err(&div(float(1.0), float(-0.0)), &[]);
    assert!(message.contains("division by zero"), "message: {message}");
}

// ----------------------------------------------------- binary: float arithmetic

#[test]
fn mixed_int_float_is_float() {
    assert_eq!(
        add(int(2), float(0.5)).eval(&[]).unwrap(),
        Value::Float(2.5)
    );
    assert_eq!(
        add(float(0.5), int(2)).eval(&[]).unwrap(),
        Value::Float(2.5)
    );
}

#[test]
fn float_add_sub_mul() {
    assert_eq!(
        add(float(1.5), float(2.25)).eval(&[]).unwrap(),
        Value::Float(3.75)
    );
    assert_eq!(
        sub(float(1.5), float(2.25)).eval(&[]).unwrap(),
        Value::Float(-0.75)
    );
    assert_eq!(
        mul(float(1.5), float(2.0)).eval(&[]).unwrap(),
        Value::Float(3.0)
    );
}

#[test]
fn float_div() {
    assert_eq!(
        div(float(7.5), float(2.5)).eval(&[]).unwrap(),
        Value::Float(3.0)
    );
}

#[test]
fn float_overflow_is_err() {
    let message = eval_err(&mul(float(f64::MAX), float(2.0)), &[]);
    assert!(message.contains("non-finite"), "message: {message}");
}

// ------------------------------------------------- binary: null and type errors

#[test]
fn null_propagates_from_left() {
    assert_eq!(add(null(), int(1)).eval(&[]).unwrap(), Value::Null);
    assert_eq!(add(null(), string("x")).eval(&[]).unwrap(), Value::Null);
}

#[test]
fn null_propagates_from_right() {
    assert_eq!(mul(int(2), null()).eval(&[]).unwrap(), Value::Null);
    assert_eq!(div(float(1.0), null()).eval(&[]).unwrap(), Value::Null);
}

#[test]
fn null_does_not_mask_child_error() {
    // Null-пропагация живёт в apply_binary, но операнды вычисляются раньше,
    // поэтому ошибка правого подвыражения (выход за границы) не скрывается.
    let message = eval_err(&add(null(), col(5)), &row());
    assert!(message.contains("out of bounds"), "message: {message}");
}

#[test]
fn str_in_arithmetic_is_err() {
    let message = eval_err(&add(string("a"), int(1)), &[]);
    assert!(message.contains("Str"), "message: {message}");
    assert!(message.contains("Int"), "message: {message}");
}

#[test]
fn bool_in_arithmetic_is_err() {
    let message = eval_err(&mul(boolean(true), int(2)), &[]);
    assert!(message.contains("Bool"), "message: {message}");
}

// ------------------------------------------------------------ unary: Neg / Abs

#[test]
fn neg_int() {
    assert_eq!(neg(int(5)).eval(&[]).unwrap(), Value::Int(-5));
}

#[test]
fn neg_float() {
    assert_eq!(neg(float(2.5)).eval(&[]).unwrap(), Value::Float(-2.5));
}

#[test]
fn neg_min_overflows_is_err() {
    let message = eval_err(&neg(int(i64::MIN)), &[]);
    assert!(message.contains("overflow"), "message: {message}");
}

#[test]
fn abs_int() {
    assert_eq!(abs(int(-5)).eval(&[]).unwrap(), Value::Int(5));
}

#[test]
fn abs_float() {
    assert_eq!(abs(float(-2.5)).eval(&[]).unwrap(), Value::Float(2.5));
}

#[test]
fn abs_min_overflows_is_err() {
    let message = eval_err(&abs(int(i64::MIN)), &[]);
    assert!(message.contains("overflow"), "message: {message}");
}

// ---------------------------------------------------- unary: Sqrt / Log / Exp

#[test]
fn sqrt_int_is_float() {
    assert_eq!(sqrt(int(9)).eval(&[]).unwrap(), Value::Float(3.0));
}

#[test]
fn sqrt_zero() {
    assert_eq!(sqrt(float(0.0)).eval(&[]).unwrap(), Value::Float(0.0));
}

#[test]
fn sqrt_negative_is_err() {
    let message = eval_err(&sqrt(float(-1.0)), &[]);
    assert!(message.contains("Sqrt"), "message: {message}");
}

#[test]
fn log10_one_is_zero() {
    assert_eq!(log10(int(1)).eval(&[]).unwrap(), Value::Float(0.0));
}

#[test]
fn log2_eight_is_three() {
    assert_eq!(log2(int(8)).eval(&[]).unwrap(), Value::Float(3.0));
}

#[test]
fn log10_zero_is_err() {
    let message = eval_err(&log10(float(0.0)), &[]);
    assert!(message.contains("Log10"), "message: {message}");
}

#[test]
fn log2_zero_is_err() {
    let message = eval_err(&log2(float(0.0)), &[]);
    assert!(message.contains("Log2"), "message: {message}");
}

#[test]
fn log_negative_is_err() {
    assert!(log10(float(-2.0)).eval(&[]).is_err());
    assert!(log2(int(-1)).eval(&[]).is_err());
}

#[test]
fn exp_zero_is_one() {
    assert_eq!(exp(int(0)).eval(&[]).unwrap(), Value::Float(1.0));
}

#[test]
fn exp_negative_is_ok() {
    // exp определён для отрицательных: у него нет ограничения области, как у логов.
    let value = exp(int(-1)).eval(&[]).unwrap();
    let expected = (-1.0f64).exp();
    match value {
        Value::Float(actual) => assert!((actual - expected).abs() < 1e-12),
        other => panic!("expected Float, got {other:?}"),
    }
}

#[test]
fn exp_overflow_is_err() {
    let message = eval_err(&exp(float(1000.0)), &[]);
    assert!(message.contains("non-finite"), "message: {message}");
}

#[test]
fn unary_null_propagates() {
    assert_eq!(neg(null()).eval(&[]).unwrap(), Value::Null);
    assert_eq!(sqrt(null()).eval(&[]).unwrap(), Value::Null);
    assert_eq!(exp(null()).eval(&[]).unwrap(), Value::Null);
}

#[test]
fn unary_str_is_err() {
    let message = eval_err(&abs(string("x")), &[]);
    assert!(message.contains("Str"), "message: {message}");
}

#[test]
fn unary_bool_is_err() {
    let message = eval_err(&neg(boolean(true)), &[]);
    assert!(message.contains("Bool"), "message: {message}");
}

// ---------------------------------------------------------------- composition

#[test]
fn nested_expression() {
    // (Col(0) + 5) * 0.5 при Col(0) = 10
    let expr = mul(add(col(0), int(5)), float(0.5));
    assert_eq!(expr.eval(&row()).unwrap(), Value::Float(7.5));
}

#[test]
fn nested_error_propagates() {
    // sqrt(10 - 20) -> sqrt(-10) -> Err
    let expr = sqrt(sub(col(0), int(20)));
    let message = eval_err(&expr, &row());
    assert!(message.contains("Sqrt"), "message: {message}");
}

#[test]
fn eval_is_repeatable() {
    let expr = add(col(0), col(0));
    assert_eq!(expr.eval(&row()).unwrap(), Value::Int(20));
    assert_eq!(expr.eval(&row()).unwrap(), Value::Int(20));
}

// ---------------------------------------------------------- data_type: leaves

#[test]
fn col_types() {
    assert_eq!(col(0).data_type(&schema()).unwrap(), DataType::Int);
    assert_eq!(col(1).data_type(&schema()).unwrap(), DataType::Float);
    assert_eq!(col(2).data_type(&schema()).unwrap(), DataType::Str);
    assert_eq!(col(3).data_type(&schema()).unwrap(), DataType::Bool);
}

#[test]
fn col_out_of_bounds_data_type_is_err() {
    let message = type_err(&col(4));
    assert!(message.contains("out of bounds"), "message: {message}");
    assert!(message.contains("4 columns"), "message: {message}");
}

#[test]
fn lit_types() {
    assert_eq!(int(1).data_type(&schema()).unwrap(), DataType::Int);
    assert_eq!(float(1.0).data_type(&schema()).unwrap(), DataType::Float);
    assert_eq!(boolean(true).data_type(&schema()).unwrap(), DataType::Bool);
    assert_eq!(string("x").data_type(&schema()).unwrap(), DataType::Str);
}

#[test]
fn lit_null_has_no_type() {
    let message = type_err(&null());
    assert!(message.contains("Null"), "message: {message}");
}

// ------------------------------------------------------- data_type: unary

#[test]
fn unary_neg_keeps_type() {
    assert_eq!(neg(col(0)).data_type(&schema()).unwrap(), DataType::Int);
    assert_eq!(neg(col(1)).data_type(&schema()).unwrap(), DataType::Float);
}

#[test]
fn unary_abs_keeps_type() {
    assert_eq!(abs(col(0)).data_type(&schema()).unwrap(), DataType::Int);
    assert_eq!(abs(col(1)).data_type(&schema()).unwrap(), DataType::Float);
}

#[test]
fn unary_sqrt_is_float() {
    assert_eq!(sqrt(col(0)).data_type(&schema()).unwrap(), DataType::Float);
}

#[test]
fn unary_exp_is_float() {
    assert_eq!(exp(col(1)).data_type(&schema()).unwrap(), DataType::Float);
}

#[test]
fn unary_str_data_type_is_err() {
    let message = type_err(&neg(col(2)));
    assert!(message.contains("Str"), "message: {message}");
}

// ------------------------------------------------------ data_type: binary

#[test]
fn binary_int_add_is_int() {
    assert_eq!(
        add(col(0), int(1)).data_type(&schema()).unwrap(),
        DataType::Int
    );
}

#[test]
fn binary_int_div_is_float() {
    assert_eq!(
        div(col(0), col(0)).data_type(&schema()).unwrap(),
        DataType::Float
    );
}

#[test]
fn binary_mixed_is_float() {
    assert_eq!(
        add(col(0), col(1)).data_type(&schema()).unwrap(),
        DataType::Float
    );
}

#[test]
fn binary_float_mul_is_float() {
    assert_eq!(
        mul(col(1), col(1)).data_type(&schema()).unwrap(),
        DataType::Float
    );
}

#[test]
fn binary_str_data_type_is_err() {
    let message = type_err(&add(col(2), col(0)));
    assert!(message.contains("Str"), "message: {message}");
    assert!(message.contains("Int"), "message: {message}");
}

#[test]
fn binary_null_operand_data_type_is_err() {
    // Lit(Null) внутри дерева тоже не имеет типа, ошибка всплывает из глубины.
    let message = type_err(&add(null(), int(1)));
    assert!(message.contains("Null"), "message: {message}");
}

// ------------------------------------------------------- data_type: recursion

#[test]
fn nested_data_type() {
    // (Int + Int) * Float -> Float
    let expr = mul(add(col(0), int(5)), col(1));
    assert_eq!(expr.data_type(&schema()).unwrap(), DataType::Float);
}

#[test]
fn nested_out_of_bounds_data_type_is_err() {
    let message = type_err(&add(col(0), col(9)));
    assert!(message.contains("out of bounds"), "message: {message}");
}

#[test]
fn data_type_agrees_with_eval() {
    let row = row();
    let cases = vec![
        (col(0), DataType::Int),
        (col(1), DataType::Float),
        (col(2), DataType::Str),
        (col(3), DataType::Bool),
        (add(col(0), int(1)), DataType::Int),
        (div(col(0), int(2)), DataType::Float),
        (mul(col(0), col(1)), DataType::Float),
        (sqrt(col(0)), DataType::Float),
        (neg(col(1)), DataType::Float),
        (abs(col(0)), DataType::Int),
    ];

    for (expr, expected) in cases {
        assert_eq!(
            expr.data_type(&schema()).unwrap(),
            expected,
            "data_type mismatch for {expr:?}"
        );

        let actual = match expr.eval(&row).unwrap() {
            Value::Int(_) => DataType::Int,
            Value::Float(_) => DataType::Float,
            Value::Bool(_) => DataType::Bool,
            Value::Str(_) => DataType::Str,
            Value::Null => panic!("unexpected Null from {expr:?}"),
        };

        assert_eq!(actual, expected, "eval type mismatch for {expr:?}");
    }
}

use super::*;
use crate::{CoreEnv, types};

#[test]
fn optional_omissions_retain_their_argument_positions() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (a, dims, order) = (c.symbol("a"), c.symbol("dims"), c.symbol("order"));
    let call = intrinsic(
        &c,
        "reshape",
        vec![Arg::Expr(a.clone()), Arg::Expr(dims.clone())],
        vec![Arg::None, Arg::Expr(order.clone())],
        &CoreEnv,
    )
    .unwrap();
    let args = types::field(&call, "function_args").unwrap().args();
    assert_eq!(args, &[a, dims, c.none_token(), order]);
}

#[test]
fn sequence_arguments_are_fortran_array_constructors() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let call = intrinsic(
        &c,
        "shape",
        vec![Arg::Seq(vec![
            Arg::Expr(c.integer(2)),
            Arg::Expr(c.integer(3)),
        ])],
        vec![Arg::None],
        &CoreEnv,
    )
    .unwrap();
    let args = types::field(&call, "function_args").unwrap().args();
    assert_eq!(args.len(), 1);
    assert_eq!(
        super::super::codegen_class(&args[0]),
        Some(CodegenClass::ArrayConstructor)
    );
    assert_eq!(
        types::field(&args[0], "elements").unwrap().args(),
        &[c.integer(2), c.integer(3)]
    );
}

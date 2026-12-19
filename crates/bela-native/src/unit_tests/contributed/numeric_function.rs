use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::Context;

#[test]
fn test_numeric_function() {
    let c = Context::global();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let e = c.mul([x.clone(), y.clone()]).unwrap();
    let op = find("native.numeric_function").unwrap();
    let run = |variables: Vec<Value>, backend: &str| {
        let mut positional = vec![Value::Expr(e.clone())];
        positional.extend(variables);
        let args = bind(op, positional, [("backend", Value::str(backend))]).unwrap();
        op.run(&Ctx::new(c, &NativeHost), &args)
    };
    let ok = run(vec![Value::Expr(x.clone()), Value::Expr(y.clone())], "python_math").unwrap();
    let Value::Dict(fields) = ok else {
        panic!("expected the checked parts")
    };
    assert!(
        fields
            .iter()
            .any(|(k, v)| k.as_str() == Some("backend") && v.as_str() == Some("python_math"))
    );
    // A free symbol left out, or an unknown backend, is an error.
    assert!(run(vec![Value::Expr(x.clone())], "python_math").is_err());
    assert!(run(vec![Value::Expr(x), Value::Expr(y)], "fortran").is_err());
}

#[test]
fn test_transform_numeric_function() {
    bela_engine::install_all();
    let c = Context::global();
    let theta = c.symbol("theta");
    let run = |name: &str, args: Vec<Value>, kw: Vec<(&str, Value)>| {
        let op = find(name).unwrap();
        op.run(&Ctx::new(c, &NativeHost), &bind(op, args, kw).unwrap())
    };
    let z = run(
        "native.Vector",
        vec![Value::int(0), Value::int(0), Value::int(1)],
        vec![],
    )
    .unwrap();
    let r = run(
        "NativeRotation.axis_angle",
        vec![z, Value::Expr(theta.clone())],
        vec![],
    )
    .unwrap();
    let parts = |variables: Vec<Value>| {
        let mut args = vec![r.clone()];
        args.extend(variables);
        run("NativeAffineTransform.numeric_function", args, vec![])
    };
    let Value::Dict(fields) = parts(vec![Value::Expr(theta.clone())]).unwrap() else {
        panic!("expected the kernel parts")
    };
    let field = |name: &str| {
        fields
            .iter()
            .find(|(k, _)| k.as_str() == Some(name))
            .unwrap()
            .1
            .clone()
    };
    let Value::Tuple(coordinates) = field("coordinates") else {
        panic!("expected coordinate symbols")
    };
    assert_eq!(coordinates.len(), 3);
    // A rotation about z leaves the third coordinate alone, for every kind.
    for kind in ["points", "vectors", "normals"] {
        let formulas = field(kind);
        assert_eq!(
            formulas.as_expr().unwrap().args()[2],
            *coordinates[2].as_expr().unwrap()
        );
    }
    // theta must be listed.
    assert!(parts(vec![]).is_err());
}

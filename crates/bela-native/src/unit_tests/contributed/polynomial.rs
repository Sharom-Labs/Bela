// The native polynomial view through the shared binder (the C adapter's path).
use crate::{Ctx, NativeHost, Result, Value, bind, find};
use bela_core::{Context, Expr, Special};

fn context() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

fn run(name: &str, args: Vec<Value>, keywords: Vec<(&str, Value)>) -> Result<Value> {
    let op = find(name).expect("shared registration");
    op.run(
        &Ctx::new(context(), &NativeHost),
        &bind(op, args, keywords)?,
    )
}

fn polynomial(e: &Expr, variables: &[&Expr]) -> Value {
    let mut args = vec![Value::Expr(e.clone())];
    args.extend(variables.iter().map(|v| Value::Expr((*v).clone())));
    run("native.Polynomial", args, vec![]).unwrap()
}

fn method(name: &str, p: &Value, args: Vec<Value>) -> Value {
    let mut all = vec![p.clone()];
    all.extend(args);
    run(name, all, vec![]).unwrap()
}

fn expr(v: &Value) -> Expr {
    v.to_expr().expect("an expression or polynomial")
}

/// x, y and (x - 1)**2 * (x + 2), expanded.
fn sample() -> (Expr, Expr, Expr) {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let e = c
        .expand(
            &c.mul([
                c.pow(&c.sub(&x, &c.integer(1)).unwrap(), &c.integer(2))
                    .unwrap(),
                c.add([x.clone(), c.integer(2)]).unwrap(),
            ])
            .unwrap(),
        )
        .unwrap();
    (x, y, e)
}

#[test]
fn test_polynomial_new() {
    let c = context();
    let (x, _, e) = sample();
    assert_eq!(expr(&polynomial(&e, &[&x])), e);
    let inverse = c.pow(&x, &c.integer(-1)).unwrap();
    let error = run(
        "native.Polynomial",
        vec![Value::Expr(inverse), Value::Expr(x)],
        vec![],
    )
    .unwrap_err();
    assert!(format!("{error:?}").contains("NotPolynomial"));
}

#[test]
fn test_polynomial_variables() {
    let (x, y, e) = sample();
    let p = polynomial(&e, &[&y, &x]);
    let Value::Tuple(vars) = method("Polynomial.variables", &p, vec![]) else {
        panic!("expected a tuple");
    };
    assert_eq!(vars.iter().map(expr).collect::<Vec<_>>(), vec![y, x]);
}

#[test]
fn test_polynomial_coefficient_ring() {
    let c = context();
    let (x, _, e) = sample();
    let half = c.div(&e, &c.integer(2)).unwrap();
    let ring = |e: &Expr| {
        expr(&method(
            "Polynomial.coefficient_ring",
            &polynomial(e, &[&x]),
            vec![],
        ))
    };
    assert_eq!(ring(&e), c.set_singleton(bela_core::Compound::Integers));
    assert_eq!(
        ring(&half),
        c.set_singleton(bela_core::Compound::Rationals)
    );
}

#[test]
fn test_polynomial_coefficients() {
    let c = context();
    let (x, _, e) = sample();
    let Value::Dict(terms) = method("Polynomial.coefficients", &polynomial(&e, &[&x]), vec![])
    else {
        panic!("expected a dictionary");
    };
    // x**3 - 3*x + 2: no x**2 term.
    assert_eq!(terms.len(), 3);
    assert!(
        terms
            .iter()
            .any(|(m, k)| expr(m) == x && expr(k) == c.integer(-3))
    );
}

#[test]
fn test_polynomial_coefficients_by_power() {
    let c = context();
    let (x, _, e) = sample();
    let Value::List(dense) = method(
        "Polynomial.coefficients_by_power",
        &polynomial(&e, &[&x]),
        vec![],
    ) else {
        panic!("expected a list");
    };
    let expected = [2, -3, 0, 1].map(|k| c.integer(k));
    assert_eq!(dense.iter().map(expr).collect::<Vec<_>>(), expected);
}

#[test]
fn test_polynomial_degree() {
    let c = context();
    let (x, y, e) = sample();
    let p = polynomial(&c.mul([e, y.clone()]).unwrap(), &[&x, &y]);
    assert!(
        matches!(method("Polynomial.degree", &p, vec![Value::Expr(x)]), Value::Int(n) if n.to_i64() == Some(3))
    );
    assert!(run("Polynomial.degree", vec![p], vec![]).is_err());
}

#[test]
fn test_polynomial_degrees() {
    let c = context();
    let (x, y, _) = sample();
    let zero = polynomial(&c.integer(0), &[&x, &y]);
    let Value::Tuple(ds) = method("Polynomial.degrees", &zero, vec![]) else {
        panic!("expected a tuple");
    };
    assert!(
        ds.iter()
            .all(|d| expr(d) == c.special(Special::NegativeInfinity))
    );
}

fn selector_call(name: &str, p: &Value, which: Value, order: &str) -> Result<Value> {
    run(
        name,
        vec![p.clone(), which],
        vec![("monomial_order", Value::str(order))],
    )
}

#[test]
fn test_polynomial_coefficient() {
    let (x, y) = (context().symbol("x"), context().symbol("y"));
    let p = polynomial(&parse("3*x**4 - 2*x**2 + 5*x"), &[&x]);
    let k =
        |which: Value| expr(&selector_call("Polynomial.coefficient", &p, which, "lex").unwrap());
    assert_eq!(k(Value::str("leading")), parse("3"));
    assert_eq!(k(Value::str("trailing")), parse("5"));
    assert_eq!(k(Value::Expr(parse("x**2"))), parse("-2"));
    assert_eq!(k(Value::Expr(parse("x**3"))), parse("0"));
    // Only "leading", "trailing" or a coefficient-1 monomial in x.
    for bad in [
        Value::str("first"),
        Value::Expr(parse("2*x")),
        Value::Expr(y),
    ] {
        assert!(selector_call("Polynomial.coefficient", &p, bad, "lex").is_err());
    }
    let zero = polynomial(&parse("0"), &[&x]);
    let z = selector_call(
        "Polynomial.coefficient",
        &zero,
        Value::str("leading"),
        "lex",
    );
    assert_eq!(expr(&z.unwrap()), parse("0"));
}

#[test]
fn test_polynomial_term() {
    let (x, y) = (context().symbol("x"), context().symbol("y"));
    let q = polynomial(&parse("x*y**3 + x**2 + y"), &[&x, &y]);
    let t = |order: &str| {
        expr(&selector_call("Polynomial.term", &q, Value::str("leading"), order).unwrap())
    };
    assert_eq!(t("lex"), parse("x**2"));
    assert_eq!(t("grevlex"), parse("x*y**3"));
    assert_eq!(t("graded_lexicographic"), parse("x*y**3"));
    let zero = polynomial(&parse("0"), &[&x]);
    let z = selector_call("Polynomial.term", &zero, Value::str("leading"), "lex");
    assert_eq!(expr(&z.unwrap()), parse("0"));
}

#[test]
fn test_polynomial_monomial() {
    let (x, y) = (context().symbol("x"), context().symbol("y"));
    let q = polynomial(&parse("3*x*y + y**5"), &[&x, &y]);
    let m = |which: Value| expr(&selector_call("Polynomial.monomial", &q, which, "lex").unwrap());
    assert_eq!(m(Value::str("leading")), parse("x*y"));
    assert_eq!(m(Value::str("trailing")), parse("y**5"));
    // A monomial selector comes back as given, present or not.
    assert_eq!(m(Value::Expr(parse("x**7"))), parse("x**7"));
    let zero = polynomial(&parse("0"), &[&x]);
    for end in ["leading", "trailing"] {
        assert!(selector_call("Polynomial.monomial", &zero, Value::str(end), "lex").is_err());
    }
}

#[test]
fn test_polynomial_then() {
    let (x, y) = (context().symbol("x"), context().symbol("y"));
    let p = polynomial(&parse("x**2 + 1"), &[&x]);
    let shift = polynomial(&parse("x + a"), &[&x]);
    // shift first, then p: p(x + a).
    let r = method("Polynomial.then", &shift, vec![p.clone()]);
    assert_eq!(expr(&r), parse("x**2 + 2*a*x + a**2 + 1"));
    let r = method("Polynomial.then", &p, vec![shift]);
    assert_eq!(expr(&r), parse("x**2 + 1 + a"));
    assert!(
        run(
            "Polynomial.then",
            vec![p.clone(), Value::Expr(x.clone())],
            vec![]
        )
        .is_err()
    );
    let two = polynomial(&parse("x*y"), &[&x, &y]);
    assert!(run("Polynomial.then", vec![p, two], vec![]).is_err());
}

#[test]
fn test_polynomial_substitute() {
    let (x, y) = (context().symbol("x"), context().symbol("y"));
    let q = polynomial(&parse("x**2*y + y"), &[&x, &y]);
    let mapping = Value::Dict(vec![(Value::Expr(y.clone()), Value::int(2))]);
    let r = method("Polynomial.substitute", &q, vec![mapping]);
    assert_eq!(expr(&r), parse("2*x**2 + 2"));
    let Value::Tuple(vars) = method("Polynomial.variables", &r, vec![]) else {
        panic!("expected a tuple");
    };
    assert_eq!(vars.iter().map(expr).collect::<Vec<_>>(), vec![x, y]);
}

#[test]
fn test_polynomial_monic() {
    let c = context();
    let (x, _, _) = sample();
    let e = c
        .add([c.mul([c.integer(2), x.clone()]).unwrap(), c.integer(1)])
        .unwrap();
    let m = method("Polynomial.monic", &polynomial(&e, &[&x]), vec![]);
    let half = c.rational(1, 2).unwrap();
    assert_eq!(expr(&m), c.add([x.clone(), half]).unwrap());
}

#[test]
fn test_polynomial_divmod() {
    let c = context();
    let (x, y, _) = sample();
    let squares = c
        .sub(
            &c.pow(&x, &c.integer(2)).unwrap(),
            &c.pow(&y, &c.integer(2)).unwrap(),
        )
        .unwrap();
    let p = polynomial(&squares, &[&x, &y]);
    let divisor = polynomial(&c.sub(&x, &y).unwrap(), &[&x, &y]);
    let Value::Tuple(qr) = method("Polynomial.__divmod__", &p, vec![divisor]) else {
        panic!("expected (quotient, remainder)");
    };
    assert_eq!(expr(&qr[0]), c.add([x.clone(), y.clone()]).unwrap());
    assert_eq!(expr(&qr[1]), c.integer(0));
    // Inexact division in two variables needs a monomial order.
    let inexact = run(
        "Polynomial.__divmod__",
        vec![p, Value::Expr(c.add([x, c.integer(1)]).unwrap())],
        vec![],
    );
    assert!(format!("{:?}", inexact.unwrap_err()).contains("groebner_basis"));
}

#[test]
fn test_polynomial_call() {
    let c = context();
    let (x, _, e) = sample();
    let p = polynomial(&e, &[&x]);
    assert_eq!(
        expr(&method("Polynomial.__call__", &p, vec![Value::int(1)])),
        c.integer(0)
    );
    assert!(run("Polynomial.__call__", vec![p], vec![]).is_err());
}

#[test]
fn test_polynomial_roots() {
    let c = context();
    let (x, _, e) = sample();
    let Value::Dict(roots) = method("Polynomial.roots", &polynomial(&e, &[&x]), vec![]) else {
        panic!("expected roots with multiplicities");
    };
    let multiplicity = |r: i64| {
        roots
            .iter()
            .find(|(k, _)| expr(k) == c.integer(r))
            .and_then(|(_, m)| {
                if let Value::Int(m) = m {
                    m.to_i64()
                } else {
                    None
                }
            })
    };
    assert_eq!((multiplicity(1), multiplicity(-2)), (Some(2), Some(1)));
}

#[test]
fn test_polynomial_count_roots() {
    let c = context();
    let (x, _, e) = sample();
    let p = polynomial(&e, &[&x]);
    let open = c
        .interval(&c.integer(-2), &c.integer(1), true, false)
        .unwrap();
    let count = |unique: bool| {
        run(
            "Polynomial.count_roots",
            vec![p.clone()],
            vec![
                ("domain", Value::Expr(open.clone())),
                ("unique", Value::Bool(unique)),
            ],
        )
        .unwrap()
    };
    // (-2, 1] holds the double root 1 but not -2.
    assert!(matches!(count(false), Value::Int(n) if n.to_i64() == Some(2)));
    assert!(matches!(count(true), Value::Int(n) if n.to_i64() == Some(1)));
    assert!(run("Polynomial.count_roots", vec![p], vec![]).is_err());
}

#[test]
fn test_polynomial_root() {
    let c = context();
    let (x, _, _) = sample();
    let quintic = c
        .add([
            c.pow(&x, &c.integer(5)).unwrap(),
            c.neg(&x).unwrap(),
            c.integer(1),
        ])
        .unwrap();
    let r = run(
        "native.PolynomialRoot",
        vec![polynomial(&quintic, &[&x]), Value::int(0)],
        vec![],
    )
    .unwrap();
    assert!(bela_polytools::rootof::is_rootof(&expr(&r)));
}

#[test]
fn test_polynomial_discriminant() {
    let c = context();
    let (x, _, e) = sample();
    // x**3 - 3*x + 2 has a double root, so its discriminant vanishes.
    let d = method("Polynomial.discriminant", &polynomial(&e, &[&x]), vec![]);
    assert_eq!(expr(&d), c.integer(0));
}

#[test]
fn test_polynomial_resultant() {
    let c = context();
    let (x, y, _) = sample();
    // Eliminating y from x - y and y**2 - 2 leaves x**2 - 2.
    let p = polynomial(&c.sub(&x, &y).unwrap(), &[&x, &y]);
    let q = polynomial(
        &c.sub(&c.pow(&y, &c.integer(2)).unwrap(), &c.integer(2))
            .unwrap(),
        &[&y],
    );
    let r = method("Polynomial.resultant", &p, vec![q, Value::Expr(y)]);
    let expected = c
        .sub(&c.pow(&x, &c.integer(2)).unwrap(), &c.integer(2))
        .unwrap();
    assert_eq!(
        c.expand(&c.sub(&expr(&r), &expected).unwrap()).unwrap(),
        c.integer(0)
    );
}

#[test]
fn test_polynomial_square_free_part() {
    let x = context().symbol("x");
    let p = polynomial(&parse("2*(x - 1)**2*(x + 2)**3*x"), &[&x]);
    let s = method("Polynomial.square_free_part", &p, vec![]);
    assert_eq!(expr(&s), parse("x**3 + x**2 - 2*x"));
}

fn parse(source: &str) -> Expr {
    bela_parsing::sympy::parse_expr(context(), source).unwrap()
}

/// Whether `a - b` expands to zero.
fn same(a: &Expr, b: &Expr) -> bool {
    let c = context();
    c.expand(&c.sub(a, b).unwrap()).unwrap().is_zero()
}

fn exprs(v: &Value) -> Vec<Expr> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => xs.iter().map(expr).collect(),
        _ => panic!("expected a sequence, got {v:?}"),
    }
}

#[test]
fn test_polynomial_square_free_factors() {
    let c = context();
    let (x, _, e) = sample();
    let p = polynomial(&c.mul([c.integer(3), e.clone()]).unwrap(), &[&x]);
    let Value::Dict(factors) = method("Polynomial.square_free_factors", &p, vec![]) else {
        panic!("expected a dict");
    };
    let mut product = c.integer(1);
    for (f, k) in &factors {
        let Value::Int(k) = k else {
            panic!("multiplicity")
        };
        let k: i64 = k.to_big().try_into().unwrap();
        let k = c.integer(k);
        product = c.mul([product, c.pow(&expr(f), &k).unwrap()]).unwrap();
    }
    assert!(same(&product, &c.mul([c.integer(3), e]).unwrap()));
    assert_eq!(factors.len(), 3); // 3, x - 1 (twice), x + 2
    let zero = polynomial(&c.integer(0), &[&x]);
    assert!(run("Polynomial.square_free_factors", vec![zero], vec![]).is_err());
}

#[test]
fn test_polynomial_interpolate() {
    let c = context();
    let x = c.symbol("x");
    let points = Value::List(
        [(0, 1), (1, 3), (2, 7), (3, 13)]
            .iter()
            .map(|&(a, b)| Value::Tuple(vec![Value::int(a), Value::int(b)]))
            .collect(),
    );
    let p = run(
        "Polynomial.interpolate",
        vec![points, Value::Expr(x.clone())],
        vec![],
    )
    .unwrap();
    assert!(same(&expr(&p), &parse("x**2 + x + 1")));
    let dict = Value::Dict(vec![
        (Value::int(1), Value::int(5)),
        (Value::int(2), Value::int(5)),
    ]);
    let p = run(
        "Polynomial.interpolate",
        vec![dict, Value::Expr(x.clone())],
        vec![],
    )
    .unwrap();
    assert_eq!(expr(&p), c.integer(5));
    let clash = Value::Dict(vec![
        (Value::int(1), Value::int(5)),
        (Value::Expr(c.integer(1)), Value::int(6)),
    ]);
    assert!(
        run(
            "Polynomial.interpolate",
            vec![clash, Value::Expr(x)],
            vec![]
        )
        .is_err()
    );
}

#[test]
fn test_polynomial_cyclotomic() {
    let x = context().symbol("x");
    let p = run(
        "Polynomial.cyclotomic",
        vec![Value::int(6), Value::Expr(x.clone())],
        vec![],
    )
    .unwrap();
    assert_eq!(expr(&p), parse("x**2 - x + 1"));
    assert!(
        run(
            "Polynomial.cyclotomic",
            vec![Value::int(0), Value::Expr(x)],
            vec![]
        )
        .is_err()
    );
}

#[test]
fn test_polynomial_horner_form() {
    let (x, y) = (context().symbol("x"), context().symbol("y"));
    let e = parse("x**3*y + 2*x**2 + 3*x*y**2 + 4");
    let h = method("Polynomial.horner_form", &polynomial(&e, &[&x, &y]), vec![]);
    assert!(matches!(h, Value::Expr(_)));
    assert!(same(&expr(&h), &e));
    assert_ne!(expr(&h), e);
}

#[test]
fn test_polynomial_functional_decomposition() {
    let c = context();
    let x = c.symbol("x");
    // (x**2 + 1)**2 + (x**2 + 1) composed: f(g) with f = x**2 + x, g = x**2 + 1.
    let e = c.expand(&parse("(x**2 + 1)**2 + (x**2 + 1)")).unwrap();
    let parts = exprs(&method(
        "Polynomial.functional_decomposition",
        &polynomial(&e, &[&x]),
        vec![],
    ));
    assert_eq!(parts.len(), 2);
    let mut map = bela_core::hash::ExprMap::default();
    map.insert(x, parts[1].clone());
    let composed = bela_core::subs::xreplace(std::slice::from_ref(&parts[0]), &map).unwrap();
    assert!(same(&composed[0], &e));
}

fn basis(polys: &[&str], order: &str) -> Value {
    let c = context();
    let list = Value::List(polys.iter().map(|s| Value::Expr(parse(s))).collect());
    run(
        "native.groebner_basis",
        vec![list, Value::Expr(c.symbol("x")), Value::Expr(c.symbol("y"))],
        vec![("monomial_order", Value::str(order))],
    )
    .unwrap()
}

#[test]
fn test_polynomial_groebner_basis() {
    let g = basis(&["x**2 + y**2 - 1", "x - y"], "lex");
    let ctx = Ctx::new(context(), &NativeHost);
    let elements: Vec<Expr> = (0..crate::payload::len(&ctx, &g).unwrap().unwrap())
        .map(|i| {
            expr(
                &crate::payload::item(&ctx, &g, &Value::int(i as i64))
                    .unwrap()
                    .unwrap(),
            )
        })
        .collect();
    assert_eq!(elements, vec![parse("x - y"), parse("2*y**2 - 1")]);
    // The order is required, and only the documented spellings are accepted.
    let list = Value::List(vec![Value::Expr(parse("x - y"))]);
    let x = Value::Expr(context().symbol("x"));
    assert!(
        run(
            "native.groebner_basis",
            vec![list.clone(), x.clone()],
            vec![]
        )
        .is_err()
    );
    let unknown = vec![("monomial_order", Value::str("grlexx"))];
    assert!(
        run(
            "native.groebner_basis",
            vec![list.clone(), x.clone()],
            unknown
        )
        .is_err()
    );
    let upper = vec![("monomial_order", Value::str("GRADED_REVERSE_LEXICOGRAPHIC"))];
    assert!(run("native.groebner_basis", vec![list, x], upper).is_ok());
}

#[test]
fn test_polynomial_groebner_reduce() {
    let g = basis(&["x**2 + y**2 - 1", "x - y"], "grevlex");
    let p = parse("x**3 + y");
    let Value::Tuple(qr) = method(
        "NativeGroebnerBasis.reduce",
        &g,
        vec![Value::Expr(p.clone())],
    ) else {
        panic!("expected (quotients, remainder)");
    };
    let generators = exprs(&Value::List(
        (0..2)
            .map(|i| {
                let ctx = Ctx::new(context(), &NativeHost);
                crate::payload::item(&ctx, &g, &Value::int(i))
                    .unwrap()
                    .unwrap()
            })
            .collect(),
    ));
    let c = context();
    let mut total = expr(&qr[1]);
    for (q, g) in exprs(&qr[0]).iter().zip(&generators) {
        total = c
            .add([total, c.mul([q.clone(), g.clone()]).unwrap()])
            .unwrap();
    }
    assert!(same(&total, &p));
}

#[test]
fn test_polynomial_groebner_remainder() {
    let g = basis(&["x**2 + y**2 - 1", "x - y"], "grevlex");
    let r = method(
        "NativeGroebnerBasis.remainder",
        &g,
        vec![Value::Expr(parse("x**2"))],
    );
    assert!(same(&expr(&r), &parse("1/2")));
    let r = method(
        "NativeGroebnerBasis.remainder",
        &g,
        vec![Value::Expr(parse("x*y - 1/2"))],
    );
    assert!(expr(&r).is_zero());
}

#[test]
fn test_polynomial_groebner_variables() {
    let g = basis(&["x - y"], "lex");
    let v = method("NativeGroebnerBasis.variables", &g, vec![]);
    assert_eq!(exprs(&v), vec![parse("x"), parse("y")]);
}

#[test]
fn test_polynomial_groebner_monomial_order() {
    let g = basis(&["x - y"], "Graded_Lexicographic");
    let order = method("NativeGroebnerBasis.monomial_order", &g, vec![]);
    assert!(matches!(order, Value::Str(s) if &*s == "grlex"));
}

#[test]
fn test_polynomial_groebner_contains() {
    let g = basis(&["x**2 + y**2 - 1", "x - y"], "lex");
    let inside = method(
        "NativeGroebnerBasis.contains",
        &g,
        vec![Value::Expr(parse("2*x*y - 1"))],
    );
    let outside = method(
        "NativeGroebnerBasis.contains",
        &g,
        vec![Value::Expr(parse("x"))],
    );
    assert!(matches!(inside, Value::Bool(true)));
    assert!(matches!(outside, Value::Bool(false)));
}

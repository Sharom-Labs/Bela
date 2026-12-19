use super::*;
use NativeValue::{Expr as E, List as L, Matrix as M};

fn parse(c: &Context, s: &str) -> Expr {
    crate::parse(c, s).unwrap()
}
fn row(op: &str) -> &'static Row {
    bela_operation_schema::core_typed::declaration(op).unwrap()
}
fn proves(c: &Context, op: &str, args: &[NativeValue], out: NativeValue) {
    let r =
        publish(c, row(op), args, out, Evidence::Proved).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    assert_eq!(r.evidence, Evidence::Proved);
}
fn refuses(c: &Context, op: &str, args: &[NativeValue], out: NativeValue) {
    assert!(
        matches!(
            publish(c, row(op), args, out, Evidence::Proved),
            Err(Failure::Verification)
        ),
        "{op}"
    );
}
#[test]
fn exact_rewrite_mutation_audit() {
    let c = Context::new();
    let input = parse(&c, "x*(x+1)");
    for r in bela_operation_schema::core_typed::rows()
        .iter()
        .filter(|r| r.checker == Some(Checker::ExactRewrite))
    {
        let args = [E(input.clone())];
        proves(&c, r.id, &args, E(parse(&c, "x**2+x")));
        for bad in [
            "x**2",
            "x**2+x+1",
            "(x**2+x)*x/x**2",
            "(x**2+x)*sqrt(x**2)/x",
        ] {
            refuses(&c, r.id, &args, E(parse(&c, bad)));
        }
    }
    let r = row("core.expand_log");
    let a = [E(parse(&c, "log(x*y)"))];
    refuses(&c, r.id, &a, E(parse(&c, "log(x)+log(y)")));
    let branch = E(parse(&c, "log(x)+log(y)"));
    if matches!(
        check_claim(&c, r, Checker::ExactRewrite, &a, &branch),
        Verdict::Refuted { .. }
    ) {
        assert!(publish(&c, r, &a, branch, Evidence::Unsupported).is_err());
    }
}
#[test]
fn scalar_gcd_mutation_audit() {
    let c = Context::new();
    let args = [E(c.integer(12)), E(c.integer(18))];
    proves(&c, "number.igcd", &args, E(c.integer(6)));
    for bad in [3, -6, 12] {
        refuses(&c, "number.igcd", &args, E(c.integer(bad)));
    }
}
#[test]
fn signed_resultant_mutation_audit() {
    let c = Context::new();
    let args = [E(parse(&c, "x-1")), E(parse(&c, "x-2")), E(c.symbol("x"))];
    proves(&c, "polys.resultant", &args, E(c.integer(-1)));
    for bad in [0, 1, -2] {
        refuses(&c, "polys.resultant", &args, E(c.integer(bad)));
    }
}
#[test]
fn matrix_solution_mutation_audit() {
    let c = Context::new();
    let matrix = |r, cols, nums: &[i64]| {
        M(Matrix::new(
            r,
            cols,
            nums.iter().map(|&n| c.integer(n)).collect(),
        ))
    };
    let args = [matrix(2, 2, &[2, 0, 0, 3]), matrix(2, 2, &[4, 10, 9, 21])];
    proves(
        &c,
        "matrix.matrix_solve",
        &args,
        matrix(2, 2, &[2, 5, 3, 7]),
    );
    for bad in [
        matrix(2, 1, &[2, 3]),
        matrix(2, 2, &[2, 6, 3, 7]),
        matrix(2, 2, &[5, 2, 7, 3]),
    ] {
        refuses(&c, "matrix.matrix_solve", &args, bad);
    }
    let singular = [matrix(2, 2, &[1, 0, 1, 0]), matrix(2, 1, &[1, 1])];
    refuses(&c, "matrix.matrix_solve", &singular, matrix(2, 1, &[1, 0]));
}
#[test]
fn linear_tuple_mutation_audit() {
    let c = Context::new();
    let args = [
        L(vec![parse(&c, "x+2*y-5"), parse(&c, "3*x-y-1")]),
        L(vec![c.symbol("x"), c.symbol("y")]),
    ];
    let tuple = |xs: &[i64]| L(xs.iter().map(|&x| c.integer(x)).collect());
    proves(&c, "solvers.linsolve", &args, tuple(&[1, 2]));
    for bad in [tuple(&[]), tuple(&[2, 1]), tuple(&[1, 2, 1, 2])] {
        refuses(&c, "solvers.linsolve", &args, bad);
    }
    let singular = [
        L(vec![parse(&c, "x-1")]),
        L(vec![c.symbol("x"), c.symbol("y")]),
    ];
    refuses(&c, "solvers.linsolve", &singular, tuple(&[1, 2]));
}
#[test]
fn scalar_root_list_mutation_audit() {
    let c = Context::new();
    let args = [L(vec![parse(&c, "x**2-1")]), L(vec![c.symbol("x")])];
    let roots = |xs: &[i64]| L(xs.iter().map(|&x| c.integer(x)).collect());
    proves(&c, "solvers.nonlinsolve", &args, roots(&[-1, 1]));
    for bad in [
        roots(&[1]),
        roots(&[1, 1]),
        roots(&[1, -1]),
        roots(&[-1, 1, 2]),
        roots(&[-1, 2]),
    ] {
        refuses(&c, "solvers.nonlinsolve", &args, bad);
    }
    let system = [
        L(vec![parse(&c, "x**2-1"), parse(&c, "y-2")]),
        L(vec![c.symbol("x"), c.symbol("y")]),
    ];
    refuses(&c, "solvers.nonlinsolve", &system, roots(&[-1, 2, 1, 2]));
    let produced = execute(&c, row("solvers.nonlinsolve"), &args, Evidence::Proved).unwrap();
    assert_eq!(
        produced.evidence_detail.completeness,
        crate::Completeness::CompleteCertified
    );
}

#[test]
fn newly_linked_scalar_fixtures_prove_and_boundaries_refuse() {
    let c = Context::new();
    let mut tested = 0;
    for r in bela_operation_schema::core_typed::rows()
        .iter()
        .filter(|r| {
            matches!(
                r.checker,
                Some(
                    Checker::IntegerEnumeration
                        | Checker::PolynomialScalar
                        | Checker::RationalIdentity
                        | Checker::RationalRoot
                )
            )
        })
    {
        let (fixtures, expected) = if r.id == "core.factor_terms" {
            // The public fixture has two symbols. This checker admits QQ[x].
            (&["x**2+x"][..], "x*(x+1)")
        } else {
            (r.fixtures.as_slice(), r.expected)
        };
        let args: Vec<_> = fixtures.iter().map(|value| E(parse(&c, value))).collect();
        let proof =
            execute(&c, r, &args, Evidence::Proved).unwrap_or_else(|e| panic!("{}: {e:?}", r.id));
        assert_eq!(proof.evidence, Evidence::Proved, "{}", r.id);
        let E(answer) = proof.result else {
            panic!("{}: not a scalar", r.id)
        };
        assert_eq!(answer, parse(&c, expected), "{}", r.id);
        tested += 1;
    }
    assert_eq!(tested, 31);
    for (op, input) in [
        ("core.sqrt", vec!["2"]),
        ("number.primorial", vec!["33"]),
        ("polys.sqf_part", vec!["(2*x+1)**2", "x"]),
        ("polys.together", vec!["1/x+1/y"]),
        ("core.factor_terms", vec!["x*y+x"]),
    ] {
        let args: Vec<_> = input.iter().map(|value| E(parse(&c, value))).collect();
        let r = row(op);
        assert!(execute(&c, r, &args, Evidence::Unsupported).is_ok(), "{op}");
        assert!(
            matches!(
                execute(&c, r, &args, Evidence::Proved),
                Err(Failure::Verification)
            ),
            "{op}"
        );
    }
}

#[test]
fn lane6_typed_fixtures_and_fail_closed() {
    use NativeValue::{Size as S, Text as T};
    let c = Context::new();
    let decode = |ty, raw: &str| match ty {
        Ty::Expr | Ty::Symbol => E(parse(&c, raw)),
        Ty::Size => S(raw.parse().unwrap()),
        Ty::Text => T(raw.to_owned()),
        Ty::Matrix => {
            let rows: Vec<_> = raw.split(';').collect();
            let cols = rows[0].split(',').count();
            M(Matrix::new(
                rows.len(),
                cols,
                rows.iter()
                    .flat_map(|row| row.split(',').map(|v| parse(&c, v)))
                    .collect(),
            ))
        }
        _ => panic!("unexpected fixture type"),
    };
    let mut count = 0;
    for r in bela_operation_schema::core_typed::rows() {
        if !matches!(
            r.checker,
            Some(Checker::MatrixStructure | Checker::ArithmeticText | Checker::ScalarObligation)
        ) {
            continue;
        }
        let args: Vec<_> = r
            .args
            .iter()
            .zip(&r.fixtures)
            .map(|((_, ty), raw)| decode(*ty, raw))
            .collect();
        let result =
            execute(&c, r, &args, Evidence::Proved).unwrap_or_else(|e| panic!("{}: {e:?}", r.id));
        assert_eq!(result.evidence, Evidence::Proved, "{}", r.id);
        let wrong = match result.result {
            E(_) => E(c.int(999)),
            T(_) => T("invalid expression;".to_owned()),
            M(_) => M(Matrix::new(1, 1, vec![c.int(999)])),
            _ => unreachable!(),
        };
        refuses(&c, r.id, &args, wrong);
        count += 1;
    }
    assert_eq!(count, 24);
    for (op, args) in [
        ("printing.sstr", vec![E(c.symbol("outside"))]),
        ("core.parse_expr", vec![T("long_name + 1".to_owned())]),
        (
            "simplify.collect",
            vec![E(parse(&c, "1/x+x")), E(c.symbol("x"))],
        ),
        (
            "polys.discriminant",
            vec![E(parse(&c, "x**3+1")), E(c.symbol("x"))],
        ),
    ] {
        assert!(
            execute(&c, row(op), &args, Evidence::Unsupported).is_ok(),
            "{op}"
        );
        assert!(
            matches!(
                execute(&c, row(op), &args, Evidence::Proved),
                Err(Failure::Verification)
            ),
            "{op}"
        );
    }
}

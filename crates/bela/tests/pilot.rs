// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(all(target_os = "macos", debug_assertions), allow(linker_messages))]

use bela::{Context, Error, Evidence, factor, gcd, integrate, simplify};
use bela_native::{Ctx, NativeHost, Value, bind::run_op};

#[test]
fn shadow_registrations_and_shared_kernels() {
    bela::shadow_check().unwrap();
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let polynomial = x.powi(2) - 1;
    let a = c.integer(12);
    let b = c.integer(18);
    let r = [
        ("gcd", vec![a.clone(), b.clone()], gcd(&a, &b).unwrap()),
        (
            "factor",
            vec![polynomial.clone()],
            factor(&polynomial).unwrap(),
        ),
        (
            "integrate",
            vec![polynomial.clone(), x.clone()],
            integrate(&polynomial, &x).unwrap(),
        ),
        (
            "simplify",
            vec![polynomial.clone()],
            simplify(&polynomial).unwrap(),
        ),
    ];
    for (name, args, generated) in r {
        let prior = run_op(
            &Ctx::new(&c, &NativeHost),
            bela_native::find(name).unwrap(),
            args.into_iter().map(Value::Expr).collect(),
            vec![],
        )
        .unwrap();
        assert!(matches!(prior, Value::Expr(e) if e == generated), "{name}");
    }
    assert_eq!(gcd(&a, &b).unwrap(), c.integer(6));
    assert_eq!(factor(&polynomial).unwrap(), (&x - 1) * (&x + 1));
    assert_eq!(integrate(&x.powi(2), &x).unwrap(), x.powi(3) / c.integer(3));
}

#[test]
fn unsupported_checks_and_unknown_rewrites_fail_closed() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = Context::new().symbol("y");
    assert!(matches!(gcd(&x, &y), Err(Error::ContextMismatch)));
    assert_eq!(gcd::verified(&x, &x).unwrap(), x);
    assert_eq!(
        gcd::with_evidence(&x, &x).unwrap(),
        (x.clone(), Evidence::Proved)
    );
    for result in [
        factor::with_evidence(&x),
        integrate::with_evidence(&x, &x),
        simplify::with_evidence(&x),
    ] {
        assert!(matches!(
            result,
            Err(Error::Verification(Evidence::Inconclusive))
        ));
    }
    for result in [
        factor::verified(&x),
        integrate::verified(&x, &x),
        simplify::verified(&x),
    ] {
        assert!(matches!(
            result,
            Err(Error::Verification(Evidence::Inconclusive))
        ));
    }
    assert!(matches!(factor(&x.powi(50)), Err(Error::Budget)));
    let unknown = x.sin();
    assert!(matches!(
        integrate(&unknown, &x),
        Err(Error::UnsupportedDomain)
    ));
    assert_eq!(simplify(&unknown).unwrap(), unknown);

    let y = c.symbol("y");
    let unknown = x.powi(2) + y;
    assert!(matches!(factor(&unknown), Err(Error::UnsupportedDomain)));
    assert_eq!(simplify(&unknown).unwrap(), unknown);
}

#[test]
fn dsolve_declines_over_budget_equations_but_still_proves_a_small_family() {
    use bela::dsolve_with_evidence;
    use bela_core::function::FunctionHead;

    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let head = FunctionHead::undefined("y", &[]).unwrap();
    let y = c.apply(&head, std::slice::from_ref(&x)).unwrap();
    let dy = c.derivative(&y, &[(x, c.one())], false).unwrap();
    let mut wide: Vec<_> = (0..256).map(|i| c.symbol(&format!("a{i}"))).collect();
    wide.push(dy.clone());
    let refused = dsolve_with_evidence(&c.add(wide).unwrap(), &y, Evidence::Proved).unwrap_err();
    assert_eq!(refused.achieved, Evidence::Inconclusive);
    let good = dsolve_with_evidence(&(dy - 1), &y, Evidence::Proved).unwrap();
    assert_eq!(good.evidence, Evidence::Proved);
}

#[test]
fn solve_proves_the_root_set_under_the_input_denominator_premise() {
    use bela::{Evidence, check_solve_with_evidence, solve_with_evidence};
    use bela_core::Compound;

    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let equation = (&x + 1) / &y;
    let report = solve_with_evidence(&equation, &x, Evidence::Proved).unwrap();
    assert_eq!(report.result, [c.int(-1)]);
    let premise = c.relational(Compound::Unequality, &y, &c.zero()).unwrap();
    assert_eq!(report.conditions, [premise.clone()]);
    assert_eq!(report.evidence_detail.definedness, [premise]);
    assert!(check_solve_with_evidence(&equation, &x, &[c.one()], Evidence::Proved).is_err());
}

#[test]
fn solve_proves_unique_real_exponential_but_declines_incomplete_lists() {
    use bela::{Evidence, check_solve_with_evidence, solve_with_evidence};
    use bela_core::{Func, assume::Fact};
    bela_engine::install_all();
    let c = Context::new();
    let t = c.symbol("t");
    let real = c.symbol_with("r", &[(Fact::Real, true)]).unwrap();
    let eq = |x: &bela::Expr| c.func(Func::Exp, &[x.clone()]).unwrap() - 2;
    let log = c.func(Func::Log, &[c.integer(2)]).unwrap();
    assert_eq!(
        solve_with_evidence(&eq(&real), &real, Evidence::Proved)
            .unwrap()
            .result,
        [log]
    );
    for e in [c.func(Func::Sin, &[t.clone()]).unwrap(), eq(&t), c.zero()] {
        assert_eq!(
            solve_with_evidence(&e, &t, Evidence::Failed)
                .unwrap_err()
                .achieved,
            Evidence::Inconclusive
        );
    }
    let poly = t.powi(2) - 1;
    // Inject a genuine root but omit its mate: membership is not completeness.
    assert_eq!(
        check_solve_with_evidence(&poly, &t, &[c.one()], Evidence::Failed)
            .unwrap_err()
            .achieved,
        Evidence::Inconclusive
    );
}

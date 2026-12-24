//! Kernel unit tests of `bela_core::build` that reach subsystems through
//! kernel hooks (simplify, the solvers, summation): they run here, with
//! every subsystem installed, since a kernel unit test cannot depend on
//! the subsystem crates.
#![allow(unused_imports)]

fn install() {
    bela_engine::install_all();
}

/// From `crates/bela-core/src/build/complex/mod.rs`.
mod build_complex {
    use super::install;
    use bela_core::assume::Fact;
    use bela_core::build::complex::*;
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::*;

    #[test]
    fn real_imag_result_propagates_recursion_failure() {
        install();
        for deep in [false, true] {
            let c = Context::new();
            let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
            let root = c.pow_(&c.sub_(&p, &c.int(7)), &c.rat(1.into(), 2.into()));
            let airy = c.func_(Func::Airyai, vec![root]);
            let mut f = c.func_(Func::Sin, vec![airy]);
            for _ in 0..2 {
                f = c.as_real_imag_deep(&f, deep).unwrap().1;
            }
            let result = c.as_real_imag_deep(&f, deep);
            // Clear the old implementation's deferred failure even when the
            // assertion fails: the Result itself must carry this error.
            let _ = bela_core::build::take_deferred_error();
            let _ = bela_core::build::func::take_eval_error();
            assert!(matches!(result, Err(ref e) if bela_core::recursion::is_recursion_error(e)));
        }
    }
}

/// From `crates/bela-core/src/build/equals/rational_witness.rs`.
mod build_equals_rational_witness {
    use super::install;
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::*;
    use bela_simplify::equals::rational_witness::*;

    fn int(c: &Context, n: i64) -> Expr {
        c.number(Number::int(n))
    }

    #[test]
    fn rational_identities_and_conjugates_are_not_false_certificates() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let numerator = c.sub_(&c.pow_(&x, &int(&c, 2)), &c.one());
        let denominator = c.sub_(&x, &c.one());
        let quotient = c.mul_(vec![numerator, c.pow_(&denominator, &int(&c, -1))]);
        let identity = c.sub_(&quotient, &c.add_(vec![x.clone(), c.one()]));
        assert!(!c.exact_rational_nonzero_witness(&identity));
        assert_eq!(c.equals(&identity, &c.zero()).unwrap(), Some(true));
        let conjugate = c.func_(Func::Conjugate, vec![x.clone()]);
        // Real sample points cannot distinguish x from conjugate(x).
        assert!(!c.exact_rational_nonzero_witness(&c.sub_(&x, &conjugate)));
        let norm = c.add_(vec![c.mul_(vec![x, conjugate]), int(&c, 4)]);
        assert!(c.exact_rational_nonzero_witness(&norm));
    }
}

/// From `crates/bela-core/src/build/construction/error_boundaries.rs`.
mod build_error_boundaries {
    use super::install;
    use bela_core::assume::{Fact, ask};
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::build::{defer_error, func, take_pending_error};
    use bela_core::*;
    use bela_core::{Context, Error, Func, Special};

    #[test]
    fn interrupted_fact_is_not_cached_and_next_call_recovers() {
        install();
        let c = Context::new();
        let value = c
            .func(Func::Erfi, &[c.special(Special::ImaginaryUnit)])
            .unwrap();
        let reciprocal = c.div(&c.integer(1), &value).unwrap();
        for _ in 0..2 {
            // Asked where no level of recursion is left.
            let interrupted = recursion::nested_n(recursion::MAX_DEPTH, || {
                ask(&reciprocal, Fact::Finite)
            });
            assert_eq!(interrupted.unwrap(), None);
            assert!(
                take_pending_error().is_some_and(|e| recursion::is_recursion_error(&e))
            );
            assert_eq!(ask(&c.integer(2), Fact::Finite), Some(true));
            assert!(take_pending_error().is_none());
        }
        // erfi(I) = I*erf(1) is finite and isn't zero.
        assert_eq!(ask(&reciprocal, Fact::Finite), Some(true));
        assert!(take_pending_error().is_none());
    }
}

/// From `crates/bela-core/src/build/memo/mod.rs`.
mod build_memo {
    use super::install;
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::expr::{Context, Expr};
    use bela_core::*;

    /// `clear_memos` (SymPy's `clear_cache`) frees the nodes the solver
    /// memos hold: `factor`, `expand`, `as_numer_denom`, `simplify`.
    #[test]
    fn clear_memos_frees_memoized_nodes() {
        install();
        let c = Context::new();
        let x = c.symbol("memo_freeing_x");
        let y = c.symbol("memo_freeing_y");
        let held = [x.clone(), y.clone()];
        let before = c.len();
        let s = c.add_(vec![x.clone(), y.clone()]);
        let e = c.mul_(vec![c.pow_(&s, &c.int(3)), c.pow_(&y, &c.int(-2))]);
        let weak = e.downgrade();
        let (n, d) = c.as_numer_denom(&e);
        let ex = c.expand_(&e);
        let f = c.factor(&ex, &[]).unwrap();
        let si = c.simplify(&ex, Default::default()).unwrap();
        let outputs: Vec<_> = [n, d, ex, f, si].iter().map(Expr::downgrade).collect();
        let dx = c.diff1(&e, &x).unwrap().downgrade();
        drop((s, e));
        // The memos keep the expression (and their answers) alive...
        assert!(weak.upgrade().is_some());
        bela_core::build::clear_memos();
        // ...until they are emptied.
        assert!(dx.upgrade().is_none());
        assert!(weak.upgrade().is_none());
        assert!(outputs.iter().all(|w| w.upgrade().is_none()));
        assert!(c.len() <= before);
        drop(held);
    }
}

/// From `crates/bela-core/src/build/relsimp.rs`.
mod build_relsimp {
    use super::install;
    use bela_core::Special;
    use bela_core::assume::Fact;
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::*;
    use bela_simplify::relsimp::*;

    #[test]
    fn interval_endpoints_keep_overloaded_arithmetic() {
        install();
        let c = Context::new();
        let inf = c.special(Special::Infinity);
        let bound = c.accum_new(&c.neg_(&inf), &inf).unwrap();
        let r = c.symbol_with("r", &[(Fact::Real, true)]).unwrap();
        assert!(!has_nonfinite_scalar(&bound));
        assert!(has_nonfinite_scalar(&inf));
        assert!(has_nonfinite_scalar(&c.nan()));
        assert_eq!(c.py_sub(&bound, &r).unwrap(), bound);
        // Preserve 1.14's canonical direction after its overloaded r-Bounds
        // subtraction; certify all six exact forms, not just equivalence.
        for (kind, expected_kind) in [
            (Compound::Equality, Compound::Equality),
            (Compound::Unequality, Compound::Unequality),
            (Compound::StrictLessThan, Compound::StrictGreaterThan),
            (Compound::LessThan, Compound::GreaterThan),
            (Compound::StrictGreaterThan, Compound::StrictLessThan),
            (Compound::GreaterThan, Compound::LessThan),
        ] {
            let input = c.relational(kind, &bound, &r).unwrap();
            let expected = c.relational(expected_kind, &bound, &c.zero()).unwrap();
            assert_eq!(
                c.simplify(&input, SimplifyOpts::default()).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn infinite_atomic_products_do_not_equal_finite_scalars() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let p = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
        for infinity in [
            Special::Infinity,
            Special::NegativeInfinity,
            Special::ComplexInfinity,
        ] {
            let product = c.mul_(vec![c.special(infinity), x.clone()]);
            for finite in [c.zero(), c.one(), p.clone()] {
                let input = c.relational(Compound::Equality, &product, &finite).unwrap();
                assert_eq!(
                    c.simplify(&input, SimplifyOpts::default()).unwrap(),
                    c.boolean(false)
                );
                let input = c
                    .relational(Compound::Unequality, &finite, &product)
                    .unwrap();
                assert_eq!(
                    c.simplify(&input, SimplifyOpts::default()).unwrap(),
                    c.boolean(true)
                );
            }
            let y = c.symbol("y");
            let input = c.relational(Compound::Equality, &product, &y).unwrap();
            let simplified = c.simplify(&input, SimplifyOpts::default()).unwrap();
            assert!(matches!(
                simplified.node(),
                Node::Compound(Compound::Equality, _)
            ));
            let map = [(x.clone(), c.one()), (y, c.special(infinity))]
                .into_iter()
                .collect();
            let point = bela_core::subs::xreplace(&[simplified], &map).unwrap();
            assert_eq!(point[0], c.boolean(true));
        }
        let input = c
            .relational(
                Compound::Equality,
                &c.mul_(vec![c.special(Special::Infinity), x]),
                &c.zero(),
            )
            .unwrap();
        assert!(matches!(
            input.node(),
            Node::Compound(Compound::Equality, _)
        ));
    }

    #[test]
    fn nonfinite_relations_do_not_normalize_through_nan_coefficients() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let r = c.symbol_with("r", &[(Fact::Real, true)]).unwrap();
        let lhs = c.mul_(vec![
            c.special(Special::NegativeInfinity),
            c.special(Special::ImaginaryUnit),
            x.clone(),
        ]);
        for (kind, reversed) in [
            (Compound::Equality, Compound::Equality),
            (Compound::Unequality, Compound::Unequality),
            (Compound::StrictLessThan, Compound::StrictGreaterThan),
            (Compound::LessThan, Compound::GreaterThan),
            (Compound::StrictGreaterThan, Compound::StrictLessThan),
            (Compound::GreaterThan, Compound::LessThan),
        ] {
            let input = c.relational(kind, &lhs, &r).unwrap();
            let expected = c.relational(reversed, &r, &lhs).unwrap();
            assert_eq!(
                c.simplify(&input, SimplifyOpts::default()).unwrap(),
                expected
            );
        }
        let inf = c.special(Special::Infinity);
        let input = c
            .relational(Compound::Equality, &c.mul_(vec![c.int(2), x.clone()]), &inf)
            .unwrap();
        let expected = c.relational(Compound::Equality, &x, &inf).unwrap();
        assert_eq!(
            c.simplify(&input, SimplifyOpts::default()).unwrap(),
            expected
        );
    }
}

/// From `crates/bela-core/src/build/series/nseries.rs`.
mod build_series_nseries {
    use super::install;
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::*;
    use bela_series::asymptotic::nseries::*;

    #[test]
    fn exponential_preserves_unknown_argument_order_error() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let k = c.symbol("k");
        let base = c.func_(Func::Besselk, vec![x.clone(), c.one()]);
        let argument = c.mul_(vec![
            c.pow_(&x, &c.pow_(&k, &c.div_(&c.one(), &c.int(2)))),
            c.log_(&base).unwrap(),
        ]);
        let exponential = c.exp_(&argument).unwrap();
        let exponential_result = c.eval_nseries_direct(&exponential, &x, 3, None, &c.zero());
        assert!(matches!(exponential_result, Err(Error::NotImplemented(_))));
    }
}

/// From `crates/bela-core/src/build/series/special.rs`.
mod build_series_special {
    use super::install;
    use bela_core::build::simplify_settings::SimplifyOpts;
    use bela_core::expr::{Context, Func};
    use bela_core::*;

    #[test]
    fn indeterminate_substitution_still_uses_the_directional_limit() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let argument = c.div_(&c.func_(Func::Sin, vec![x.clone()]), &x);
        for (function, expected) in [(Func::Floor, c.zero()), (Func::Ceiling, c.one())] {
            let expression = c.func_(function, vec![argument.clone()]);
            assert_eq!(
                c.eval_nseries_direct(&expression, &x, 3, None, &c.one())
                    .unwrap(),
                expected,
            );
        }
    }
}

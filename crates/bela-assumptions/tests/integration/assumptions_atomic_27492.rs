//! Independent ROOT certificates for #27492 and public Pow nonzero semantics.
use bela_assumptions::cnf::COMPOSITES;
use bela_assumptions::cnf::composite;
use bela_assumptions::prelude::*;
use bela_core::predicate::Pred;
use bela_core::{Context, Func, Result, Special};

#[test]
fn every_composite_is_atomic_but_its_definition_is_entailed() -> Result<()> {
    let c = Context::new();
    let x = c.symbol("x");
    for p in COMPOSITES {
        let atom = c.q(p, std::slice::from_ref(&x));
        let cnf = c.assume_cnf(&atom)?;
        assert_eq!(cnf.clauses.len(), 1);
        assert_eq!(cnf.all_predicates(), [atom.clone()].into());
        let definition = c.pred_or(composite(p).unwrap(), Some(std::slice::from_ref(&x)));
        let equivalence = c.equivalent(vec![atom, definition])?;
        assert_eq!(
            c.satask(&equivalence, &c.boolean(true), &[], true)?,
            Some(true)
        );
    }
    Ok(())
}

#[test]
fn all_add_schemas_have_linear_clause_and_quadratic_literal_counts() -> Result<()> {
    let c = Context::new();
    for n in [2, 3, 5, 10, 17, 32, 64] {
        let args: Vec<_> = (0..n).map(|i| c.symbol(&format!("v{i}"))).collect();
        let sum = c.add(args)?;
        let cnfs = c
            .class_facts(&sum)?
            .iter()
            .map(|f| c.assume_cnf(f))
            .collect::<Result<Vec<_>>>()?;
        let mut counts: Vec<_> = cnfs.iter().map(|f| f.clauses.len()).collect();
        counts.sort();
        assert_eq!(counts, vec![1, 1, 1, 1, 1, n, n]);
        let literals: usize = cnfs.iter().flat_map(|f| &f.clauses).map(|c| c.len()).sum();
        assert_eq!(literals, 3 * n * n + 7 * n + 5);
    }
    Ok(())
}

#[test]
fn abs_does_not_assert_finiteness_for_an_unknown_or_infinite_input() -> Result<()> {
    let c = Context::new();
    let x = c.symbol("x");
    let norm = c.func(Func::Abs, std::slice::from_ref(&x))?;
    let q = |p, e: &bela_core::Expr| c.q(p, std::slice::from_ref(e));
    for p in [Pred::NonNegative, Pred::Real, Pred::Finite] {
        let prop = q(p, &norm);
        assert_eq!(c.satask(&prop, &c.boolean(true), &[], true)?, None);
        assert_eq!(
            c.satask(&prop, &q(Pred::Finite, &x), &[], true)?,
            Some(true)
        );
        assert_eq!(
            c.satask(&prop, &q(Pred::Infinite, &x), &[], true)?,
            Some(false)
        );
    }
    let infinity = c.special(Special::Infinity);
    assert_eq!(
        c.func(Func::Abs, std::slice::from_ref(&infinity))?,
        infinity
    );
    assert_eq!(
        c.satask(
            &q(Pred::NonNegative, &infinity),
            &c.boolean(true),
            &[],
            true
        )?,
        Some(false)
    );
    Ok(())
}

#[test]
fn undefined_norm_subexpressions_do_not_become_ordered_lra_constants() -> Result<()> {
    let c = Context::new();
    let nan = c.special(Special::NaN);
    let norm = c.func_unevaluated(Func::Abs, &[nan])?;
    for p in [Pred::NonNegative, Pred::Real, Pred::Finite] {
        let q = c.q(p, std::slice::from_ref(&norm));
        assert_eq!(c.satask(&q, &c.boolean(true), &[], true)?, None);
        assert_eq!(c.ask(&q, &c.boolean(true), &[], &[])?, None);
    }
    Ok(())
}

#[test]
fn inverse_zero_power_needs_an_exponent_domain_qualification() -> Result<()> {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let q = |p, e: &bela_core::Expr| c.q(p, std::slice::from_ref(e));
    let power = c.pow(&x, &y)?;
    assert_eq!(
        c.satask(&q(Pred::Zero, &x), &q(Pred::Zero, &power), &[], true)?,
        None
    );
    let square = c.pow(&x, &c.integer(2))?;
    assert_eq!(
        c.satask(&q(Pred::Zero, &x), &q(Pred::Zero, &square), &[], true)?,
        Some(true)
    );
    let nonvanishing_domain = c.and_or(
        true,
        vec![
            q(Pred::Finite, &x),
            c.not(&q(Pred::Zero, &x))?,
            q(Pred::Finite, &y),
        ],
    )?;
    assert_eq!(
        c.satask(&q(Pred::Zero, &power), &nonvanishing_domain, &[], true)?,
        Some(false)
    );
    let two_power = c.pow(&c.integer(2), &x)?;
    let nonfinite = c.and_or(
        true,
        vec![q(Pred::NegativeInfinite, &x), q(Pred::Real, &two_power)],
    )?;
    assert_eq!(
        c.ask(&q(Pred::NonZero, &two_power), &nonfinite, &[], &[])?,
        None
    );
    Ok(())
}

#[test]
fn real_nonzero_powers_include_complex_bases_and_zero_exponents() -> Result<()> {
    let c = Context::new();
    let x = c.symbol("x");
    let i = c.special(Special::ImaginaryUnit);
    let power = c.pow(&i, &x)?;
    let q = |p, e: &bela_core::Expr| c.q(p, std::slice::from_ref(e));
    let ask = |e: &bela_core::Expr, a: &bela_core::Expr| c.ask(&q(Pred::NonZero, e), a, &[], &[]);
    assert_eq!(ask(&power, &q(Pred::Even, &x))?, Some(true));
    assert_eq!(ask(&power, &q(Pred::Odd, &x))?, Some(false));
    assert_eq!(ask(&power, &q(Pred::Zero, &x))?, Some(true));
    let self_power = c.pow(&x, &x)?;
    assert_eq!(ask(&self_power, &q(Pred::Zero, &x))?, Some(true));
    let y = c.symbol("y");
    assert_eq!(ask(&c.pow(&x, &y)?, &q(Pred::NonZero, &x))?, None);
    Ok(())
}

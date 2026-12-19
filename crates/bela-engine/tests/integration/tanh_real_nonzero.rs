//! Exact real-domain metadata must precede optional numeric sign probes.
use num_bigint::BigInt;
use bela_core::assume::{Fact, eval_handler, facts};
use bela_core::{Context, Func, Result, Special};

#[test]
fn huge_positive_exponential_does_not_need_numeric_evaluation() -> Result<()> {
    bela_engine::install_all();
    let c = Context::new();
    let huge = c.integer(BigInt::from(u64::MAX) + BigInt::from(2));
    let argument = c.func(Func::Exp, &[huge])?;
    let value = c.func(Func::Tanh, &[argument])?;
    assert_eq!(eval_handler(&value, Fact::Zero), Some(Some(false)));
    assert_eq!(facts(&value).zero(), Some(false));
    assert_eq!(c.simplify(&value, Default::default())?, value);
    Ok(())
}

#[test]
fn real_nonzero_metadata_is_shared_without_evaluating_the_function() -> Result<()> {
    let c = Context::new();
    for assumptions in [
        vec![(Fact::Positive, true)],
        vec![(Fact::Negative, true)],
        vec![(Fact::Real, true), (Fact::Zero, false)],
    ] {
        let x = c.symbol_with("x", &assumptions)?;
        let value = c.func(Func::Tanh, &[x.clone()])?;
        assert_eq!(eval_handler(&value, Fact::Zero), Some(Some(false)));
        // The inverse function's separate domain/protocol is not changed.
        let inverse = c.func(Func::Atanh, &[x])?;
        assert_eq!(eval_handler(&inverse, Fact::Zero), Some(None));
    }
    Ok(())
}

#[test]
fn imaginary_periodic_zeros_are_not_mistaken_for_real_nonzero_values() -> Result<()> {
    let c = Context::new();
    let imaginary_period = c.mul(vec![
        c.special(Special::ImaginaryUnit),
        c.special(Special::Pi),
    ])?;
    let held = c.func_unevaluated(Func::Tanh, std::slice::from_ref(&imaginary_period))?;
    assert_ne!(eval_handler(&held, Fact::Zero), Some(Some(false)));
    let value = c.func(Func::Tanh, &[imaginary_period])?;
    assert_eq!(facts(&value).zero(), Some(true));
    Ok(())
}

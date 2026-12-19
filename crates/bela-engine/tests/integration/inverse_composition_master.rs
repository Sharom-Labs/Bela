//! Root-level certificates for the reviewed inverse-function corrections.
use bela_core::assume::Fact;
use bela_core::{Context, EvalfOptions, Func, Result, Special};

#[test]
fn real_inverse_composition_does_not_require_a_number() -> Result<()> {
    bela_engine::install_all();
    let c = Context::new();
    for fact in [Fact::Real, Fact::Positive, Fact::Integer] {
        let x = c.symbol_with("coordinate", &[(fact, true)])?;
        let tanh = c.func(Func::Tanh, std::slice::from_ref(&x))?;
        assert_eq!(c.func(Func::Atanh, &[tanh])?, x);
    }
    let z = c.symbol("unknown");
    let tanh = c.func(Func::Tanh, std::slice::from_ref(&z))?;
    assert_ne!(c.func(Func::Atanh, &[tanh])?, z);
    Ok(())
}

#[test]
fn nondirectional_atan_cannot_become_an_interval_or_numeric_infinity() -> Result<()> {
    let c = Context::new();
    let zoo = c.special(Special::ComplexInfinity);
    let atan = c.func(Func::Atan, std::slice::from_ref(&zoo))?;
    assert_ne!(atan, zoo);
    assert_eq!(atan.to_string(), "atan(zoo)");
    for digits in [15, 50, 100] {
        assert_eq!(
            c.evalf(&atan, digits, &EvalfOptions::default())
                .expect("an unresolved symbolic atan must not raise a numerical error"),
            atan
        );
    }
    Ok(())
}

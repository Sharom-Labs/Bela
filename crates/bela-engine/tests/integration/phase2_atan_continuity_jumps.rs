//! Real-path jump certificates independent of the Python binding.
use bela_core::assume::Fact;
use bela_core::{Context, Error, Func, Result, Special};
use bela_integrals::prelude::*;

#[test]
fn even_and_odd_antiderivative_powers_have_different_constant_jumps() -> Result<()> {
    bela_engine::install_all();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)])?;
    let tan = c.func(Func::Tan, std::slice::from_ref(&x))?;
    let atan = c.func(Func::Atan, &[tan])?;
    let even = c.pow(&atan, &c.integer(2))?;
    assert_eq!(c.atan_tan_continuity(&even, &x)?, even);
    let odd = c.div(&c.pow(&atan, &c.integer(3))?, &c.integer(3))?;
    let pi = c.special(Special::Pi);
    let phi = c.div(&c.add(vec![x.clone(), c.div(&pi, &c.integer(2))?])?, &pi)?;
    let jump = c.div(&c.pow(&pi, &c.integer(3))?, &c.integer(12))?;
    let expected = c.add(vec![
        odd.clone(),
        c.mul(vec![jump, c.func(Func::Floor, &[phi])?])?,
    ])?;
    assert_eq!(c.atan_tan_continuity(&odd, &x)?, expected);
    let variable_coefficient = c.mul(vec![x.clone(), atan])?;
    assert_eq!(
        c.atan_tan_continuity(&variable_coefficient, &x)?,
        variable_coefficient
    );
    Ok(())
}

#[test]
fn shared_tangent_poles_are_corrected_only_once() -> Result<()> {
    bela_engine::install_all();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)])?;
    let three_x = c.mul(vec![c.integer(3), x.clone()])?;
    let arg = c.add(vec![
        c.func(Func::Tan, std::slice::from_ref(&x))?,
        c.func(Func::Tan, std::slice::from_ref(&three_x))?,
    ])?;
    let anti = c.func(Func::Atan, &[arg])?;
    let pi = c.special(Special::Pi);
    let phi = c.div(&c.add(vec![three_x, c.div(&pi, &c.integer(2))?])?, &pi)?;
    let expected = c.add(vec![
        anti.clone(),
        c.mul(vec![pi, c.func(Func::Floor, &[phi])?])?,
    ])?;
    assert_eq!(c.atan_tan_continuity(&anti, &x)?, expected);
    Ok(())
}

#[test]
fn unknown_complex_variables_and_foreign_contexts_are_not_reinterpreted() -> Result<()> {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let anti = c.func(Func::Atan, &[c.func(Func::Tan, std::slice::from_ref(&x))?])?;
    assert_eq!(c.atan_tan_continuity(&anti, &x)?, anti);
    let other = Context::new();
    assert_eq!(
        c.atan_tan_continuity(&other.symbol("foreign"), &x),
        Err(Error::ContextMismatch)
    );
    assert_eq!(
        c.atan_tan_continuity(&anti, &other.symbol("foreign")),
        Err(Error::ContextMismatch)
    );
    Ok(())
}

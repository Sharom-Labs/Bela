use super::*;
use crate::assume::Fact;

#[test]
fn crossing_branches_are_directional_not_boundary_samples() -> Result<()> {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)])?;
    let minus_x = c.neg(&x)?;
    let expression = c.func(Func::Min, &[x.clone(), minus_x.clone()])?;
    assert_eq!(c.localize_minmax(&expression, &x, None, &c.one())?, minus_x);
    assert_eq!(c.localize_minmax(&expression, &x, None, &c.int(-1))?, x);
    Ok(())
}

#[test]
fn a_real_leading_coefficient_does_not_make_complex_arguments_orderable() -> Result<()> {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let imaginary = c.imaginary_unit();
    let a = c.add([imaginary.clone(), x.clone()])?;
    let b = c.sub(&imaginary, &x)?;
    let expression = c.func(Func::Min, &[a, b])?;
    assert_eq!(
        c.localize_minmax(&expression, &x, None, &c.one())?,
        expression
    );
    Ok(())
}

#[test]
fn cached_pointwise_proofs_cannot_escape_into_an_integral() -> Result<()> {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let t = c.symbol_with("t", &[(Fact::Positive, true)])?;
    let expression = c.func(Func::Min, &[t.clone(), x.clone()])?;
    // For each FIXED t>0 the germ is x, but integrating over 0<t<1
    // gives x-x^2/2 for x>0 small: this proof is NOT uniform in t.
    assert_eq!(c.localize_minmax(&expression, &x, None, &c.one())?, x);
    assert_eq!(
        c.asymptotic_as_leading_term(&expression, std::slice::from_ref(&x), None, &c.one())?,
        x
    );
    let limit = c.make_tuple_arg(&[t, c.zero(), c.one()])?;
    let integral = c.integral_(&expression, vec![limit])?;
    let scope = BinderScope::enter(&integral).expect("a real integral creates a binder scope");
    assert_eq!(
        c.localize_minmax(&expression, &x, None, &c.one())?,
        expression
    );
    assert_eq!(
        c.asymptotic_as_leading_term(&expression, std::slice::from_ref(&x), None, &c.one())?,
        expression
    );
    drop(scope);
    assert_eq!(c.localize_minmax(&expression, &x, None, &c.one())?, x);
    Ok(())
}

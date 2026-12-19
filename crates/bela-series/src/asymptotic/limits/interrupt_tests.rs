use super::*;

#[test]
fn a_limit_reports_exhausted_cooperative_fuel() {
    crate::test_support::install_subsystems();
    let c = Context::global();
    let x = c.symbol("limit_work_x");
    let expr = c.func(Func::Exp, std::slice::from_ref(&x)).unwrap();
    let (result, exhausted) =
        bela_core::interrupt::with_work_limit(0, || c.asymptotic_limit(&expr, &x, &c.oo(), "-"));
    assert!(exhausted);
    assert!(matches!(result, Err(Error::Unsupported(s)) if s.contains("work budget")));
}

//! No runtime registration is required for the polynomial FPS branch.
use bela_core::Context;
use bela_series::prelude::FormalContext as _;
use bela_series::prelude::FormalTermsContext as _;
#[allow(unused_imports)]
use bela_series::prelude::*;

#[test]
fn polynomial_coeff_head_is_available_in_a_fresh_engine() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let f = c.pow(&x, &c.integer(2)).unwrap();
    let (ak, _, _) = c
        .compute_fps(&f, &x, &c.zero(), 1, true, 4, true, false)
        .unwrap()
        .unwrap();
    assert!(ak.to_string().contains("Coeff"));
    let s = c
        .fps(&f, Some(&x), &c.zero(), &c.one(), true, 4, true, false)
        .unwrap();
    assert_eq!(c.fps_polynomial(&s, 4).unwrap(), f);
}

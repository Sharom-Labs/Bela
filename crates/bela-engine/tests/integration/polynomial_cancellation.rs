use bela_core::Context;
use bela_polytools::{
    options::PolyOpts,
    poly::{
        cancellation::{CancelPairResult, PolyCancellationContext},
        holes::cancel,
    },
};
#[test]
fn cancel_pair_result_preserves_polynomial_error_tuple_fallback() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let inverse = c.pow_(&x, &c.int(-1));
    let result = c
        .cancel_pair_result(&inverse, &c.zero(), &PolyOpts::with_gens(&[x]))
        .unwrap();
    assert_eq!(
        result,
        CancelPairResult::Fallback(c.tuple(&[inverse, c.zero()]).unwrap())
    );
}

#[test]
fn cancellation_preserves_only_poles_missing_from_the_result() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let numerator = c.sub_(&c.pow_(&x, &c.int(2)), &c.one());
    let pole = c.sub_(&x, &c.one());
    let linear = c.add_(vec![x, c.one()]);
    let original = c.py_div(&numerator, &pole).unwrap();
    assert_eq!(
        cancel(&c, &original).unwrap(),
        (linear.clone(), vec![pole.clone()])
    );
    let repeated = c.py_div(&numerator, &c.pow_(&pole, &c.int(2))).unwrap();
    assert_eq!(
        cancel(&c, &repeated).unwrap(),
        (c.py_div(&linear, &pole).unwrap(), vec![])
    );
}

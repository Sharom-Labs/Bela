use super::*;

#[test]
fn bounded_complex_adapts_to_large_components() {
    let ctx = Context::new();
    super::install();
    let c = Evaluator(&ctx);
    let scale = c.pow_(&c.int(2), &c.int(80));
    let root = c.pow_(&c.int(2), &c.rational(1, 2).unwrap());
    let value = c.mul_(vec![scale, root]);
    for e in [value.clone(), c.mul_(vec![c.imaginary_unit(), value])] {
        let (re, im) = c.evalf_complex_bounded(&e, 12).unwrap();
        let (ref_re, ref_im) = c.evalf_complex(&e, 200).unwrap();
        let tolerance = mp::from_rational(&1.into(), &(1u64 << 12).into(), 200, RND).unwrap();
        for (v, reference) in [(re, ref_re), (im, ref_im)] {
            let error = mp::mpf_abs(&mp::mpf_sub(&v, &reference, 200, RND), 200, RND);
            assert!(mp::mpf_lt(&error, &tolerance));
        }
    }
}

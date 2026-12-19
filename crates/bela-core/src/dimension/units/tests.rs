use super::*;

fn metre(cx: &Context) -> Expr {
    let d = Dimension::new(
        DimensionSystem::Si,
        [1, 0, 0, 0, 0, 0, 0]
            .map(|i| BigRational::from_integer(i.into()))
            .into(),
    )
    .unwrap();
    cx.native_si_unit("m", &d)
}

#[test]
fn arithmetic_checks_dimensions_before_cancelling_or_evaluating() {
    let cx = Context::new();
    let m = metre(&cx);
    let two = cx.integer(2);
    let area = cx.pow(&m, &two).unwrap();
    assert_eq!(
        dimension(&cx.pow_unevaluated(&area, &cx.half()).unwrap()).unwrap(),
        dimension(&m).unwrap()
    );
    assert!(cx.add([m.clone(), area]).is_err());
    assert!(cx.add([m.clone(), two.clone()]).is_err());
    assert!(cx.add_unevaluated(vec![m.clone(), two.clone()]).is_err());
    assert!(cx.pow(&two, &m).is_err());
    assert!(cx.func(crate::Func::Exp, &[m.clone()]).is_err());
    let ratio = cx.div(&m, &m).unwrap();
    assert_eq!(ratio, cx.integer(1));
    let zero_length = cx.sub(&m, &m).unwrap();
    assert_eq!(dimension(&zero_length).unwrap(), dimension(&m).unwrap());
    assert!(cx.add([zero_length, two]).is_err());
}

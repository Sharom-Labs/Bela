use super::*;
#[test]
fn native_state_and_mathematical_branches() {
    bela_engine::install_all();
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    let owner =
        base::construct(&c, &Value::ClassIdentity(CLASS.identity()), vec![], vec![]).unwrap();
    let a = ae::elements::array_symbol(
        c.core,
        &c.core.symbol("A"),
        vec![c.core.integer(2), c.core.integer(2)],
    )
    .unwrap();
    let b = ae::elements::array_symbol(
        c.core,
        &c.core.symbol("B"),
        vec![c.core.integer(2), c.core.integer(2)],
    )
    .unwrap();
    let product = ae::product::new(c.core, vec![a.clone(), b.clone()], false).unwrap();
    let contraction = ae::contraction::new(c.core, &product, vec![vec![1, 2]], false).unwrap();
    let diagonal = ae::diagonal::new(c.core, &a, vec![vec![0, 1]], false, false).unwrap();
    let i = c.core.symbol("i");
    let j = c.core.symbol("j");
    let permuted = ae::permute::new(c.core, &a, &[1, 0], false).unwrap();
    let added = ae::add::new(c.core, vec![a.clone(), b.clone()], false).unwrap();
    let reshaped = ae::elements::reshape(c.core, &a, vec![c.core.integer(4)]).unwrap();
    let function = c
        .core
        .lambda_new(&i, &c.core.mul(vec![c.core.integer(2), i.clone()]).unwrap())
        .unwrap();
    let elementwise = ae::elements::apply_func(c.core, &function, &a).unwrap();
    let zero =
        ae::elements::zero_array(c.core, vec![c.core.integer(2), c.core.integer(2)]).unwrap();
    let one = ae::elements::one_array(c.core, vec![c.core.integer(2), c.core.integer(2)]).unwrap();
    for (expr, indices) in [
        (a.clone(), vec![i.clone(), j.clone()]),
        (product, vec![i.clone(), j.clone(), i.clone(), j.clone()]),
        (contraction, vec![i.clone(), j.clone()]),
        (diagonal, vec![i.clone()]),
        (permuted, vec![i.clone(), j.clone()]),
        (added, vec![i.clone(), j.clone()]),
        (reshaped, vec![i.clone()]),
        (elementwise, vec![i.clone(), j.clone()]),
        (zero, vec![i.clone(), j.clone()]),
        (one, vec![i.clone(), j.clone()]),
    ] {
        let expected = ae::to_indexed::convert_array_to_indexed(&expr, indices.clone()).unwrap();
        let indices = list(&c, indices.into_iter().map(Value::Expr).collect()).unwrap();
        let actual =
            convert(&c, &owner, &Value::Expr(expr.clone()), &indices).unwrap_or_else(|e| {
                panic!(
                    "{expr}: {e:?}; mro {:?}",
                    crate::object::value::mro(&Value::Expr(expr.clone()))
                )
            });
        assert_eq!(c.host.to_str(&actual).unwrap(), expected.to_string());
    }
    let permutation = Value::Expr(ae::perm::node(c.core, &[1, 2, 0]).unwrap());
    let values = list(&c, vec![Value::int(7), Value::int(8)]).unwrap();
    assert_eq!(
        c.host
            .to_str(&permutation_impl(&c, &permutation, &values).unwrap())
            .unwrap(),
        "[None, 7, 8]"
    );
    assert!(
        c.host
            .eq(
                &attr::get(&c, &owner, "count_dummies").unwrap(),
                &Value::int(1)
            )
            .unwrap()
    );
}

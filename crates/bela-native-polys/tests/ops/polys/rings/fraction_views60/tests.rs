use super::super::{element_state, parents};
use super::*;
use crate::{NativeHost, Op, bind};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    fields::SFrac,
    rings::{PolyRing, SPoly},
};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn run(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Value {
    op.run(c, &bind(op, values, Vec::<(String, Value)>::new()).unwrap())
        .unwrap()
}

#[test]
fn retained_native_parts_preserve_aliases_and_unreduced_coefficients() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let parent = parents::state(ring.clone(), true);
    let polynomial = SPoly::from_terms(&ring, vec![(vec![1], Coef::Int(2.into()))]);
    let storage = element_state::storage(
        Dom::Frac(ring),
        Coef::Frac(Arc::new(SFrac::raw(polynomial.clone(), polynomial))),
    );
    let owner = element_state::value(&storage, &parent.object()).unwrap();
    let get = |name| {
        run(
            &c,
            &element_state::FRAC_GET,
            vec![owner.clone(), Value::str(name)],
        )
    };
    let result = run(&c, &FRACELEMENT_DUNDER_GETNEWARGS, vec![owner.clone()]);
    let Value::Tuple(parts) = result else {
        panic!("constructor arguments")
    };
    for (part, name) in parts.iter().zip(["field", "numer", "denom"]) {
        assert!(c.host.same_object(part, &get(name)));
    }
    let (numer, _) = element_state::fraction_parts(&storage).unwrap().unwrap();
    element_state::poly_set(&numer, vec![1.into()], Coef::Int(7.into())).unwrap();
    assert_eq!(c.host.format_object(&parts[1]).unwrap(), "7*x");
    assert_eq!(c.host.format_object(&parts[2]).unwrap(), "2*x");
    let key = run(&c, &FRACELEMENT_SORT_KEY, vec![owner]);
    assert_eq!(
        c.host.format_object(&key).unwrap(),
        "((1, [((1,), 2)]), (1, [((1,), 7)]))"
    );
}

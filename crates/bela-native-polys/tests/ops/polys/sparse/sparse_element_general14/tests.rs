use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{base, dict},
};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[test]
fn polynomial_state_is_an_ordinary_dict_subclass() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring =
        bela_polys::rings::PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let this = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    let entries = Value::Dict(vec![(Value::Tuple(vec![Value::int(1)]), Value::int(3))]);
    let args = crate::bind(
        &POLYELEMENT_DUNDER_INIT,
        vec![this.clone(), Value::Ring(ring.clone(), false), entries],
        Vec::<(String, Value)>::new(),
    )
    .unwrap();
    POLYELEMENT_DUNDER_INIT.run(&c, &args).unwrap();
    let (_, Coef::Poly(first)) = snapshot(&c, &this).unwrap().unwrap() else {
        panic!("sparse snapshot")
    };
    assert_eq!(first.terms.get(&vec![1]), Some(&Coef::Int(3.into())));
    // Use dict.__setitem__, not a per-class mutation/storage operation.
    base::call_on_class(
        &c,
        base::Base::Named("builtins", "dict"),
        "__setitem__",
        vec![
            this.clone(),
            Value::Tuple(vec![Value::int(1)]),
            Value::int(5),
        ],
        vec![],
    )
    .unwrap();
    let (_, Coef::Poly(second)) = snapshot(&c, &this).unwrap().unwrap() else {
        panic!("sparse snapshot")
    };
    assert_eq!(second.terms.get(&vec![1]), Some(&Coef::Int(5.into())));
    assert_eq!(first.terms.get(&vec![1]), Some(&Coef::Int(3.into())));
    let Coef::Poly(converted) = crate::elements::convert(&c, &this, &Dom::Poly(ring)).unwrap()
    else {
        panic!("general owner is a mathematical kernel input")
    };
    assert_eq!(converted.terms.get(&vec![1]), Some(&Coef::Int(5.into())));
    attr::set(&c, &this, "caller_field", Value::int(17)).unwrap();
    let fields = attr::get(&c, &this, "__dict__").unwrap();
    let fields = dict::of(&fields).unwrap();
    assert!(dict::contains(&c, &fields, &Value::str("ring")).unwrap());
    assert!(dict::contains(&c, &fields, &Value::str("caller_field")).unwrap());
    assert_eq!(dict::len(&c, &fields).unwrap(), 2);
}

use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    NativeHost,
    object::{class, dict, list},
};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;
fn initialize_with(
    c: &Ctx<'_>,
    this: &Value,
    field: Value,
    numer: Value,
    denom: Value,
) -> Result<Value> {
    let a = crate::bind(
        &FRACELEMENT_DUNDER_INIT,
        vec![this.clone(), field, numer, denom],
        Vec::<(String, Value)>::new(),
    )?;
    FRACELEMENT_DUNDER_INIT.run(c, &a)
}
fn namespace(c: &Ctx<'_>) -> Value {
    let spec = class::spec("sympy.ntheory.factor_.FactorCache").unwrap();
    crate::class_identity::Identity::construct(&spec.identity(), c, &[], &[]).unwrap()
}
#[test]
fn constructor_preserves_field_aliases_and_default_denominator_lookup() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let field = namespace(&c);
    let ring = namespace(&c);
    // The implicit denominator isn't truth-tested: Source stores ring.one
    // even if a caller replaces it with an otherwise false object.
    let one = Value::Shared(list::new(vec![]).object());
    attr::set(&c, &ring, "one", one.clone()).unwrap();
    attr::set(&c, &field, "ring", ring).unwrap();
    let this = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    let numer = Value::Shared(list::new(vec![Value::int(3)]).object());
    initialize_with(&c, &this, field.clone(), numer.clone(), Value::None).unwrap();
    let same = |a: Value, b: &Value| matches!((a,b),(Value::Shared(a),Value::Shared(b)) if a.is(b));
    assert!(same(attr::get(&c, &this, "field").unwrap(), &field));
    assert!(same(attr::get(&c, &this, "numer").unwrap(), &numer));
    assert!(same(attr::get(&c, &this, "denom").unwrap(), &one));
    assert!(initialize_with(&c, &this, Value::None, Value::int(5), Value::int(0)).is_err());
    assert!(same(attr::get(&c, &this, "numer").unwrap(), &numer));
    let fields = attr::get(&c, &this, "__dict__").unwrap();
    assert_eq!(dict::len(&c, &dict::of(&fields).unwrap()).unwrap(), 3);
}
#[test]
fn raw_fraction_snapshot_preserves_uncancelled_components() {
    use bela_polys::rings::{PolyRing, SPoly};
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let p = SPoly::from_terms(&ring, [(vec![1], Coef::Int(2.into()))]);
    let value = Value::element(&Dom::Poly(ring.clone()), Coef::Poly(Arc::new(p)));
    let this = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    initialize_with(&c, &this, Value::Ring(ring, true), value.clone(), value).unwrap();
    let (_, Coef::Frac(snapshot)) = snapshot(&c, &this).unwrap().unwrap() else {
        panic!("fraction snapshot")
    };
    assert_eq!(snapshot.numer, snapshot.denom);
    assert_eq!(
        snapshot.numer.terms.get(&vec![1]),
        Some(&Coef::Int(2.into()))
    );
}

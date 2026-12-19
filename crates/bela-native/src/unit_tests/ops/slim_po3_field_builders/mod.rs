//! FracField source builders, linked with the complete facade table.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, instance, slot};
use crate::{Ctx, NativeHost, Op, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Context;
use bela_native_polys::ops::slim_po3_field_builders as builders;
use bela_polys::domain::Dom;

fn run(c: &Ctx<'_>, op: &'static Op, args: Vec<Value>) -> crate::Result<Value> {
    op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
}
fn field(c: &Ctx<'_>, domain: Dom) -> Value {
    base::construct(
        c,
        &Value::ClassIdentity(crate::ops::polys::field_general14::CLASS.identity()),
        vec![Value::str("x"), Value::Domain(domain)],
        vec![],
    )
    .unwrap()
}
#[test]
fn new_cancels_into_source_records_with_the_original_field() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = field(&c, Dom::QQ);
    let ring = attr::get(&c, &parent, "ring").unwrap();
    let x = slot::get_item(&c, &attr::get(&c, &ring, "gens").unwrap(), &Value::int(0)).unwrap();
    let value = run(&c, &builders::NEW, vec![parent.clone(), x.clone(), x]).unwrap();
    assert!(instance::of(&value).is_some());
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &value, "field").unwrap())
    );
    for name in ["numer", "denom"] {
        let poly = attr::get(&c, &value, name).unwrap();
        assert!(instance::of(&poly).is_some());
        assert!(
            crate::ops::polys::sparse_element_general14::machine_polynomial(&c, &poly)
                .unwrap()
                .is_one()
        );
        assert!(
            c.host
                .same_object(&ring, &attr::get(&c, &poly, "ring").unwrap())
        );
    }
}
#[test]
fn ground_new_uses_the_associated_field_without_changing_the_parent() {
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = field(&c, Dom::ZZ);
    let half = Value::element(
        &Dom::QQ,
        bela_polys::domain::Coef::Rat(num_rational::BigRational::new(1.into(), 2.into())),
    );
    let value = run(&c, &builders::GROUND_NEW, vec![parent.clone(), half]).unwrap();
    assert!(instance::of(&value).is_some());
    assert!(
        c.host
            .same_object(&parent, &attr::get(&c, &value, "field").unwrap())
    );
    let denominator = attr::get(&c, &value, "denom").unwrap();
    let denominator =
        crate::ops::polys::sparse_element_general14::machine_polynomial(&c, &denominator).unwrap();
    assert_eq!(
        *denominator,
        bela_polys::rings::SPoly::ground(&denominator.ring, Dom::ZZ.from_int(2))
    );
}
#[test]
fn ground_new_captures_new_before_the_ground_conversion_callback() {
    use crate::object::callable;
    use crate::op::{Ty, pos};
    static OLD: Op = Op::function(
        "po3_old_new",
        "test.old_new",
        &[pos("env", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |_, _| Ok(Value::str("old")),
    );
    static REPLACED: Op = Op::function(
        "po3_replaced_new",
        "test.replaced_new",
        &[pos("env", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |_, _| Ok(Value::str("replacement")),
    );
    static CONVERT: Op = Op::function(
        "po3_ground_convert",
        "test.ground_convert",
        &[pos("env", Ty::Any), pos("value", Ty::Any)],
        Ty::Any,
        |c, a| {
            let parent = slot::get_item(c, &a.value(0), &Value::int(0))?;
            let replacement = slot::get_item(c, &a.value(0), &Value::int(1))?;
            attr::set(c, &parent, "new", replacement)?;
            Ok(a.value(1))
        },
    );
    let function = |op: &'static Op, captures| {
        callable::function(callable::Function {
            op,
            captures,
            capture_names: &[],
            defaults: vec![],
            name: "test",
            qualname: "test",
            module: "test",
        })
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let parent = field(&c, Dom::QQ);
    attr::set(&c, &parent, "new", function(&OLD, Value::None)).unwrap();
    let replacement = function(&REPLACED, Value::None);
    let converter = function(
        &CONVERT,
        Value::Tuple(vec![parent.clone(), replacement.clone()]),
    );
    let ring = attr::get(&c, &parent, "ring").unwrap();
    attr::set(&c, &ring, "ground_new", converter).unwrap();
    let result = run(
        &c,
        &builders::GROUND_NEW,
        vec![parent.clone(), Value::int(2)],
    )
    .unwrap();
    assert!(matches!(result, Value::Str(ref s) if &**s == "old"));
    assert!(
        c.host
            .same_object(&replacement, &attr::get(&c, &parent, "new").unwrap())
    );
    // Break the deliberately reentrant ring -> function -> field cycle.
    attr::del(&c, &ring, "ground_new").unwrap();
}

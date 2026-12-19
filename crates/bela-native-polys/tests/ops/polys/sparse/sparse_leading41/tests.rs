use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{class::ClassSpec, dict, instance};
use crate::{NativeHost, bind};
use bela_core::Context;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

static EXPONENT: Op = Op::method(
    "SourceLeadingProbe.leading_expv",
    "source_probe.SourceLeadingProbe.leading_expv",
    "SourceLeadingProbe",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::get(c, &a.value(0), "exponent"),
)
.borrow_objects();
static COEFFICIENT: Op = Op::method(
    "SourceLeadingProbe.__getitem__",
    "source_probe.SourceLeadingProbe.__getitem__",
    "SourceLeadingProbe",
    &[pos("self", Ty::Any), pos("key", Ty::Any)],
    Ty::Any,
    |c, a| attr::get(c, &a.value(0), "coefficient"),
)
.borrow_objects();
static PROBE: ClassSpec = ClassSpec {
    key: "source_probe.SourceLeadingProbe",
    name: "SourceLeadingProbe",
    module: "source_probe",
    properties: &[],
    methods: &[&EXPONENT, &COEFFICIENT],
};

fn namespace() -> Value {
    Value::Shared(instance::new(&PROBE, PROBE.identity()).object())
}

#[test]
fn numeric_inputs_publish_mutable_general_outputs() {
    use std::sync::Arc;
    use bela_polys::{
        domain::{Coef, Dom},
        rings::{PolyRing, SPoly},
    };
    let c = Ctx::new(Context::global(), &NativeHost);
    let ring = PolyRing::new(vec![c.core.expr_gen(&c.core.symbol("x"))], Dom::ZZ);
    let domain = Dom::Poly(ring.clone());
    let polynomial = SPoly::from_terms(&ring, vec![(vec![2], Coef::Int(3.into()))]);
    let value = Value::element(&domain, Coef::Poly(Arc::new(polynomial)));
    for (op, expected) in [
        (&POLYELEMENT_LEADING_MONOM, 1),
        (&POLYELEMENT_LEADING_TERM, 3),
    ] {
        let args = bind(op, vec![value.clone()], Vec::<(String, Value)>::new()).unwrap();
        let result = op.run(&c, &args).unwrap();
        assert!(instance::of(&result).is_some());
        let coefficient = slot::get_item(&c, &result, &Value::Tuple(vec![Value::int(2)])).unwrap();
        assert_eq!(
            c.host.format_object(&coefficient).unwrap(),
            expected.to_string()
        );
    }
}

#[test]
fn leading_methods_preserve_general_output_and_truth_vs_identity() {
    let c = Ctx::new(Context::global(), &NativeHost);
    for exponent in [
        Value::None,
        Value::Tuple(vec![]),
        Value::Tuple(vec![Value::int(2)]),
    ] {
        for (op, monomial) in [
            (&POLYELEMENT_LEADING_MONOM, true),
            (&POLYELEMENT_LEADING_TERM, false),
        ] {
            let output = Value::Shared(dict::new(dict::Flavor::Dict).object());
            let domain = namespace();
            attr::set(&c, &domain, "one", Value::int(1)).unwrap();
            let ring = namespace();
            attr::set(&c, &ring, "domain", domain).unwrap();
            attr::set(&c, &ring, "zero", output.clone()).unwrap();
            let owner = namespace();
            attr::set(&c, &owner, "ring", ring).unwrap();
            attr::set(&c, &owner, "exponent", exponent.clone()).unwrap();
            attr::set(&c, &owner, "coefficient", Value::int(3)).unwrap();
            let args = bind(op, vec![owner], Vec::<(String, Value)>::new()).unwrap();
            let result = op.run(&c, &args).unwrap();
            assert!(c.host.same_object(&result, &output));
            let populated = if monomial {
                c.truthy(&exponent).unwrap()
            } else {
                !exponent.is_none()
            };
            assert_eq!(slot::len(&c, &result).unwrap(), usize::from(populated));
            if populated {
                assert!(crate::native_eq(
                    &slot::get_item(&c, &result, &exponent).unwrap(),
                    &Value::int(if monomial { 1 } else { 3 }),
                ));
            }
        }
    }
}

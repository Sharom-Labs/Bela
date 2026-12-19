use super::*;
use crate::{
    NativeHost,
    object::{callable, instance},
};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn empty() -> Value {
    let class = &crate::ops::polys::agca_hom_object27::BASE_CLASS;
    Value::Shared(instance::new(class, class.identity()).object())
}
static CALLBACK: Op = Op::function(
    "sparse_delegate_probe",
    "sympy_bela._probes.sparse_delegate_probe",
    &[
        pos("captures", Ty::Any),
        pos("f", Ty::Any),
        opt("all", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let Value::Tuple(values) = a.value(0) else {
            unreachable!()
        };
        assert!(c.host.same_object(&values[0], &a.value(1)));
        if let Some(second) = a.given(2) {
            assert!(c.host.same_object(&values[1], &second));
        }
        Ok(values[2].clone())
    },
);
#[test]
fn all_delegators_use_general_fields_and_keep_exact_arguments_and_results() {
    let c = Ctx::new(bela_core::Context::global(), &NativeHost);
    let owner = empty();
    let ring = empty();
    let second = empty();
    let token = empty();
    attr::set(&c, &owner, "ring", ring.clone()).unwrap();
    attr::set(&c, &ring, "is_univariate", Value::Bool(true)).unwrap();
    let callback = callable::function(callable::Function {
        op: &CALLBACK,
        captures: Value::Tuple(vec![owner.clone(), second.clone(), token.clone()]),
        capture_names: &["owner", "second", "token"],
        defaults: vec![],
        name: "probe",
        qualname: "probe",
        module: "sympy_bela._probes",
    });
    let cases = [
        (&POLYELEMENT_HALF_GCDEX, "dmp_half_gcdex", true),
        (&POLYELEMENT_GCDEX, "dmp_gcdex", true),
        (&POLYELEMENT_RESULTANT, "dmp_resultant", true),
        (&POLYELEMENT_DISCRIMINANT, "dmp_discriminant", false),
        (&POLYELEMENT_DECOMPOSE, "dup_decompose", false),
        (&POLYELEMENT_SHIFT, "dup_shift", true),
        (&POLYELEMENT_SHIFT_LIST, "dmp_shift", true),
        (&POLYELEMENT_STURM, "dup_sturm", false),
        (&POLYELEMENT_GFF_LIST, "dmp_gff_list", false),
        (&POLYELEMENT_NORM, "dmp_norm", false),
        (&POLYELEMENT_SQF_NORM, "dmp_sqf_norm", false),
        (&POLYELEMENT_SQF_PART, "dmp_sqf_part", false),
        (&POLYELEMENT_SQF_LIST, "dmp_sqf_list", true),
        (&POLYELEMENT_FACTOR_LIST, "dmp_factor_list", false),
    ];
    for (op, name, two) in cases {
        attr::set(&c, &ring, name, callback.clone()).unwrap();
        let args = if two {
            vec![owner.clone(), second.clone()]
        } else {
            vec![owner.clone()]
        };
        let result = op
            .run(
                &c,
                &crate::bind(op, args, Vec::<(String, Value)>::new()).unwrap(),
            )
            .unwrap();
        assert!(c.host.same_object(&result, &token));
    }
}

use super::*;
use crate::object::{class::ClassSpec, instance};

static CDF: Op = Op::method(
    "_FiniteCdfProbe.compute_cdf",
    "sympy_bela._runtime.finite_cdf_probe",
    "_FiniteCdfProbe",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| attr::get(c, &a.value(0), "cdf"),
);
static PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._runtime._FiniteCdfProbe",
    name: "_FiniteCdfProbe",
    module: "sympy_bela._runtime",
    properties: &[],
    methods: &[&CDF],
};

#[test]
fn native_sort_is_stable_and_keeps_exact_probabilities() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let receiver = Value::Shared(instance::new(&PROBE, PROBE.identity()).object());
    let half = Value::Expr(core.rational(1, 2).unwrap());
    let quarter = Value::Expr(core.rational(1, 4).unwrap());
    attr::set(
        &c,
        &receiver,
        "cdf",
        Value::Dict(vec![
            (Value::str("first"), half.clone()),
            (Value::str("lower"), quarter),
            (Value::str("tie"), half),
        ]),
    )
    .unwrap();
    let a = crate::bind(
        &FINITEPSPACE_SORTED_CDF,
        vec![receiver, Value::None],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    let result = sorted_cdf(&c, &a).unwrap();
    assert_eq!(
        result.py_repr().unwrap(),
        "[('lower', 1/4), ('first', 1/2), ('tie', 1/2)]"
    );
}

static PARTIAL_LT: Op = Op::method(
    "_CdfPartialKey.__lt__",
    "sympy_bela._runtime._CdfPartialKey.__lt__",
    "_CdfPartialKey",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        let left = attr::get(c, &a.value(0), "group")?;
        let right = attr::get(c, &a.value(1), "group")?;
        if !c.host.eq(&left, &right)? {
            return Ok(Value::Bool(false));
        }
        let left = attr::get(c, &a.value(0), "position")?;
        let right = attr::get(c, &a.value(1), "position")?;
        Ok(Value::Bool(c.host.compare("<", &left, &right)?))
    },
)
.borrow_objects();
static PARTIAL: ClassSpec = ClassSpec {
    key: "sympy_bela._runtime._CdfPartialKey",
    name: "_CdfPartialKey",
    module: "sympy_bela._runtime",
    properties: &[],
    methods: &[&PARTIAL_LT],
};

#[test]
fn native_sort_matches_cpython_for_incomparable_keys() {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let mut keys = Vec::new();
    for (group, position) in [(0, 2), (0, 1), (1, 1), (0, 0)] {
        let key = Value::Shared(instance::new(&PARTIAL, PARTIAL.identity()).object());
        attr::set(&c, &key, "group", Value::int(group)).unwrap();
        attr::set(&c, &key, "position", Value::int(position)).unwrap();
        keys.push(key);
    }
    let receiver = Value::Shared(instance::new(&PROBE, PROBE.identity()).object());
    attr::set(
        &c,
        &receiver,
        "cdf",
        Value::Dict(
            keys.iter()
                .enumerate()
                .map(|(i, key)| (Value::int(i as i64), key.clone()))
                .collect(),
        ),
    )
    .unwrap();
    let args = crate::bind(
        &FINITEPSPACE_SORTED_CDF,
        vec![receiver, Value::None],
        std::iter::empty::<(&str, Value)>(),
    )
    .unwrap();
    let result = sorted_cdf(&c, &args).unwrap();
    let mut labels = Vec::new();
    for row in crate::object::iter::items(&c, &result).unwrap() {
        labels.push(slot::get_item(&c, &row, &Value::int(0)).unwrap());
        let label = c
            .host
            .index_integer(labels.last().unwrap())
            .unwrap()
            .to_i64()
            .unwrap();
        let key = slot::get_item(&c, &row, &Value::int(1)).unwrap();
        assert!(c.host.same_object(&key, &keys[label as usize]));
    }
    // CPython's run detection and binary insertion differ from the old
    // adjacent insertion loop: that loop returned [1, 0, 2, 3].
    assert_eq!(Value::List(labels).py_repr().unwrap(), "[1, 2, 3, 0]");
}

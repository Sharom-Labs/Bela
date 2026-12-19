//! Portable fact-rule compilation and inference. All mutable mathematical state
//! is engine owned; the private payload contains no runtime references.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, Property, Shape},
    dict, instance, iter, slot,
};
use crate::op::{Ty, pos, varargs};
use crate::shared::Shared;
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use num_traits::ToPrimitive;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use bela_assumptions::old_facts::{self as f, Logic, Pair};
use bela_core::Error;

pub enum Data {
    Rules(Arc<f::FactRules>),
    Prover(f::Prover),
}
pub static DATA_PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "slim_co2_facts_data",
    ..crate::protocols::Protocols::EMPTY
};
fn payload(value: Data) -> Value {
    Value::Shared(Shared::with_protocols("CoreFactsData", &DATA_PROTOCOLS, value).object())
}
fn data(c: &Ctx<'_>, value: &Value) -> Result<Shared<Data>> {
    let value = attr::get(c, value, "_native_rules")?;
    match value {
        Value::Shared(s) => s
            .typed::<Data>()
            .ok_or_else(|| Error::Type("invalid fact-rule state".into()).into()),
        _ => Err(Error::Type("invalid fact-rule state".into()).into()),
    }
}
/// Immutable compiled-table projection for a retained frontend carrier. This
/// does not register that carrier as a native class or replace its descriptors.
pub fn exported_rules(object: &crate::shared::SharedObject) -> Result<Option<Arc<f::FactRules>>> {
    let value = Value::Shared(object.clone());
    let Some(state) = instance::of(&value) else {
        return Ok(None);
    };
    if instance::spec(&state)?.key != RULES.key {
        return Ok(None);
    }
    let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    rules(&c, &value).map(Some)
}
fn rules(c: &Ctx<'_>, value: &Value) -> Result<Arc<f::FactRules>> {
    let state = data(c, value)?;
    let guard = state
        .lock()
        .map_err(|_| Error::Runtime("fact-rule state poisoned".into()))?;
    match &*guard {
        Data::Rules(rules) => Ok(rules.clone()),
        _ => Err(Error::Type("expected FactRules".into()).into()),
    }
}
macro_rules! method {
    ($id:ident, $owner:literal, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function(
            concat!($owner, ".", $name),
            concat!("sympy_bela._runtime.co2.core.facts.", $owner, ".", $name),
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
macro_rules! function {
    ($id:ident, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy_bela._runtime.co2.core.facts.", $name),
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
crate::register_classes! { RULES, PROVER, }
crate::register_shapes! { RULES_SHAPE, PROVER_SHAPE, LOGIC_SHAPE, AND_OR_SHAPE, NOT_SHAPE, AND_SHAPE, OR_SHAPE, }
crate::register_ops! { TRANSITIVE, ALPHA, BETA, PREREQ, BASE_FACT, AS_PAIR, LOAD, GENERATE, RULES_NEW, FROM_PYTHON, PRINT, TO_PYTHON, DEDUCE, PROVER_NEW, PROCESS, SPLIT, LOGIC_NEW, LOGIC_HASH, LOGIC_EQ, LOGIC_STR, LOGIC_REPR, NOT_NEW, AND_NEW, OR_NEW, }
pub static RULES: ClassSpec = ClassSpec {
    key: "sympy.core.facts.FactRules",
    name: "FactRules",
    module: "sympy.core.facts",
    properties: &[
        Property {
            name: "beta_rules",
            get: |c, v| beta_obj(c, &rules(c, v)?.beta_rules),
            set: None,
        },
        Property {
            name: "defined_facts",
            get: |c, v| {
                Ok(Value::Set(
                    rules(c, v)?
                        .defined_facts
                        .iter()
                        .map(|s| Value::str(s))
                        .collect(),
                ))
            },
            set: None,
        },
        Property {
            name: "full_implications",
            get: |c, v| implications_obj(c, &rules(c, v)?.full_implications),
            set: None,
        },
        Property {
            name: "beta_triggers",
            get: |c, v| triggers_obj(c, &rules(c, v)?.beta_triggers),
            set: None,
        },
        Property {
            name: "prereq",
            get: |c, v| prereq_obj(c, &rules(c, v)?.prereq),
            set: None,
        },
    ],
    methods: &[&RULES_NEW, &FROM_PYTHON, &PRINT, &TO_PYTHON, &DEDUCE],
};
pub static RULES_SHAPE: Shape = Shape {
    class: &RULES,
    mro: &[],
    layout: Layout::Slots {
        names: &["_native_rules"],
        dict: false,
    },
};
pub static PROVER: ClassSpec = ClassSpec {
    key: "sympy.core.facts.Prover",
    name: "Prover",
    module: "sympy.core.facts",
    properties: &[
        Property {
            name: "proved_rules",
            get: |c, v| prover_rules(c, v, 0),
            set: None,
        },
        Property {
            name: "rules_alpha",
            get: |c, v| prover_rules(c, v, 1),
            set: None,
        },
        Property {
            name: "rules_beta",
            get: |c, v| prover_rules(c, v, 2),
            set: None,
        },
    ],
    methods: &[&PROVER_NEW, &PROCESS, &SPLIT],
};
pub static PROVER_SHAPE: Shape = Shape {
    class: &PROVER,
    mro: &[],
    layout: Layout::Slots {
        names: &["_native_rules"],
        dict: false,
    },
};
pub static RULES_NEW: Op = Op::function(
    "FactRules.__new__",
    "sympy_bela._runtime.co2.core.facts.FactRules.__new__",
    &[pos("cls", Ty::Any), pos("rules", Ty::Any)],
    Ty::Any,
    |c, a| {
        if c.host.exports_containers() && matches!(a.value(0), Value::Foreign(_)) {
            return c.host.call_object(&a.value(0), vec![a.value(1)]);
        }
        let input = a.value(1);
        let strings = if let Some(text) = c.string_value(&input) {
            text.lines().map(str::to_string).collect()
        } else {
            let it = iter::of(c, &input)?;
            let mut strings = Vec::new();
            while let Some(v) = c.host.next_object(&it)? {
                strings.push(string(c, &v)?);
            }
            strings
        };
        let compiled = f::FactRules::new(&strings)?;
        let state = instance::new(&RULES, c.host.class_identity(&a.value(0))?);
        instance::set_slot(&state, 0, Some(payload(Data::Rules(Arc::new(compiled)))))?;
        Ok(Value::Shared(state.object()))
    },
)
.staticmethod()
.borrow_objects();
pub static PROVER_NEW: Op = Op::function(
    "Prover.__new__",
    "sympy_bela._runtime.co2.core.facts.Prover.__new__",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    |c, a| {
        if c.host.exports_containers() && matches!(a.value(0), Value::Foreign(_)) {
            return c.host.call_object(&a.value(0), vec![]);
        }
        let state = instance::new(&PROVER, c.host.class_identity(&a.value(0))?);
        instance::set_slot(&state, 0, Some(payload(Data::Prover(f::Prover::default()))))?;
        Ok(Value::Shared(state.object()))
    },
)
.staticmethod()
.borrow_objects();
method!(
    PROCESS,
    "Prover",
    "process_rule",
    &[pos("self", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
    |c, a| {
        if runtime_carrier(c, &a.value(0))? {
            return attr::call(c, &a.value(0), "process_rule", vec![a.value(1), a.value(2)]);
        }

        let left = to_logic(c, &a.value(1))?;
        let right = to_logic(c, &a.value(2))?;
        let state = data(c, &a.value(0))?;
        {
            let mut guard = state
                .lock()
                .map_err(|_| Error::Runtime("fact-rule state poisoned".into()))?;
            let Data::Prover(prover) = &mut *guard else {
                return Err(Error::Type("expected Prover".into()).into());
            };
            prover.process_rule(left, right);
        }
        Ok(Value::None)
    }
);
method!(
    SPLIT,
    "Prover",
    "split_alpha_beta",
    &[pos("self", Ty::Any)],
    |c, a| {
        if runtime_carrier(c, &a.value(0))? {
            return attr::call(c, &a.value(0), "split_alpha_beta", vec![]);
        }

        let (alpha, beta) = prover_snapshot(c, &a.value(0))?.split_alpha_beta();
        Ok(Value::Tuple(vec![
            rule_list(c, &alpha)?,
            rule_list(c, &beta)?,
        ]))
    }
);
method!(
    PRINT,
    "FactRules",
    "print_rules",
    &[pos("self", Ty::Any)],
    |c, a| {
        if runtime_carrier(c, &a.value(0))? {
            attr::call(c, &a.value(0), "print_rules", vec![])
        } else {
            iter::of(
                c,
                &Value::List(
                    rules(c, &a.value(0))?
                        .print_rules()
                        .iter()
                        .map(|s| Value::str(s))
                        .collect(),
                ),
            )
        }
    }
);
method!(
    TO_PYTHON,
    "FactRules",
    "_to_python",
    &[pos("self", Ty::Any)],
    |c, a| {
        if runtime_carrier(c, &a.value(0))? {
            attr::call(c, &a.value(0), "_to_python", vec![])
        } else {
            Ok(Value::str(&rules(c, &a.value(0))?.print_rules().join("\n")))
        }
    }
);
pub static FROM_PYTHON: Op = Op::function(
    "FactRules._from_python",
    "sympy_bela._runtime.co2.core.facts.FactRules._from_python",
    &[pos("cls", Ty::Any), pos("data", Ty::Any)],
    Ty::Any,
    from_python,
)
.classmethod()
.borrow_objects();
// Source ignores cls here, returning the base FactRules wrapper.
method!(
    DEDUCE,
    "FactRules",
    "_deduce",
    &[
        pos("self", Ty::Any),
        pos("kb", Ty::Any),
        pos("facts", Ty::Any)
    ],
    deduce
);
pub static LOAD: Op = Op::function(
    "_load_pre_generated_assumption_rules",
    "sympy_bela._runtime.co2.core.assumptions._load_pre_generated_assumption_rules",
    &[],
    Ty::Any,
    |c, _| runtime_rules(c, false),
);
pub static GENERATE: Op = Op::function(
    "_generate_assumption_rules",
    "sympy_bela._runtime.co2.core.assumptions._generate_assumption_rules",
    &[],
    Ty::Any,
    |c, _| runtime_rules(c, true),
);
function!(
    TRANSITIVE,
    "transitive_closure",
    &[pos("implications", Ty::Any)],
    |c, a| {
        Ok(Value::Set(
            f::transitive_closure(&pairs(c, &a.value(0))?)
                .iter()
                .map(|(a, b)| Ok(Value::Tuple(vec![from_logic(c, a)?, from_logic(c, b)?])))
                .collect::<Result<_>>()?,
        ))
    }
);
function!(
    ALPHA,
    "deduce_alpha_implications",
    &[pos("implications", Ty::Any)],
    |c, a| {
        let values = f::deduce_alpha_implications(&pairs(c, &a.value(0))?)?;
        let out = default_set_dict();
        for (key, values) in &values {
            dict::set_item(c, &out, from_logic(c, key)?, logic_set(c, values)?)?;
        }
        Ok(Value::Shared(out.object()))
    }
);
function!(
    BETA,
    "apply_beta_to_alpha_route",
    &[
        pos("alpha_implications", Ty::Any),
        pos("beta_rules", Ty::Any)
    ],
    |c, a| {
        let mut alpha = Vec::new();
        for entry in dictionary_mapping(c, &a.value(0))? {
            let (key, value) = entry?;
            let values = logic_values(c, &value)?.into_iter().collect();
            alpha.push((to_logic(c, &key)?, values));
        }
        let values = f::apply_beta_to_alpha_route(&alpha, &pairs(c, &a.value(1))?)?;
        Ok(Value::Dict(
            values
                .iter()
                .map(|(key, (values, indices))| {
                    Ok((
                        from_logic(c, key)?,
                        Value::Tuple(vec![
                            logic_set(c, values)?,
                            Value::List(indices.iter().map(|i| Value::int(*i as i64)).collect()),
                        ]),
                    ))
                })
                .collect::<Result<_>>()?,
        ))
    }
);
function!(PREREQ, "rules_2prereq", &[pos("rules", Ty::Any)], |c, a| {
    let mut table = Vec::new();
    for entry in mapping(c, &a.value(0))? {
        let (key, values) = entry?;
        let key = base_name(c, &slot::get_item(c, &key, &Value::int(0))?)?;
        let it = iter::of(c, &values)?;
        let mut names = Vec::new();
        while let Some(v) = c.host.next_object(&it)? {
            names.push(base_name(c, &slot::get_item(c, &v, &Value::int(0))?)?);
        }
        table.push((key, names));
    }
    prereq_obj(
        c,
        &f::rules_2prereq(
            table
                .iter()
                .map(|(k, v)| (k.as_str(), v.iter().map(String::as_str).collect())),
        ),
    )
});
function!(BASE_FACT, "_base_fact", &[pos("atom", Ty::Any)], |c, a| {
    let value = a.value(0);
    if is_not(c, &value)? {
        slot::get_item(c, &attr::get(c, &value, "args")?, &Value::int(0))
    } else {
        Ok(value)
    }
});
function!(AS_PAIR, "_as_pair", &[pos("atom", Ty::Any)], |c, a| {
    let value = a.value(0);
    if is_not(c, &value)? {
        Ok(Value::Tuple(vec![
            slot::get_item(c, &attr::get(c, &value, "args")?, &Value::int(0))?,
            Value::Bool(false),
        ]))
    } else {
        Ok(Value::Tuple(vec![value, Value::Bool(true)]))
    }
});
fn string(c: &Ctx<'_>, value: &Value) -> Result<String> {
    c.string_value(value).ok_or_else(|| {
        Error::Type(format!(
            "'{}' object cannot be converted to 'str'",
            c.host.type_name(value)
        ))
        .into()
    })
}
fn unpack(c: &Ctx<'_>, value: &Value) -> Result<(Value, Value)> {
    let it = c.host.unpack_iterator(value)?;
    let left = c.host.next_object(&it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
    })?;
    let right = c.host.next_object(&it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 1)".into())
    })?;
    if c.host.next_object(&it)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    Ok((left, right))
}
struct Mapping<'a, 'ctx> {
    c: &'a Ctx<'ctx>,
    it: Value,
}
impl Iterator for Mapping<'_, '_> {
    type Item = Result<(Value, Value)>;
    fn next(&mut self) -> Option<Self::Item> {
        match self.c.host.next_object(&self.it) {
            Ok(Some(v)) => Some(unpack(self.c, &v)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}
fn mapping<'a, 'ctx>(c: &'a Ctx<'ctx>, value: &Value) -> Result<Mapping<'a, 'ctx>> {
    let native;
    let value = if !c.host.exports_containers() {
        native = crate::object::copy::adopt_snapshot(c, value.clone())?;
        &native
    } else {
        value
    };
    let values = attr::call(c, value, "items", vec![])?;
    Ok(Mapping {
        c,
        it: iter::of(c, &values)?,
    })
}
fn dictionary_mapping<'a, 'ctx>(c: &'a Ctx<'ctx>, value: &Value) -> Result<Mapping<'a, 'ctx>> {
    let native;
    let value = if !c.host.exports_containers() {
        native = crate::object::copy::adopt_snapshot(c, value.clone())?;
        &native
    } else {
        value
    };
    let values = base::call_on_class(
        c,
        base::Base::Named("builtins", "dict"),
        "items",
        vec![value.clone()],
        vec![],
    )?;
    Ok(Mapping {
        c,
        it: iter::of(c, &values)?,
    })
}
fn collect_values<T>(
    c: &Ctx<'_>,
    value: &Value,
    mut f: impl FnMut(Value) -> Result<T>,
) -> Result<Vec<T>> {
    let it = iter::of(c, value)?;
    let mut out = Vec::new();
    while let Some(value) = c.host.next_object(&it)? {
        out.push(f(value)?);
    }
    Ok(out)
}
fn pairs(c: &Ctx<'_>, value: &Value) -> Result<Vec<(Logic, Logic)>> {
    let it = iter::of(c, value)?;
    let mut out = Vec::new();
    while let Some(value) = c.host.next_object(&it)? {
        let (a, b) = unpack(c, &value)?;
        out.push((to_logic(c, &a)?, to_logic(c, &b)?));
    }
    Ok(out)
}
fn logic_values(c: &Ctx<'_>, value: &Value) -> Result<Vec<Logic>> {
    let it = iter::of(c, value)?;
    let mut out = Vec::new();
    while let Some(value) = c.host.next_object(&it)? {
        out.push(to_logic(c, &value)?);
    }
    Ok(out)
}
fn is_not(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    if let Some(state) = instance::of(value) {
        if instance::spec(&state)?.key == LOGIC_NOT.key {
            return Ok(true);
        }
    }
    let class = c.host.module_value(
        "sympy.core.logic",
        "Not",
        Value::ClassIdentity(logical_identity(&LOGIC_NOT)),
    )?;
    c.host.instance_of(value, &class)
}
fn to_logic(c: &Ctx<'_>, value: &Value) -> Result<Logic> {
    if let Some(text) = c.string_value(value) {
        return Ok(Logic::Atom(text));
    }
    if let Some(Value::Bool(b)) = c.host.primitive_arithmetic_value(value)? {
        return Ok(Logic::Bool(b));
    }
    for (spec, kind) in [(&LOGIC_NOT, 0), (&LOGIC_AND, 1), (&LOGIC_OR, 2)] {
        let matches = if let Some(state) = instance::of(value) {
            instance::spec(&state)?.key == spec.key
        } else {
            let class = c.host.module_value(
                "sympy.core.logic",
                spec.name,
                Value::ClassIdentity(logical_identity(spec)),
            )?;
            c.host.instance_of(value, &class)?
        };
        if matches {
            let args = attr::get(c, value, "args")?;
            if kind == 0 {
                return Ok(to_logic(c, &slot::get_item(c, &args, &Value::int(0))?)?.not());
            }
            let args = logic_values(c, &args)?;
            return Ok(if kind == 1 {
                Logic::and(args)
            } else {
                Logic::or(args)
            });
        }
    }
    Err(Error::Type(format!(
        "not a fact or logic formula: {}",
        c.host.repr(value)?
    ))
    .into())
}
/// Project a standalone formula through the retained runtime's existing
/// carrier constructor. The private native family never installs Python types.
pub fn exported_logic(object: &crate::shared::SharedObject) -> Result<Option<Logic>> {
    let value = Value::Shared(object.clone());
    let Some(state) = instance::of(&value) else {
        return Ok(None);
    };
    let key = instance::spec(&state)?.key;
    if ![LOGIC_NOT.key, LOGIC_AND.key, LOGIC_OR.key].contains(&key) {
        return Ok(None);
    }
    let native = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
    to_logic(&native, &value).map(Some)
}
pub fn from_logic(c: &Ctx<'_>, value: &Logic) -> Result<Value> {
    let (spec, args) = match value {
        Logic::Atom(s) => return Ok(Value::str(s)),
        Logic::Bool(b) => return Ok(Value::Bool(*b)),
        Logic::Not(s) => (&LOGIC_NOT, vec![Value::str(s)]),
        Logic::And(values) => (
            &LOGIC_AND,
            values
                .iter()
                .map(|v| from_logic(c, v))
                .collect::<Result<_>>()?,
        ),
        Logic::Or(values) => (
            &LOGIC_OR,
            values
                .iter()
                .map(|v| from_logic(c, v))
                .collect::<Result<_>>()?,
        ),
    };
    if c.host.exports_containers() {
        let class = c.host.module_value(
            "sympy.core.logic",
            spec.name,
            Value::ClassIdentity(logical_identity(spec)),
        )?;
        return c.host.call_object(&class, args);
    }
    let object = Value::Shared(instance::new(spec, logical_identity(spec)).object());
    attr::set(c, &object, "args", Value::Tuple(args))?;
    Ok(object)
}
fn base_name(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match to_logic(c, value)? {
        Logic::Atom(s) | Logic::Not(s) => Ok(s),
        value => Err(Error::Type(format!("not a fact: {value}")).into()),
    }
}
fn logic_set(c: &Ctx<'_>, values: &BTreeSet<Logic>) -> Result<Value> {
    Ok(Value::Set(
        values
            .iter()
            .map(|v| from_logic(c, v))
            .collect::<Result<_>>()?,
    ))
}
fn rule_list(c: &Ctx<'_>, values: &[(Logic, Logic)]) -> Result<Value> {
    Ok(Value::List(
        values
            .iter()
            .map(|(a, b)| Ok(Value::Tuple(vec![from_logic(c, a)?, from_logic(c, b)?])))
            .collect::<Result<_>>()?,
    ))
}
fn pair((key, value): &Pair) -> Value {
    Value::Tuple(vec![Value::str(key), Value::Bool(*value)])
}
fn pair_of(c: &Ctx<'_>, value: &Value) -> Result<Pair> {
    let (key, value) = unpack(c, value)?;
    Ok((string(c, &key)?, c.truthy(&value)?))
}
fn default_set_dict() -> dict::State {
    dict::new_default(Value::Builtin("set"))
}
fn prereq_obj(c: &Ctx<'_>, values: &BTreeMap<String, BTreeSet<String>>) -> Result<Value> {
    let out = default_set_dict();
    for (key, values) in values {
        dict::set_item(
            c,
            &out,
            Value::str(key),
            Value::Set(values.iter().map(|s| Value::str(s)).collect()),
        )?;
    }
    Ok(Value::Shared(out.object()))
}
fn implications_obj(c: &Ctx<'_>, values: &BTreeMap<Pair, BTreeSet<Pair>>) -> Result<Value> {
    let out = default_set_dict();
    for (key, values) in values {
        dict::set_item(
            c,
            &out,
            pair(key),
            Value::Set(values.iter().map(pair).collect()),
        )?;
    }
    Ok(Value::Shared(out.object()))
}
fn triggers_obj(c: &Ctx<'_>, values: &BTreeMap<Pair, Vec<usize>>) -> Result<Value> {
    let out = default_set_dict();
    for (key, values) in values {
        dict::set_item(
            c,
            &out,
            pair(key),
            Value::List(values.iter().map(|i| Value::int(*i as i64)).collect()),
        )?;
    }
    Ok(Value::Shared(out.object()))
}
fn beta_obj(_: &Ctx<'_>, values: &[(BTreeSet<Pair>, Pair)]) -> Result<Value> {
    Ok(Value::List(
        values
            .iter()
            .map(|(conditions, implied)| {
                Value::Tuple(vec![
                    Value::Set(conditions.iter().map(pair).collect()),
                    pair(implied),
                ])
            })
            .collect(),
    ))
}
fn rule_object(_c: &Ctx<'_>, rules: f::FactRules) -> Result<Value> {
    let state = instance::new(&RULES, RULES.identity());
    instance::set_slot(&state, 0, Some(payload(Data::Rules(Arc::new(rules)))))?;
    Ok(Value::Shared(state.object()))
}
fn prover_snapshot(c: &Ctx<'_>, value: &Value) -> Result<f::Prover> {
    let state = data(c, value)?;
    let guard = state
        .lock()
        .map_err(|_| Error::Runtime("fact-rule state poisoned".into()))?;
    match &*guard {
        Data::Prover(p) => Ok(p.clone()),
        _ => Err(Error::Type("expected Prover".into()).into()),
    }
}
fn prover_rules(c: &Ctx<'_>, value: &Value, kind: u8) -> Result<Value> {
    let prover = prover_snapshot(c, value)?;
    let values = if kind == 0 {
        prover.proved_rules
    } else {
        let (a, b) = prover.split_alpha_beta();
        if kind == 1 { a } else { b }
    };
    rule_list(c, &values)
}
fn from_python(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.exports_containers() && matches!(a.value(0), Value::Foreign(_)) {
        return attr::call(c, &a.value(0), "_from_python", vec![a.value(1)]);
    }
    let source = a.value(1);
    let mut rules = f::FactRules::default();
    let get = |name: &str| slot::get_item(c, &source, &Value::str(name));
    for entry in mapping(c, &get("full_implications")?)? {
        let (key, values) = entry?;
        let values = collect_values(c, &values, |v| pair_of(c, &v))?
            .into_iter()
            .collect();
        rules.full_implications.insert(pair_of(c, &key)?, values);
    }
    for entry in mapping(c, &get("beta_triggers")?)? {
        let (key, values) = entry?;
        let values = collect_values(c, &values, |v| {
            let integer = c.host.index_integer(&v)?;
            integer.to_big().to_usize().ok_or_else(|| {
                Error::Overflow(if integer.is_negative() {
                    "can't convert negative int to unsigned".into()
                } else {
                    "Python int too large to convert to C unsigned long".into()
                })
                .into()
            })
        })?;
        rules.beta_triggers.insert(pair_of(c, &key)?, values);
    }
    for entry in mapping(c, &get("prereq")?)? {
        let (key, values) = entry?;
        let key = string(c, &key)?;
        let values = collect_values(c, &values, |v| string(c, &v))?
            .into_iter()
            .collect();
        rules.prereq.insert(key, values);
    }
    let beta = iter::of(c, &get("beta_rules")?)?;
    while let Some(value) = c.host.next_object(&beta)? {
        let (conditions, implied) = unpack(c, &value)?;
        let conditions = collect_values(c, &conditions, |v| pair_of(c, &v))?
            .into_iter()
            .collect();
        rules.beta_rules.push((conditions, pair_of(c, &implied)?));
    }
    let defined = iter::of(c, &get("defined_facts")?)?;
    while let Some(value) = c.host.next_object(&defined)? {
        rules.defined_facts.insert(string(c, &value)?);
    }
    rule_object(c, rules)
}
fn optional_bool(c: &Ctx<'_>, value: &Value) -> Result<Option<bool>> {
    if nil(c, &value) {
        Ok(None)
    } else {
        c.truthy(value).map(Some)
    }
}
fn deduce(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if runtime_carrier(c, &a.value(0))? {
        return attr::call(c, &a.value(0), "_deduce", vec![a.value(1), a.value(2)]);
    }
    let rules = rules(c, &a.value(0))?;
    let kb = a.value(1);
    let facts = a.value(2);
    let facts = if c.host.optional_attribute(&facts, "items")?.is_some() {
        attr::call(c, &facts, "items", vec![])?
    } else {
        facts
    };
    let mut told = Vec::new();
    let it = iter::of(c, &facts)?;
    while let Some(value) = c.host.next_object(&it)? {
        let (key, value) = unpack(c, &value)?;
        told.push((string(c, &key)?, optional_bool(c, &value)?));
    }
    let mut store = Vec::new();
    for entry in dictionary_mapping(c, &kb)? {
        let (key, value) = entry?;
        store.push((string(c, &key)?, optional_bool(c, &value)?));
    }
    let result = rules.deduce_all_facts(&mut store, told);
    for (key, value) in store {
        let current = base::call_on_class(
            c,
            base::Base::Named("builtins", "dict"),
            "get",
            vec![kb.clone(), Value::str(&key)],
            vec![],
        )?;
        if !slot::contains(c, &kb, &Value::str(&key))? || optional_bool(c, &current)? != value {
            base::call_on_class(
                c,
                base::Base::Named("builtins", "dict"),
                "__setitem__",
                vec![
                    kb.clone(),
                    Value::str(&key),
                    value.map_or(Value::None, Value::Bool),
                ],
                vec![],
            )?;
        }
    }
    match result {
        Ok(()) => Ok(Value::None),
        Err(error) => Err(NativeError::raised(
            c,
            "sympy.core.facts",
            "InconsistentAssumptions",
            vec![
                kb,
                Value::str(&error.fact),
                error.value.map_or(Value::None, Value::Bool),
            ],
        )),
    }
}

// Immutable assumption-logic values have separate identities from symbolic
// boolalg's And/Or/Not. Receiver names are intentionally namespaced too.
pub static LOGIC: ClassSpec = ClassSpec {
    key: "sympy.core.logic.Logic",
    name: "Logic",
    module: "sympy.core.logic",
    properties: &[],
    methods: &[&LOGIC_NEW, &LOGIC_HASH, &LOGIC_EQ, &LOGIC_STR, &LOGIC_REPR],
};
pub static AND_OR: ClassSpec = ClassSpec {
    key: "sympy.core.logic.AndOr_Base",
    name: "AndOr_Base",
    module: "sympy.core.logic",
    properties: &[],
    methods: &[],
};
pub static LOGIC_NOT: ClassSpec = ClassSpec {
    key: "sympy.core.logic.Not",
    name: "Not",
    module: "sympy.core.logic",
    properties: &[],
    methods: &[&NOT_NEW],
};
pub static LOGIC_AND: ClassSpec = ClassSpec {
    key: "sympy.core.logic.And",
    name: "And",
    module: "sympy.core.logic",
    properties: &[],
    methods: &[&AND_NEW],
};
pub static LOGIC_OR: ClassSpec = ClassSpec {
    key: "sympy.core.logic.Or",
    name: "Or",
    module: "sympy.core.logic",
    properties: &[],
    methods: &[&OR_NEW],
};
pub static LOGIC_SHAPE: Shape = Shape {
    class: &LOGIC,
    mro: &[],
    layout: Layout::Dict,
};
pub static AND_OR_SHAPE: Shape = Shape {
    class: &AND_OR,
    mro: &[&LOGIC],
    layout: Layout::Dict,
};
pub static NOT_SHAPE: Shape = Shape {
    class: &LOGIC_NOT,
    mro: &[&LOGIC],
    layout: Layout::Dict,
};
pub static AND_SHAPE: Shape = Shape {
    class: &LOGIC_AND,
    mro: &[&AND_OR, &LOGIC],
    layout: Layout::Dict,
};
pub static OR_SHAPE: Shape = Shape {
    class: &LOGIC_OR,
    mro: &[&AND_OR, &LOGIC],
    layout: Layout::Dict,
};
pub static LOGIC_NEW: Op = Op::function(
    "facts.Logic.__new__",
    "sympy_bela._runtime.co2.core.logic.Logic.__new__",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        if c.host.exports_containers() {
            return c.host.call_object(&a.value(0), a.varargs.clone());
        }
        let object = Value::Shared(instance::new(&LOGIC, logical_identity(&LOGIC)).object());
        attr::set(c, &object, "args", Value::Tuple(a.varargs.clone()))?;
        Ok(object)
    },
)
.staticmethod()
.borrow_objects();
macro_rules! logic_new {
    ($id:ident, $name:literal, $kind:expr) => {
        pub static $id: Op = Op::function(
            concat!("facts.", $name, ".__new__"),
            concat!("sympy_bela._runtime.co2.core.logic.", $name, ".__new__"),
            &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
            Ty::Any,
            |c, a| {
                let args = a
                    .varargs
                    .iter()
                    .map(|v| to_logic(c, v))
                    .collect::<Result<Vec<_>>>()?;
                let value = match $kind {
                    0 => {
                        if args.len() != 1 {
                            return Err(Error::Type("Not requires one argument".into()).into());
                        }
                        args.into_iter().next().unwrap().not()
                    }
                    1 => Logic::and(args),
                    _ => Logic::or(args),
                };
                from_logic(c, &value)
            },
        )
        .staticmethod()
        .borrow_objects();
    };
}
logic_new!(NOT_NEW, "Not", 0);
logic_new!(AND_NEW, "And", 1);
logic_new!(OR_NEW, "Or", 2);
pub static LOGIC_HASH: Op = Op::function(
    "facts.Logic.__hash__",
    "sympy_bela._runtime.co2.core.logic.Logic.__hash__",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let class = c.host.class_of(&a.value(0))?;
        let name = attr::get(c, &class, "__name__")?;
        let mut values = vec![name];
        values.extend(items(c, &attr::get(c, &a.value(0), "args")?)?);
        Ok(Value::int(c.host.hash_value(&Value::Tuple(values))?))
    },
)
.borrow_objects();
pub static LOGIC_EQ: Op = Op::function(
    "facts.Logic.__eq__",
    "sympy_bela._runtime.co2.core.logic.Logic.__eq__",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        if !c
            .host
            .instance_of(&a.value(1), &c.host.class_of(&a.value(0))?)?
        {
            return Ok(Value::Bool(false));
        }
        Ok(c.host.rich_compare(
            "==",
            &attr::get(c, &a.value(0), "args")?,
            &attr::get(c, &a.value(1), "args")?,
        )?)
    },
)
.borrow_objects();
pub static LOGIC_STR: Op = Op::function(
    "facts.Logic.__str__",
    "sympy_bela._runtime.co2.core.logic.Logic.__str__",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let name = attr::get(c, &c.host.class_of(&a.value(0))?, "__name__")?;
        let values = items(c, &attr::get(c, &a.value(0), "args")?)?;
        let text = values
            .iter()
            .map(|v| c.host.to_str(v))
            .collect::<Result<Vec<_>>>()?
            .join(", ");
        Ok(Value::str(&format!("{}({text})", c.host.to_str(&name)?)))
    },
)
.borrow_objects();
pub static LOGIC_REPR: Op = Op::function(
    "facts.Logic.__repr__",
    "sympy_bela._runtime.co2.core.logic.Logic.__repr__",
    LOGIC_STR.params,
    LOGIC_STR.result,
    LOGIC_STR.kernel,
)
.borrow_objects();

// Assumption logic and symbolic boolalg deliberately share printed names. Do
// not publish these specs as short-name mathematical classes: `Class("And")`
// must continue to mean boolalg.And. Their retained, module-qualified identities
// carry their own native constructors instead.
fn logical_identity(spec: &'static ClassSpec) -> crate::class_identity::Class {
    use crate::class_identity::{Constructor, Identity, Info, OwnedMetadata};
    use std::{
        collections::HashMap,
        sync::{Mutex, OnceLock},
    };
    static IDS: OnceLock<Mutex<HashMap<&'static str, crate::class_identity::Class>>> =
        OnceLock::new();
    let ids = IDS.get_or_init(Default::default);
    if let Some(class) = ids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(spec.key)
        .cloned()
    {
        return class;
    }
    let bases = match spec.name {
        "And" | "Or" => vec![logical_identity(&AND_OR)],
        "Not" | "AndOr_Base" => vec![logical_identity(&LOGIC)],
        _ => vec![],
    };
    let class = Identity::new(
        Arc::new(OwnedMetadata {
            info: Info {
                name: spec.name.into(),
                module: spec.module.into(),
                qualname: spec.name.into(),
            },
            bases,
        }),
        Constructor::Native(logical_construct),
    );
    ids.lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(spec.key)
        .or_insert(class)
        .clone()
}
fn logical_construct(
    c: &Ctx<'_>,
    class: &crate::class_identity::Class,
    args: &[Value],
    kwargs: &crate::class_identity::Keywords,
) -> Result<Value> {
    if let Some((key, _)) = kwargs.first() {
        return Err(Error::Type(format!("unexpected keyword argument '{key}'")).into());
    }
    let name = class.info()?.name;
    let op = match name.as_ref() {
        "Not" => &NOT_NEW,
        "And" => &AND_NEW,
        "Or" => &OR_NEW,
        _ => &LOGIC_NEW,
    };
    let args = std::iter::once(Value::ClassIdentity(class.clone()))
        .chain(args.iter().cloned())
        .collect();
    op.run(
        c,
        &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
    )
}

fn runtime_rules(c: &Ctx<'_>, generate: bool) -> Result<Value> {
    if c.host.exports_containers() {
        let name = if generate {
            "_generate_assumption_rules"
        } else {
            "_load_pre_generated_assumption_rules"
        };
        let factory = c
            .host
            .module_value("sympy.core.assumptions", name, Value::None)?;
        return c.host.call_object(&factory, vec![]);
    }
    rule_object(
        c,
        if generate {
            f::FactRules::new(f::ASSUMPTION_RULES)?
        } else {
            f::assumption_rules().clone()
        },
    )
}

fn runtime_carrier(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    Ok(c.host.exports_containers() && c.host.shared_object(value)?.is_none())
}

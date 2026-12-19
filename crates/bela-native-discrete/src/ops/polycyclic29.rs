//! Shared-table operations of `sympy.combinatorics.pc_groups` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, class::ClassSpec, dict, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub const MODULE: &str = "sympy.combinatorics.pc_groups";

/// Allocate through the genuine runtime class; all default mathematical
/// initialization is a shared operation. C uses the canonical class identity.
pub fn construct(c: &Ctx<'_>, class: &'static ClassSpec, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let class = c
            .host
            .module_namespace_value(MODULE, class.name, Value::None)?;
        c.host.call_object(&class, args)
    } else {
        crate::class_identity::Identity::construct(&class.identity(), c, &args, &[])
    }
}
use bela_core::Error;

/// `__init__(self, pc_sequence, pc_series, relative_order, collector=None)`
pub static POLYCYCLICGROUP_DUNDER_INIT: Op = Op::method(
    "PolycyclicGroup.__init__",
    "sympy.combinatorics.pc_groups.PolycyclicGroup.__init__",
    "PolycyclicGroup",
    &[
        pos("self", Ty::Any),
        pos("pc_sequence", Ty::Any),
        pos("pc_series", Ty::Any),
        pos("relative_order", Ty::Any),
        opt("collector", Ty::Any, Lit::None),
    ],
    Ty::Any,
    polycyclicgroup_dunder_init,
)
.borrow_objects();

pub fn polycyclicgroup_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "pcgs", a.value(1))?;
    attr::set(c, &this, "pc_series", a.value(2))?;
    attr::set(c, &this, "relative_order", a.value(3))?;
    let collector = if c.truthy(&a.value(4))? {
        a.value(4)
    } else {
        construct(
            c,
            &COLLECTOR_CLASS,
            vec![a.value(1), a.value(2), a.value(3)],
        )?
    };
    attr::set(c, &this, "collector", collector)?;
    Ok(Value::None)
}

/// `is_prime_order(self)`
pub static POLYCYCLICGROUP_IS_PRIME_ORDER: Op = Op::method(
    "PolycyclicGroup.is_prime_order",
    "sympy.combinatorics.pc_groups.PolycyclicGroup.is_prime_order",
    "PolycyclicGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polycyclicgroup_is_prime_order,
)
.borrow_objects();

pub fn polycyclicgroup_is_prime_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let isprime = c.host.module_operation("sympy.ntheory", "isprime")?;
    let orders = attr::get(c, &a.value(0), "relative_order")?;
    let iterator = c.host.iterator(&orders)?;
    while let Some(order) = c.host.next_object(&iterator)? {
        let prime = if matches!(isprime, Value::Builtin(_)) {
            let operation = crate::method_dispatch::operation("isprime").expect("shared isprime");
            c.host.call_operation(c, operation, vec![order])?
        } else {
            c.host.call_object(&isprime, vec![order])?
        };
        if !c.truthy(&prime)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

/// `length(self)`
pub static POLYCYCLICGROUP_LENGTH: Op = Op::method(
    "PolycyclicGroup.length",
    "sympy.combinatorics.pc_groups.PolycyclicGroup.length",
    "PolycyclicGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polycyclicgroup_length,
)
.borrow_objects();

pub fn polycyclicgroup_length(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pcgs = attr::get(c, &a.value(0), "pcgs")?;
    Ok(Value::int(slot::len(c, &pcgs)? as i64))
}

crate::register_ops! {
    POLYCYCLICGROUP_DUNDER_INIT,
    POLYCYCLICGROUP_IS_PRIME_ORDER,
    POLYCYCLICGROUP_LENGTH,
    COLLECTOR_DUNDER_INIT,
    COLLECTOR_MINIMAL_UNCOLLECTED_SUBWORD,
    COLLECTOR_RELATIONS,
    COLLECTOR_SUBWORD_INDEX,
    COLLECTOR_MAP_RELATION,
    COLLECTOR_COLLECTED_WORD,
    COLLECTOR_PC_RELATORS,
    COLLECTOR_EXPONENT_VECTOR,
    COLLECTOR_DEPTH,
    COLLECTOR_LEADING_EXPONENT,
    COLLECTOR_SIFT,
    COLLECTOR_INDUCED_PCGS,
    COLLECTOR_CONSTRUCTIVE_MEMBERSHIP_TEST,
    FREEGROUPELEMENT_NEW,
    PERMUTATIONGROUP_POLYCYCLIC_GROUP,
}

/// `__init__(self, pcgs, pc_series, relative_order, free_group_=None, pc_presentation=None)`
pub static COLLECTOR_DUNDER_INIT: Op = Op::method(
    "Collector.__init__",
    "sympy.combinatorics.pc_groups.Collector.__init__",
    "Collector",
    &[
        pos("self", Ty::Any),
        pos("pcgs", Ty::Any),
        pos("pc_series", Ty::Any),
        pos("relative_order", Ty::Any),
        opt("free_group_", Ty::Any, Lit::None),
        opt("pc_presentation", Ty::Any, Lit::None),
    ],
    Ty::Any,
    collector_dunder_init,
)
.borrow_objects();

pub fn collector_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "pcgs", a.value(1))?;
    attr::set(c, &this, "pc_series", a.value(2))?;
    attr::set(c, &this, "relative_order", a.value(3))?;
    let group = if c.truthy(&a.value(4))? {
        a.value(4)
    } else {
        let size = slot::len(c, &a.value(1))?;
        let factory = c.host.module_operation(MODULE, "free_group")?;
        let args = vec![Value::str(&format!("x:{size}"))];
        let result = if matches!(factory, Value::Builtin(_)) {
            c.host
                .call_operation(c, &super::free_groups::FREE_GROUP, args)?
        } else {
            c.host.call_object(&factory, args)?
        };
        slot::get_item(c, &result, &Value::int(0))?
    };
    attr::set(c, &this, "free_group", group)?;
    let symbols = attr::get(c, &attr::get(c, &this, "free_group")?, "symbols")?;
    let index = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let iterator = c.host.iterator(&symbols)?;
    let mut i = 0;
    while let Some(symbol) = c.host.next_object(&iterator)? {
        slot::set_item(c, &index, symbol, Value::int(i))?;
        i += 1;
    }
    attr::set(c, &this, "index", index)?;
    // The reference constructor computes its presentation through the live
    // method binding (its pc_presentation parameter is currently unused).
    let presentation = attr::call(c, &this, "pc_relators", vec![])?;
    attr::set(c, &this, "pc_presentation", presentation)?;
    Ok(Value::None)
}

/// `minimal_uncollected_subword(self, word)`
pub static COLLECTOR_MINIMAL_UNCOLLECTED_SUBWORD: Op = Op::method(
    "Collector.minimal_uncollected_subword",
    "sympy.combinatorics.pc_groups.Collector.minimal_uncollected_subword",
    "Collector",
    &[pos("self", Ty::Any), pos("word", Ty::Any)],
    Ty::Any,
    collector_minimal_uncollected_subword,
)
.borrow_objects();

pub fn collector_minimal_uncollected_subword(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let word = a.value(1);
    if !c.truthy(&word)? {
        return Ok(Value::None);
    }
    let array = attr::get(c, &word, "array_form")?;
    let orders = attr::get(c, &a.value(0), "relative_order")?;
    let index = attr::get(c, &a.value(0), "index")?;
    let length = slot::len(c, &array)?;
    for i in 0..length {
        let pair = slot::get_item(c, &array, &Value::int(i as i64))?;
        let symbol = slot::get_item(c, &pair, &Value::int(0))?;
        let exponent = slot::get_item(c, &pair, &Value::int(1))?;
        let position = slot::get_item(c, &index, &symbol)?;
        let order = slot::get_item(c, &orders, &position)?;
        if c.truthy(&order)? {
            let outside = c.host.compare("<", &exponent, &Value::int(0))?
                || c.host.compare(
                    ">",
                    &exponent,
                    &crate::raw_ops::binary(c, crate::Arith::Sub, &order, &Value::int(1))?,
                )?;
            if outside {
                return Ok(Value::Tuple(vec![Value::Tuple(vec![symbol, exponent])]));
            }
        }
    }
    for i in 0..length.saturating_sub(1) {
        let first = slot::get_item(c, &array, &Value::int(i as i64))?;
        let second = slot::get_item(c, &array, &Value::int(i as i64 + 1))?;
        let s1 = slot::get_item(c, &first, &Value::int(0))?;
        let s2 = slot::get_item(c, &second, &Value::int(0))?;
        let i1 = slot::get_item(c, &index, &s1)?;
        let i2 = slot::get_item(c, &index, &s2)?;
        if c.host.compare(">", &i1, &i2)? {
            let e1 = slot::get_item(c, &first, &Value::int(1))?;
            let e2 = slot::get_item(c, &second, &Value::int(1))?;
            let sign = if c.host.compare(">", &e2, &Value::int(0))? {
                1
            } else {
                -1
            };
            return Ok(Value::Tuple(vec![
                Value::Tuple(vec![s1, e1]),
                Value::Tuple(vec![s2, Value::int(sign)]),
            ]));
        }
    }
    Ok(Value::None)
}

/// `relations(self)`
pub static COLLECTOR_RELATIONS: Op = Op::method(
    "Collector.relations",
    "sympy.combinatorics.pc_groups.Collector.relations",
    "Collector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    collector_relations,
)
.borrow_objects();

pub fn collector_relations(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let power = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let conjugate = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let presentation = attr::get(c, &a.value(0), "pc_presentation")?;
    let pairs = attr::call(c, &presentation, "items", vec![])?;
    let iterator = c.host.iterator(&pairs)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let fields = crate::object::iter::items(c, &pair)?;
        if fields.len() != 2 {
            let message = if fields.len() > 2 {
                "too many values to unpack (expected 2)".to_owned()
            } else {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    fields.len()
                )
            };
            return Err(Error::InvalidArgument(message).into());
        }
        let array = attr::get(c, &fields[0], "array_form")?;
        let output = if slot::len(c, &array)? == 1 {
            &power
        } else {
            &conjugate
        };
        slot::set_item(c, output, fields[0].clone(), fields[1].clone())?;
    }
    Ok(Value::Tuple(vec![power, conjugate]))
}

/// `subword_index(self, word, w)`
pub static COLLECTOR_SUBWORD_INDEX: Op = Op::method(
    "Collector.subword_index",
    "sympy.combinatorics.pc_groups.Collector.subword_index",
    "Collector",
    &[
        pos("self", Ty::Any),
        pos("word", Ty::Any),
        pos("w", Ty::Any),
    ],
    Ty::Any,
    collector_subword_index,
)
.borrow_objects();

pub fn collector_subword_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = slot::len(c, &a.value(1))? as i64;
    let m = slot::len(c, &a.value(2))? as i64;
    if c.host.is_free_group_word(&a.value(1), &crate::free_groups::WORD_TEST)? && c.host.is_free_group_word(&a.value(2), &crate::free_groups::WORD_TEST)? {
        let parent = attr::get(c, &a.value(1), "group")?;
        let other = attr::get(c, &a.value(2), "group")?;
        if !c.host.same_object(&parent, &other) {
            return Ok(Value::Tuple(vec![Value::int(-1), Value::int(-1)]));
        }
    }
    let mut words = Words::default();
    let word = words.read(c, &a.value(1))?;
    let part = words.read(c, &a.value(2))?;
    for i in 0..=(n - m) {
        if word
            .subword(i, i + m, true)
            .map_err(super::combinatorics::support::cerr)?
            == part
        {
            return Ok(Value::Tuple(vec![Value::int(i), Value::int(i + m)]));
        }
    }
    Ok(Value::Tuple(vec![Value::int(-1), Value::int(-1)]))
}

/// `map_relation(self, w)`
pub static COLLECTOR_MAP_RELATION: Op = Op::method(
    "Collector.map_relation",
    "sympy.combinatorics.pc_groups.Collector.map_relation",
    "Collector",
    &[pos("self", Ty::Any), pos("w", Ty::Any)],
    Ty::Any,
    collector_map_relation,
)
.borrow_objects();

pub fn collector_map_relation(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let array = attr::get(c, &a.value(1), "array_form")?;
    let first = slot::get_item(c, &array, &Value::int(0))?;
    let second = slot::get_item(c, &array, &Value::int(1))?;
    let s1 = slot::get_item(c, &first, &Value::int(0))?;
    let s2 = slot::get_item(c, &second, &Value::int(0))?;
    let group = attr::get(c, &a.value(0), "free_group")?;
    let key = make_word(
        c,
        &group,
        vec![
            Value::Tuple(vec![s2.clone(), Value::int(-1)]),
            Value::Tuple(vec![s1, Value::int(1)]),
            Value::Tuple(vec![s2, Value::int(1)]),
        ],
    )?;
    slot::get_item(c, &attr::get(c, &a.value(0), "pc_presentation")?, &key)
}

/// `collected_word(self, word)`
pub static COLLECTOR_COLLECTED_WORD: Op = Op::method(
    "Collector.collected_word",
    "sympy.combinatorics.pc_groups.Collector.collected_word",
    "Collector",
    &[pos("self", Ty::Any), pos("word", Ty::Any)],
    Ty::Any,
    collector_collected_word,
)
.borrow_objects();

pub fn collector_collected_word(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let group = attr::get(c, &this, "free_group")?;
    let mut word = a.value(1);
    loop {
        let uncollected = attr::call(c, &this, "minimal_uncollected_subword", vec![word.clone()])?;
        if !c.truthy(&uncollected)? {
            return Ok(word);
        }
        let array = crate::object::iter::items(c, &uncollected)?;
        let part = make_word(c, &group, array.clone())?;
        let bounds = attr::call(c, &this, "subword_index", vec![word.clone(), part.clone()])?;
        let low = slot::get_item(c, &bounds, &Value::int(0))?;
        if c.host.eq(&low, &Value::int(-1))? {
            continue;
        }
        let high = slot::get_item(c, &bounds, &Value::int(1))?;
        let s1 = slot::get_item(c, &array[0], &Value::int(0))?;
        let e1 = slot::get_item(c, &array[0], &Value::int(1))?;
        let mut words = Words::default();
        let original = words.read(c, &word)?;
        let part_data = words.read(c, &part)?;
        let replacement;
        if array.len() == 1 {
            let index = slot::get_item(c, &attr::get(c, &this, "index")?, &s1)?;
            let order = slot::get_item(c, &attr::get(c, &this, "relative_order")?, &index)?;
            let quotient = crate::raw_ops::floor_divide(c, &e1, &order)?;
            let product = crate::raw_ops::binary(c, crate::Arith::Mul, &quotient, &order)?;
            let remainder = crate::raw_ops::binary(c, crate::Arith::Sub, &e1, &product)?;
            let key = make_word(c, &group, vec![Value::Tuple(vec![s1.clone(), order])])?;
            let mapping = attr::get(c, &this, "pc_presentation")?;
            let value = slot::get_item(c, &mapping, &key)?;
            let by = if c.truthy(&value)? {
                let value = slot::get_item(c, &mapping, &key)?;
                let rhs = attr::get(c, &value, "array_form")?;
                let first = slot::get_item(c, &rhs, &Value::int(0))?;
                let symbol = slot::get_item(c, &first, &Value::int(0))?;
                let exponent = slot::get_item(c, &first, &Value::int(1))?;
                let power = crate::raw_ops::binary(c, crate::Arith::Mul, &quotient, &exponent)?;
                Some(make_word(
                    c,
                    &group,
                    vec![
                        Value::Tuple(vec![s1, remainder]),
                        Value::Tuple(vec![symbol, power]),
                    ],
                )?)
            } else if !c.host.eq(&remainder, &Value::int(0))? {
                Some(make_word(
                    c,
                    &group,
                    vec![Value::Tuple(vec![s1, remainder])],
                )?)
            } else {
                None
            };
            replacement = by.as_ref().map(|value| words.read(c, value)).transpose()?;
            let result = original
                .eliminate_word(&part_data, replacement.as_ref(), false, true)
                .map_err(super::combinatorics::support::cerr)?;
            let parent = attr::get(c, &word, "group")?;
            word = words.write(c, &parent, &result)?;
        } else {
            let s2 = slot::get_item(c, &array[1], &Value::int(0))?;
            let e2 = slot::get_item(c, &array[1], &Value::int(1))?;
            let sign = if c.host.compare(">", &e2, &Value::int(0))? {
                1
            } else {
                -1
            };
            let second = make_word(c, &group, vec![Value::Tuple(vec![s2, Value::int(sign)])])?;
            let relation = attr::call(c, &this, "map_relation", vec![part])?;
            let relation = words.read(c, &relation)?;
            let exponent = super::combinatorics::support::py_i64(c, &e1)?;
            let by = words.read(c, &second)?.mul(&relation.pow(exponent));
            let low = super::combinatorics::support::py_i64(c, &low)?;
            let high = super::combinatorics::support::py_i64(c, &high)?;
            let result = original
                .substituted_word(low, high, &by)
                .map_err(super::combinatorics::support::cerr)?;
            let parent = attr::get(c, &word, "group")?;
            word = words.write(c, &parent, &result)?;
        }
    }
}

/// `pc_relators(self)`
pub static COLLECTOR_PC_RELATORS: Op = Op::method(
    "Collector.pc_relators",
    "sympy.combinatorics.pc_groups.Collector.pc_relators",
    "Collector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    collector_pc_relators,
)
.borrow_objects();

pub fn collector_pc_relators(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let free = attr::get(c, &this, "free_group")?;
    let orders = attr::get(c, &this, "relative_order")?;
    let result = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let pcgs = attr::get(c, &this, "pcgs")?;
    let mut words = Words::default();
    let mapping = generator_words(c, &pcgs, &free, &mut words)?;
    let mut pcgs = crate::object::iter::items(c, &pcgs)?;
    pcgs.reverse();
    let mut series = crate::object::iter::items(c, &attr::get(c, &this, "pc_series")?)?;
    series.reverse();
    let mut orders = crate::object::iter::items(c, &orders)?;
    orders.reverse();
    let mut collected = Vec::<Vec<usize>>::new();
    for (i, generator) in pcgs.iter().enumerate() {
        let order = orders
            .get(i)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let exponent = super::combinatorics::support::py_i64(c, order)?;
        let generator = permutation(c, generator)?;
        let group = series
            .get(i)
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let generator_word = &mapping
            .iter()
            .find(|entry| entry.0 == generator)
            .ok_or_else(|| Error::Key("Permutation".into()))?
            .1;
        let key = generator_word.pow(exponent);
        let element = super::combinatorics::support::perm(
            c,
            &bela_combinatorics::perm::pow(&generator, exponent),
        )?;
        let value = product_word(c, group, element, &mapping)?;
        let value = words.write(c, &free, &value)?;
        let value = attr::call(c, &this, "collected_word", vec![value])?;
        let value = if c.truthy(&value)? {
            value
        } else {
            Value::Tuple(vec![])
        };
        slot::set_item(c, &result, words.write(c, &free, &key)?, value)?;
        attr::set(c, &this, "pc_presentation", result.clone())?;
        collected.push(generator.clone());
        if collected.len() > 1 {
            for previous in &collected[..collected.len() - 1] {
                let conjugated = &mapping
                    .iter()
                    .find(|entry| entry.0 == *previous)
                    .ok_or_else(|| Error::Key("Permutation".into()))?
                    .1;
                let key = generator_word.inverse().mul(conjugated).mul(generator_word);
                let element = bela_combinatorics::perm::mul(
                    &bela_combinatorics::perm::mul(
                        &bela_combinatorics::perm::invert(&generator),
                        previous,
                    ),
                    &generator,
                );
                let value = product_word(
                    c,
                    group,
                    super::combinatorics::support::perm(c, &element)?,
                    &mapping,
                )?;
                let value = words.write(c, &free, &value)?;
                let value = attr::call(c, &this, "collected_word", vec![value])?;
                let value = if c.truthy(&value)? {
                    value
                } else {
                    Value::Tuple(vec![])
                };
                slot::set_item(c, &result, words.write(c, &free, &key)?, value)?;
                attr::set(c, &this, "pc_presentation", result.clone())?;
            }
        }
    }
    Ok(result)
}

/// `exponent_vector(self, element)`
pub static COLLECTOR_EXPONENT_VECTOR: Op = Op::method(
    "Collector.exponent_vector",
    "sympy.combinatorics.pc_groups.Collector.exponent_vector",
    "Collector",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    collector_exponent_vector,
)
.borrow_objects();

pub fn collector_exponent_vector(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let free = attr::get(c, &this, "free_group")?;
    let mut group = bela_combinatorics::group::series::group(Vec::new());
    let pcgs = attr::get(c, &this, "pcgs")?;
    for generator in crate::object::iter::items(c, &pcgs)? {
        let mut generators = vec![permutation(c, &generator)?];
        generators.extend(group.gens);
        group = bela_combinatorics::group::series::group(generators);
    }
    let mut factors = group
        .generator_product(&permutation(c, &a.value(1))?, true)
        .map_err(super::combinatorics::support::cerr)?;
    factors.reverse();
    let mut words = Words::default();
    let mapping = generator_words(c, &attr::get(c, &this, "pcgs")?, &free, &mut words)?;
    let mut word = bela_combinatorics::free_groups::Word::identity();
    for factor in factors {
        let value = mapping
            .iter()
            .find(|entry| entry.0 == factor)
            .ok_or_else(|| Error::Key("Permutation".into()))?;
        word = word.mul(&value.1);
    }
    let word = words.write(c, &free, &word)?;
    let word = attr::call(c, &this, "collected_word", vec![word])?;
    let index = attr::get(c, &this, "index")?;
    let result =
        Value::Shared(crate::object::list::new(vec![Value::int(0); slot::len(c, &free)?]).object());
    let array = attr::get(c, &word, "array_form")?;
    for pair in crate::object::iter::items(c, &array)? {
        let symbol = slot::get_item(c, &pair, &Value::int(0))?;
        let exponent = slot::get_item(c, &pair, &Value::int(1))?;
        slot::set_item(c, &result, slot::get_item(c, &index, &symbol)?, exponent)?;
    }
    Ok(result)
}

/// `depth(self, element)`
pub static COLLECTOR_DEPTH: Op = Op::method(
    "Collector.depth",
    "sympy.combinatorics.pc_groups.Collector.depth",
    "Collector",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    collector_depth,
)
.borrow_objects();

pub fn collector_depth(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = attr::call(c, &a.value(0), "exponent_vector", vec![a.value(1)])?;
    // next(generator, default) evaluates the default before pulling entries.
    let default = slot::len(c, &attr::get(c, &a.value(0), "pcgs")?)? + 1;
    let iterator = c.host.iterator(&vector)?;
    let mut depth = 1;
    while let Some(exponent) = c.host.next_object(&iterator)? {
        if c.truthy(&exponent)? {
            return Ok(Value::int(depth));
        }
        depth += 1;
    }
    Ok(Value::int(default as i64))
}

/// `leading_exponent(self, element)`
pub static COLLECTOR_LEADING_EXPONENT: Op = Op::method(
    "Collector.leading_exponent",
    "sympy.combinatorics.pc_groups.Collector.leading_exponent",
    "Collector",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    collector_leading_exponent,
)
.borrow_objects();

pub fn collector_leading_exponent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let vector = attr::call(c, &a.value(0), "exponent_vector", vec![a.value(1)])?;
    let depth = attr::call(c, &a.value(0), "depth", vec![a.value(1)])?;
    let sentinel = Value::int(slot::len(c, &attr::get(c, &a.value(0), "pcgs")?)? as i64 + 1);
    if !c.host.eq(&depth, &sentinel)? {
        let index = crate::raw_ops::binary(c, crate::Arith::Sub, &depth, &Value::int(1))?;
        return slot::get_item(c, &vector, &index);
    }
    Ok(Value::None)
}

/// `_sift(self, z, g)`
pub static COLLECTOR_SIFT: Op = Op::method(
    "Collector._sift",
    "sympy.combinatorics.pc_groups.Collector._sift",
    "Collector",
    &[pos("self", Ty::Any), pos("z", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    collector_sift,
)
.borrow_objects();

pub fn collector_sift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut h = a.value(2);
    let mut depth = attr::call(c, &this, "depth", vec![h.clone()])?;
    loop {
        let n = Value::int(slot::len(c, &attr::get(c, &this, "pcgs")?)? as i64);
        if !c.host.compare("<", &depth, &n)? {
            return Ok(h);
        }
        let index = crate::raw_ops::binary(c, crate::Arith::Sub, &depth, &Value::int(1))?;
        let k = slot::get_item(c, &a.value(1), &index)?;
        if c.host.eq(&k, &Value::int(1))? {
            return Ok(h);
        }
        let lead_h = attr::call(c, &this, "leading_exponent", vec![h.clone()])?;
        let lead_k = attr::call(c, &this, "leading_exponent", vec![k.clone()])?;
        let exponent =
            crate::raw_ops::binary(c, crate::Arith::Mul, &lead_h, &reciprocal(c, &lead_k)?)?;
        let order = slot::get_item(c, &attr::get(c, &this, "relative_order")?, &index)?;
        let exponent = crate::raw_ops::remainder(c, &exponent, &order)?;
        let exponent = crate::raw_ops::negate(c, &exponent)?;
        let exponent = super::combinatorics::support::py_i64(c, &exponent)?;
        let data = bela_combinatorics::perm::mul(
            &bela_combinatorics::perm::pow(&permutation(c, &k)?, exponent),
            &permutation(c, &h)?,
        );
        h = permutation_like(c, &k, &data)?;
        depth = attr::call(c, &this, "depth", vec![h.clone()])?;
    }
}

/// `induced_pcgs(self, gens)`
pub static COLLECTOR_INDUCED_PCGS: Op = Op::method(
    "Collector.induced_pcgs",
    "sympy.combinatorics.pc_groups.Collector.induced_pcgs",
    "Collector",
    &[pos("self", Ty::Any), pos("gens", Ty::Any)],
    Ty::Any,
    collector_induced_pcgs,
)
.borrow_objects();

pub fn collector_induced_pcgs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let n = slot::len(c, &attr::get(c, &this, "pcgs")?)?;
    let z = Value::Shared(crate::object::list::new(vec![Value::int(1); n]).object());
    let queue = a.value(1);
    while c.truthy(&queue)? {
        let g = attr::call(c, &queue, "pop", vec![Value::int(0)])?;
        let h = attr::call(c, &this, "_sift", vec![z.clone(), g])?;
        let depth = attr::call(c, &this, "depth", vec![h.clone()])?;
        let n = Value::int(slot::len(c, &attr::get(c, &this, "pcgs")?)? as i64);
        let index = crate::raw_ops::binary(c, crate::Arith::Sub, &depth, &Value::int(1))?;
        // Adopted #28651: the last nonidentity depth belongs in the basis.
        if c.host.compare("<=", &depth, &n)?
            && c.host.eq(&slot::get_item(c, &z, &index)?, &Value::int(1))?
        {
            for generator in crate::object::iter::items(c, &z)? {
                if !c.host.eq(&generator, &Value::int(1))? {
                    let a = permutation(c, &h)?;
                    let b = permutation(c, &generator)?;
                    let data = bela_combinatorics::perm::mul(
                        &bela_combinatorics::perm::mul(
                            &bela_combinatorics::perm::mul(
                                &bela_combinatorics::perm::invert(&a),
                                &bela_combinatorics::perm::invert(&b),
                            ),
                            &a,
                        ),
                        &b,
                    );
                    attr::call(c, &queue, "append", vec![permutation_like(c, &h, &data)?])?;
                }
            }
            slot::set_item(c, &z, index, h)?;
        }
    }
    let mut result = Vec::new();
    for value in crate::object::iter::items(c, &z)? {
        if !c.host.eq(&value, &Value::int(1))? {
            result.push(value);
        }
    }
    Ok(Value::List(result))
}

/// `constructive_membership_test(self, ipcgs, g)`
pub static COLLECTOR_CONSTRUCTIVE_MEMBERSHIP_TEST: Op = Op::method(
    "Collector.constructive_membership_test",
    "sympy.combinatorics.pc_groups.Collector.constructive_membership_test",
    "Collector",
    &[
        pos("self", Ty::Any),
        pos("ipcgs", Ty::Any),
        pos("g", Ty::Any),
    ],
    Ty::Any,
    collector_constructive_membership_test,
)
.borrow_objects();

pub fn collector_constructive_membership_test(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let result = Value::Shared(
        crate::object::list::new(vec![Value::int(0); slot::len(c, &a.value(1))?]).object(),
    );
    let mut h = a.value(2);
    let mut depth = attr::call(c, &this, "depth", vec![h.clone()])?;
    let iterator = c.host.iterator(&a.value(1))?;
    let mut i = 0;
    while let Some(generator) = c.host.next_object(&iterator)? {
        loop {
            let generator_depth = attr::call(c, &this, "depth", vec![generator.clone()])?;
            if !c.host.eq(&generator_depth, &depth)? {
                break;
            }
            let a = attr::call(c, &this, "leading_exponent", vec![h.clone()])?;
            let b = attr::call(c, &this, "leading_exponent", vec![generator.clone()])?;
            let index = crate::raw_ops::binary(c, crate::Arith::Sub, &depth, &Value::int(1))?;
            let order = slot::get_item(c, &attr::get(c, &this, "relative_order")?, &index)?;
            let coordinate = bela_combinatorics::pc_groups::pcgs::power_coordinate(
                &c.host.index_integer(&b)?.to_big(),
                &c.host.index_integer(&a)?.to_big(),
                &c.host.index_integer(&order)?.to_big(),
            )
            .map_err(super::combinatorics::support::cerr)?;
            let Some(coordinate) = coordinate else {
                return Ok(Value::Bool(false));
            };
            let f = Value::Int(bela_core::Integer::from_big(coordinate));
            let negative = crate::raw_ops::negate(c, &f)?;
            let exponent = super::combinatorics::support::py_i64(c, &negative)?;
            let data = bela_combinatorics::perm::mul(
                &bela_combinatorics::perm::pow(&permutation(c, &generator)?, exponent),
                &permutation(c, &h)?,
            );
            h = permutation_like(c, &generator, &data)?;
            slot::set_item(c, &result, Value::int(i), f)?;
            depth = attr::call(c, &this, "depth", vec![h.clone()])?;
        }
        i += 1;
    }
    // Adopted #28651: a permutation identity is not the Python integer 1.
    Ok(
        if bela_combinatorics::perm::is_identity(&permutation(c, &h)?) {
            result
        } else {
            Value::Bool(false)
        },
    )
}

pub static POLYCYCLIC_CLASS: ClassSpec = ClassSpec {
    key: "sympy.combinatorics.pc_groups.PolycyclicGroup",
    name: "PolycyclicGroup",
    module: MODULE,
    properties: &[],
    methods: &[
        &POLYCYCLICGROUP_DUNDER_INIT,
        &POLYCYCLICGROUP_IS_PRIME_ORDER,
        &POLYCYCLICGROUP_LENGTH,
    ],
};
pub static COLLECTOR_CLASS: ClassSpec = ClassSpec {
    key: "sympy.combinatorics.pc_groups.Collector",
    name: "Collector",
    module: MODULE,
    properties: &[],
    methods: &[
        &COLLECTOR_DUNDER_INIT,
        &COLLECTOR_MINIMAL_UNCOLLECTED_SUBWORD,
        &COLLECTOR_RELATIONS,
        &COLLECTOR_SUBWORD_INDEX,
        &COLLECTOR_MAP_RELATION,
        &COLLECTOR_COLLECTED_WORD,
        &COLLECTOR_PC_RELATORS,
        &COLLECTOR_EXPONENT_VECTOR,
        &COLLECTOR_DEPTH,
        &COLLECTOR_LEADING_EXPONENT,
        &COLLECTOR_SIFT,
        &COLLECTOR_INDUCED_PCGS,
        &COLLECTOR_CONSTRUCTIVE_MEMBERSHIP_TEST,
    ],
};
crate::register_classes! { POLYCYCLIC_CLASS, COLLECTOR_CLASS, }

/// Project a permutation's native mathematical layout, not its owner graph.
pub fn permutation(c: &Ctx<'_>, value: &Value) -> Result<Vec<usize>> {
    let value = c
        .host
        .basic_expr(value)?
        .map(Value::Expr)
        .unwrap_or_else(|| value.clone());
    super::combinatorics::support::af(c, &value)
}

/// Allocate a real word of the retained free-group owner. The Python dtype
/// is a tuple-subclass allocator, not a frontend mathematical implementation.
pub fn make_word(c: &Ctx<'_>, group: &Value, array: Vec<Value>) -> Result<Value> {
    if let Some(group) = crate::free_groups::GROUP.retain(group) {
        if group.alias_index("dtype").is_none() {
            return Ok(crate::free_groups::WORD.value(std::sync::Arc::new(
                crate::free_groups::FreeWordValue {
                    group: group.clone(),
                    generator_index: None,
                    array_form: array,
                },
            )));
        }
    }
    let dtype = attr::get(c, group, "dtype")?;
    c.host.call_object(&dtype, vec![Value::Tuple(array)])
}

/// Per-calculation symbol interning for word arithmetic. These are borrowed
/// mathematical operands, not a replacement free-group or collector owner.
#[derive(Default)]
pub struct Words {
    pub symbols: Vec<Value>,
}
impl Words {
    pub fn read(
        &mut self,
        c: &Ctx<'_>,
        word: &Value,
    ) -> Result<bela_combinatorics::free_groups::Word> {
        self.array(c, &attr::get(c, word, "array_form")?)
    }
    pub fn array(
        &mut self,
        c: &Ctx<'_>,
        array: &Value,
    ) -> Result<bela_combinatorics::free_groups::Word> {
        let mut result = Vec::new();
        for pair in crate::object::iter::items(c, array)? {
            let symbol = slot::get_item(c, &pair, &Value::int(0))?;
            let exponent = slot::get_item(c, &pair, &Value::int(1))?;
            let mut position = None;
            for (i, known) in self.symbols.iter().enumerate() {
                let equal = if c.host.exports_containers() {
                    c.host.eq(known, &symbol)?
                } else {
                    crate::object::key::equal(known, &symbol)
                };
                if equal {
                    position = Some(i);
                    break;
                }
            }
            let position = position.unwrap_or_else(|| {
                self.symbols.push(symbol);
                self.symbols.len() - 1
            });
            result.push((
                position as u32,
                super::combinatorics::support::py_i64(c, &exponent)?,
            ));
        }
        Ok(bela_combinatorics::free_groups::Word(result))
    }
    pub fn write(
        &self,
        c: &Ctx<'_>,
        group: &Value,
        word: &bela_combinatorics::free_groups::Word,
    ) -> Result<Value> {
        make_word(
            c,
            group,
            word.0
                .iter()
                .map(|&(i, e)| Value::Tuple(vec![self.symbols[i as usize].clone(), Value::int(e)]))
                .collect(),
        )
    }
}

/// The live free generators paired with permutation generators and inverses.
pub fn generator_words(
    c: &Ctx<'_>,
    pcgs: &Value,
    free: &Value,
    words: &mut Words,
) -> Result<Vec<(Vec<usize>, bela_combinatorics::free_groups::Word)>> {
    let generators = attr::get(c, free, "generators")?;
    let left = c.host.iterator(pcgs)?;
    let right = c.host.iterator(&generators)?;
    let mut result: Vec<(Vec<usize>, bela_combinatorics::free_groups::Word)> = Vec::new();
    while let Some(generator) = c.host.next_object(&left)? {
        let Some(symbol) = c.host.next_object(&right)? else {
            break;
        };
        let generator = permutation(c, &generator)?;
        let symbol = words.read(c, &symbol)?;
        for (g, w) in [
            (
                bela_combinatorics::perm::invert(&generator),
                symbol.inverse(),
            ),
            (generator, symbol),
        ] {
            if let Some(existing) = result.iter_mut().find(|entry| entry.0 == g) {
                existing.1 = w;
            } else {
                result.push((g, w));
            }
        }
    }
    Ok(result)
}

/// Resolve a permutation decomposition through the genuine shared group
/// method, preserving caller replacements and updates of the group's caches.
pub fn product_word(
    c: &Ctx<'_>,
    group: &Value,
    element: Value,
    mapping: &[(Vec<usize>, bela_combinatorics::free_groups::Word)],
) -> Result<bela_combinatorics::free_groups::Word> {
    let product = attr::call(
        c,
        group,
        "generator_product",
        vec![element, Value::Bool(true)],
    )?;
    let mut factors = crate::object::iter::items(c, &product)?;
    factors.reverse();
    let mut result = bela_combinatorics::free_groups::Word::identity();
    for factor in factors {
        let data = permutation(c, &factor)?;
        let word = mapping
            .iter()
            .find(|entry| entry.0 == data)
            .ok_or_else(|| {
                Error::Key(
                    c.host
                        .repr(&factor)
                        .unwrap_or_else(|_| "Permutation".into()),
                )
            })?;
        result = result.mul(&word.1);
    }
    Ok(result)
}

/// `new(self, init)`
pub static FREEGROUPELEMENT_NEW: Op = Op::method(
    "FreeGroupElement.new",
    "sympy.combinatorics.free_groups.FreeGroupElement.new",
    "FreeGroupElement",
    &[pos("self", Ty::Any), pos("init", Ty::Any)],
    Ty::Any,
    freegroupelement_new,
)
.borrow_objects();

pub fn freegroupelement_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(word) = crate::free_groups::WORD.retain(&a.value(0)) {
        let tuple = c.host.tuple_value(&a.value(1))?;
        let array_form = c.host.tuple_items(&tuple)?;
        return Ok(crate::free_groups::WORD.value(std::sync::Arc::new(
            crate::free_groups::FreeWordValue {
                group: word.group.clone(),
                generator_index: None,
                array_form,
            },
        )));
    }
    let class = attr::get(c, &a.value(0), "__class__")?;
    c.host.call_object(&class, vec![a.value(1)])
}

/// Python's literal reciprocal, projecting only proven default scalar slots.
pub fn reciprocal(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let Some(scalar) = crate::raw_ops::operand(c, value, "__pow__")? else {
        return c
            .host
            .binary_object("**", value, &Value::int(-1))?
            .ok_or_else(|| {
                Error::Type(format!(
                    "unsupported operand type(s) for ** or pow(): '{}' and 'int'",
                    c.host.type_name(value)
                ))
                .into()
            });
    };
    match scalar {
        Value::Int(_) | Value::Bool(_) | Value::Float(_) => {
            let number = c.host.float(&scalar)?;
            if number == 0.0 {
                return Err(
                    Error::ZeroDivision("0.0 cannot be raised to a negative power".into()).into(),
                );
            }
            Ok(Value::Float(1.0 / number))
        }
        Value::Expr(e) => Ok(Value::Expr(c.core.pow(&e, &c.core.integer(-1))?)),
        _ => Err(Error::Type("unsupported exponent operand".into()).into()),
    }
}

/// Primitive permutation arithmetic preserves the left operand's native class.
pub fn permutation_like(c: &Ctx<'_>, original: &Value, data: &[usize]) -> Result<Value> {
    let original = c
        .host
        .basic_expr(original)?
        .map(Value::Expr)
        .unwrap_or_else(|| original.clone());
    super::combinatorics::support::perm_like(c, &original, data)
}

/// `polycyclic_group(self)`
pub static PERMUTATIONGROUP_POLYCYCLIC_GROUP: Op = Op::method(
    "PermutationGroup.polycyclic_group",
    "sympy.combinatorics.perm_groups.PermutationGroup.polycyclic_group",
    "PermutationGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    permutationgroup_polycyclic_group,
)
.borrow_objects();

pub fn permutationgroup_polycyclic_group(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expression = c
        .host
        .basic_expr(&a.value(0))?
        .ok_or_else(|| Error::Type("expected a PermutationGroup".into()))?;
    let group = super::combinatorics::group_state::state(&expression)
        .ok_or_else(|| Error::Type("expected a PermutationGroup".into()))?;
    let mut rng = super::combinatorics::support::HostRand::new(c);
    let result =
        group.with_callbacks(|g| bela_combinatorics::pc_groups::polycyclic_group(g, &mut rng))
            .map_err(|error| rng.fail(error))?;
    let Some((sequence, series, orders)) = result else {
        return Err(Error::InvalidArgument("The group must be solvable".into()).into());
    };
    let sequence = sequence
        .iter()
        .map(|value| super::combinatorics::support::perm(c, value))
        .collect::<Result<Vec<_>>>()?;
    let sequence = Value::Shared(crate::object::list::new(sequence).object());
    let series = series
        .into_iter()
        .map(|group| {
            super::combinatorics::group_state::group_expr(c.core, group)
                .map(Value::Expr)
                .map_err(Into::into)
        })
        .collect::<Result<Vec<Value>>>()?;
    let orders = Value::Shared(
        crate::object::list::new(
            orders
                .into_iter()
                .map(|order| Value::Int(bela_core::Integer::from_big(order)))
                .collect(),
        )
        .object(),
    );
    let series = Value::Shared(crate::object::list::new(series).object());
    construct(c, &POLYCYCLIC_CLASS, vec![sequence, series, orders])
}

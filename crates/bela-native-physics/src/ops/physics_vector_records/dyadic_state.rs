//! Ordered Dyadic component construction over the canonical live owner.
use super::kinematics::item;
use crate::object::class::{ClassAttrs, ClassSpec, Property};
use crate::object::{attr, base, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use std::collections::HashSet;

fn zero(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare("==", value, &Value::int(0))?)
}

fn printed_value(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match super::vector_native::unit_str(c, value)? {
        Some(text) => Ok(text),
        None => c.host.to_str(value),
    }
}

pub fn eq_zero(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let actual = c.host.class_of(value)?;
    for spec in [&crate::ops::physics_vector_owner108::CLASS, &CLASS] {
        let canonical = match c.host.native_class_object(spec)? {
            Some(class) => class,
            None => Value::ClassIdentity(spec.identity()),
        };
        if c.host.same_object(&actual, &canonical) {
            return Ok(c.host.len_object(&attr::get(c, value, "args")?)? == 0);
        }
    }
    zero(c, value)
}

fn printed(
    c: &Ctx<'_>,
    term: &Value,
    key: &mut [Option<String>; 2],
    index: usize,
) -> Result<String> {
    if key[index - 1].is_none() {
        key[index - 1] = Some(printed_value(c, &item(c, term, index)?)?);
    }
    Ok(key[index - 1].clone().expect("printed component"))
}

fn zero_term(c: &Ctx<'_>, term: &Value) -> Result<bool> {
    let coefficient = zero(c, &item(c, term, 0)?)?;
    let left = eq_zero(c, &item(c, term, 1)?)?;
    let right = eq_zero(c, &item(c, term, 2)?)?;
    Ok(coefficient | left | right)
}

pub fn distinct(c: &Ctx<'_>, terms: &[Value]) -> Result<Option<Value>> {
    let mut seen = HashSet::with_capacity(terms.len());
    for term in terms {
        if !c.host.builtin_type_is(term, "tuple", true)? || c.host.len_object(term)? != 3 {
            return Ok(None);
        }
        let key = (
            printed_value(c, &item(c, term, 1)?)?,
            printed_value(c, &item(c, term, 2)?)?,
        );
        if !seen.insert(key) {
            return Ok(None);
        }
    }
    let mut out = Vec::new();
    for term in terms {
        if !zero_term(c, term)? {
            out.push(term.clone());
        }
    }
    Ok(Some(Value::Shared(list::new(out).object())))
}

pub static INIT: Op = Op::method(
    "PhysicsDyadic.__init__",
    "sympy.physics.vector.dyadic.Dyadic.__init__",
    "PhysicsDyadic",
    &[pos("self", Ty::Any), pos("inlist", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let args = Value::Shared(list::new(vec![]).object());
        attr::set(c, &this, "args", args.clone())?;
        let input = a.value(1);
        let input = if zero(c, &input)? {
            Value::Shared(list::new(vec![]).object())
        } else {
            input
        };
        if c.host.builtin_type_is(&input, "list", true)? {
            let terms = iter::items(c, &input)?;
            if let Some(terms) = distinct(c, &terms)? {
                attr::call(c, &input, "clear", vec![])?;
                attr::set(c, &this, "args", terms)?;
                return Ok(Value::None);
            }
        }
        let mut keys: Vec<[Option<String>; 2]> = Vec::new();
        while c.host.len_object(&input)? != 0 {
            let first = item(c, &input, 0)?;
            let mut added = false;
            let mut key = [None, None];
            let count = c.host.len_object(&args)?;
            for (i, old_key) in keys.iter_mut().enumerate().take(count) {
                let old = item(c, &args, i)?;
                let same = printed(c, &first, &mut key, 1)? == printed(c, &old, old_key, 1)?
                    && printed(c, &first, &mut key, 2)? == printed(c, &old, old_key, 2)?;
                if same {
                    let coefficient =
                        raw_ops::binary(c, Arith::Add, &item(c, &old, 0)?, &item(c, &first, 0)?)?;
                    slot::set_item(
                        c,
                        &args,
                        Value::int(i as i64),
                        Value::Tuple(vec![coefficient, item(c, &first, 1)?, item(c, &first, 2)?]),
                    )?;
                    attr::call(c, &input, "remove", vec![first.clone()])?;
                    added = true;
                    break;
                }
            }
            if !added {
                keys.push(key);
                attr::call(c, &args, "append", vec![first.clone()])?;
                attr::call(c, &input, "remove", vec![first])?;
            }
        }
        let mut i = 0;
        while i < c.host.len_object(&args)? {
            let term = item(c, &args, i)?;
            if zero_term(c, &term)? {
                attr::call(c, &args, "remove", vec![term])?;
            } else {
                i += 1;
            }
        }
        Ok(Value::None)
    },
)
.borrow_objects();

pub fn class(c: &Ctx<'_>) -> Result<Value> {
    match c.host.native_class_object(&CLASS)? {
        Some(class) => Ok(class),
        None => Ok(Value::ClassIdentity(CLASS.identity())),
    }
}

pub fn make(c: &Ctx<'_>, args: Value) -> Result<Value> {
    base::construct(c, &class(c)?, vec![args], vec![])
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.vector.dyadic.Dyadic",
    name: "Dyadic",
    module: "sympy.physics.vector.dyadic",
    properties: &[Property {
        name: "func",
        get: |c, _| class(c),
        set: None,
    }],
    methods: &[
        &INIT,
        &super::vector_functions::DYADIC_EXPRESS,
        &super::vector_functions::DYADIC_DT,
        &super::dyadic_format::STR,
        &super::dyadic_format::LATEX,
        &super::dyadic_arithmetic::ADD,
        &super::dyadic_arithmetic::SUB,
        &super::dyadic_arithmetic::RSUB,
        &super::dyadic_arithmetic::NE,
        &super::dyadic_arithmetic::NEG,
        &super::dyadic_arithmetic::MUL,
        &super::dyadic_arithmetic::DIV,
        &super::dyadic_arithmetic::EQ,
        &super::dyadic_arithmetic::RADD,
        &super::dyadic_arithmetic::RMUL,
        &super::dyadic_products::DOT,
        &super::dyadic_products::CROSS,
        &super::dyadic_products::MATRIX,
        &super::dyadic_products::AND,
        &super::dyadic_products::XOR,
        &super::dyadic_transform::APPLY,
        &super::dyadic_transform::DOIT,
        &super::dyadic_transform::SIMPLIFY,
        &super::dyadic_transform::SUBS,
        &super::dyadic_transform::XREPLACE,
        &super::dyadic_transform::EVAL,
    ],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("is_number", || Value::Bool(false))],
};
crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
crate::register_ops! { INIT, }

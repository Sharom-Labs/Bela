//! Transport for native sets, deliberately separate from SymPy's Set class.
use std::sync::Arc;
use bela_core::{Compound, Error, Expr};
use bela_sets::native::{self, Operation, Predicate};
use bela_sets::native_image;
use bela_sets::prelude::*;

use crate::op::{Lit, Op, Ty, kwonly, pos, varargs};
use crate::payload::{
    Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Ctx, Items, Result, Value};

fn data(p: &Payload) -> &Expr {
    NATIVE_SET.borrow(p).expect("native set carrier")
}
fn render(p: &Payload, _: Render) -> Result<String> {
    Ok(native_image::display(data(p)))
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "MathSet",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 323,
    render: |p, _, mode| render(p, mode),
    to_expr: |p, c| Ok(Some(c.core.import(data(p))?)),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static NATIVE_SET: PayloadType<Expr> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.MathSet",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(data(p), f),
    legacy_expr: |p| Some(data(p).clone()),
    legacy_truth: None,
    context: |p, c| Ok(c.check(data(p))?),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("MathSet"),
});

pub fn wrap(c: &Ctx<'_>, expr: Expr) -> Result<Value> {
    native::require_set(c.core, &expr)?;
    Ok(NATIVE_SET.value(Arc::new(expr)))
}

pub fn set(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    let expression = match value {
        Value::Expr(e) => c.core.import(e)?,
        _ if NATIVE_SET.get(value).is_some() => c.convert(value)?,
        Value::Set(_) | Value::FrozenSet(_) | Value::Foreign(_) => match c.items(value)? {
            Some(Items::Set(elements)) => c.core.finite_set(
                elements
                    .iter()
                    .map(|v| c.convert(v))
                    .collect::<Result<_>>()?,
                true,
            )?,
            _ => return Err(Error::Type("expected a MathSet, set, or frozenset".into()).into()),
        },
        _ => return Err(Error::Type("expected a MathSet, set, or frozenset".into()).into()),
    };
    native::require_set(c.core, &expression)?;
    Ok(expression)
}

fn element(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    match value {
        Value::Tuple(items) => Ok(c.core.tuple(
            &items
                .iter()
                .map(|v| element(c, v))
                .collect::<Result<Vec<_>>>()?,
        )?),
        Value::Bool(b) => Ok(c.core.boolean(*b)),
        _ => c.convert(value),
    }
}

fn flag(v: Value, name: &str) -> Result<bool> {
    match v {
        Value::Bool(b) => Ok(b),
        _ => Err(Error::Type(format!("{name} must be a bool")).into()),
    }
}

pub static INTERVAL: Op = Op::function(
    "native.Interval",
    "sympy_bela.ext.native.Interval",
    &[
        pos("a", Ty::Basic),
        pos("b", Ty::Basic),
        kwonly("left_open", Ty::Any, Lit::Bool(false)),
        kwonly("right_open", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        wrap(
            c,
            c.core.interval(
                &a.expr(c, 0)?,
                &a.expr(c, 1)?,
                flag(a.value(2), "left_open")?,
                flag(a.value(3), "right_open")?,
            )?,
        )
    },
);

pub static BUILD: Op = Op::function(
    "native._set_build",
    "sympy_bela.ext.native._set_build",
    &[pos("kind", Ty::Str), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let name = c
            .string_value(&a.value(0))
            .ok_or_else(|| Error::Type("expected a set constructor name".into()))?;
        let constructed = match (name.as_str(), a.varargs.as_slice()) {
            ("as_set", [value]) => set(c, value)?,
            ("FiniteSet", _) => c.core.finite_set(
                a.varargs
                    .iter()
                    .map(|v| element(c, v))
                    .collect::<Result<_>>()?,
                true,
            )?,
            ("Range", _) => {
                let mut bounds = a.varargs_exprs(c)?;
                if bounds.len() == 1 {
                    bounds.insert(0, c.core.zero());
                }
                if bounds.len() == 2 {
                    bounds.push(c.core.one());
                }
                c.core.range_new(&bounds)?
            }
            (name @ ("rectangular" | "polar"), [left, right]) => {
                native::complex_region(c.core, set(c, left)?, set(c, right)?, name == "polar")?
            }
            (name, []) if let Some(set) = bela_sets::native_numbers::named(c.core, name)? => set,
            (name, []) => {
                let kind = match name {
                    "EmptySet" => Compound::EmptySet,
                    "UniversalSet" => Compound::UniversalSet,
                    "Integers" => Compound::Integers,
                    "Rationals" => Compound::Rationals,
                    "Reals" => Compound::Reals,
                    "Complexes" => Compound::Complexes,
                    _ => {
                        return Err(
                            Error::InvalidArgument(format!("unrecognized set: {name}")).into()
                        );
                    }
                };
                c.core.set_singleton(kind)
            }
            _ => return Err(Error::Type(format!("wrong arguments for {name}")).into()),
        };
        wrap(c, constructed)
    },
);

pub static APPLY: Op = Op::function(
    "native._set_apply",
    "sympy_bela.ext.native._set_apply",
    &[
        pos("receiver", Ty::Any),
        pos("operation", Ty::Str),
        varargs("args", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let s = set(c, &a.value(0))?;
        let action = c
            .string_value(&a.value(1))
            .ok_or_else(|| Error::Type("expected a set operation name".into()))?;
        let args = a.varargs.as_slice();
        let one = || {
            if let [arg] = args {
                Ok(arg)
            } else {
                Err(Error::Type(format!("{action} expects one argument")))
            }
        };
        let none = || {
            if args.is_empty() {
                Ok(())
            } else {
                Err(Error::Type(format!("{action} expects no arguments")))
            }
        };
        let res = |e| wrap(c, e);
        use Operation as O;
        use Predicate as P;
        let op = match action.as_str() {
            "union" => Some(O::Union),
            "intersection" => Some(O::Intersection),
            "difference" => Some(O::Difference),
            "symmetric_difference" => Some(O::SymmetricDifference),
            "complement_within" => Some(O::ComplementWithin),
            "cartesian_product" => Some(O::CartesianProduct),
            _ => None,
        };
        if let Some(op) = op {
            return res(native::operation(
                c.core,
                op,
                &s,
                args.iter().map(|a| set(c, a)).collect::<Result<_>>()?,
            )?);
        }
        let predicate = match action.as_str() {
            "is_empty" => Some((P::Empty, false)),
            "is_finite" => Some((P::Finite, false)),
            "is_open" => Some((P::Open, false)),
            "is_closed" => Some((P::Closed, false)),
            "is_subset" => Some((P::Subset, true)),
            "is_superset" => Some((P::Superset, true)),
            "is_proper_subset" => Some((P::ProperSubset, true)),
            "is_proper_superset" => Some((P::ProperSuperset, true)),
            "is_disjoint" => Some((P::Disjoint, true)),
            _ => None,
        };
        if let Some((test, binary)) = predicate {
            let other = if binary {
                Some(set(c, one()?)?)
            } else {
                none()?;
                None
            };
            return Ok(
                native::predicate(c.core, test, &s, other.as_ref())?.map_or_else(
                    || crate::unknown::value(format!("set predicate {action}"), None),
                    Value::Bool,
                ),
            );
        }
        match action.as_str() {
            "contains" => Ok(Value::Expr(native::membership(
                c.core,
                &s,
                &element(c, one()?)?,
            )?)),
            "in" => Ok(Value::Bool(native::membership_bool(
                c.core,
                &s,
                &element(c, one()?)?,
            )?)),
            "add" | "multiply" | "multiply_left" => {
                let other = one()?;
                if action != "add"
                    && let Ok(other_set) = set(c, other)
                {
                    let (left, right) = if action == "multiply_left" {
                        (other_set, s)
                    } else {
                        (s, other_set)
                    };
                    return res(native::operation(
                        c.core,
                        O::CartesianProduct,
                        &left,
                        vec![right],
                    )?);
                }
                if action == "add" && set(c, other).is_ok() {
                    return Err(
                        Error::Type("set + set is undefined; use | for union".into()).into(),
                    );
                }
                res(native_image::affine_transform(
                    c.core,
                    &s,
                    &element(c, other)?,
                    action != "add",
                )?)
            }
            "iter" => {
                none()?;
                Ok(match native_image::image_iter(&s)? {
                    Some(mut iter) => {
                        Value::iter(move || Ok(iter.next().transpose()?.map(Value::Expr)))
                    }
                    None => Value::None,
                })
            }
            "cartesian_power" => {
                let value = one()?;
                if matches!(value, Value::Bool(_)) {
                    return Err(Error::Type("Cartesian power needs an integer".into()).into());
                }
                let order = usize::try_from(c.index(value, "n")?).map_err(|_| {
                    Error::InvalidArgument("Cartesian power needs a nonnegative integer".into())
                })?;
                res(native::cartesian_power(c.core, &s, order)?)
            }
            "power_set" => {
                none()?;
                res(c.core.set_rebuild(Compound::PowerSet, vec![s])?)
            }
            "infimum" | "supremum" | "minimum" | "maximum" => {
                none()?;
                Ok(Value::Expr(native::extremum(
                    c.core,
                    &s,
                    matches!(action.as_str(), "infimum" | "minimum"),
                    matches!(action.as_str(), "minimum" | "maximum"),
                )?))
            }
            "measure" => {
                none()?;
                Ok(Value::Expr(c.core.set_measure(&s)?))
            }
            "boundary" => {
                none()?;
                res(c.core.set_boundary(&s)?)
            }
            "closure" => {
                none()?;
                res(c.core.set_closure(&s)?)
            }
            "interior" => {
                none()?;
                res(c.core.set_interior(&s)?)
            }
            "start" | "end" | "is_left_open" | "is_right_open" => {
                none()?;
                let iv = c
                    .core
                    .iv(&s)
                    .ok_or_else(|| Error::Type("interval properties require an Interval".into()))?;
                Ok(match action.as_str() {
                    "start" => Value::Expr(iv.start),
                    "end" => Value::Expr(iv.end),
                    "is_left_open" => Value::Bool(iv.lo),
                    _ => Value::Bool(iv.ro),
                })
            }
            "expression" => {
                none()?;
                Ok(Value::Expr(s))
            }
            _ => {
                Err(Error::InvalidArgument(format!("unrecognized set operation: {action}")).into())
            }
        }
    },
);

pub static IMAGE: Op = Op::function(
    "native._set_image",
    "sympy_bela.ext.native._set_image",
    &[pos("set", Ty::Any), pos("map", Ty::Any)],
    Ty::Any,
    |c, a| {
        let s = set(c, &a.value(0))?;
        let f = a.value(1);
        if let Value::Expr(lambda) = &f
            && bela_core::lambda::is_lambda(lambda)
        {
            return wrap(
                c,
                native_image::image_from_lambda(c.core, &s, &c.core.import(lambda)?)?,
            );
        }
        let bases = native_image::factors(c.core, &s)?;
        let args = native_image::placeholders(c.core, bases.len())?;
        let body = c
            .host
            .call(&f, args.iter().cloned().map(Value::Expr).collect())?;
        let body = element(c, &body)?;
        wrap(c, native_image::image(c.core, bases, &args, &body)?)
    },
);

pub static TO_CONDITION: Op = Op::function(
    "native._set_to_condition",
    "sympy_bela.ext.native._set_to_condition",
    &[pos("set", Ty::Any), pos("element", Ty::Any)],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(native_image::to_condition(
            c.core,
            &set(c, &a.value(0))?,
            &element(c, &a.value(1))?,
        )?))
    },
);

crate::register_ops! { INTERVAL, BUILD, APPLY, IMAGE, TO_CONDITION }

//! Set functional policies shared by Python and standalone C callers.
use bela_sets::prelude::PowersetContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::{Compound, Error};

macro_rules! binary {
    ($id:ident, $name:literal, $arg:literal, $function:expr) => {
        pub static $id: Op = Op::method(
            concat!("Set.", $name),
            concat!("sympy.sets.sets.Set.", $name),
            "Set",
            &[pos("self", Ty::Basic), pos($arg, Ty::Any)],
            Ty::Any,
            $function,
        )
        .borrow_objects();
    };
}

binary!(SET_UNION, "union", "other", |ctx, a| construct(
    ctx,
    a,
    Compound::Union,
    false
));
binary!(SET_INTERSECTION, "intersection", "other", |ctx, a| {
    dispatch(ctx, a, "intersect", super::set_intersect)
});
binary!(
    SET_COMPLEMENT,
    "complement",
    "universe",
    |ctx, a| construct(ctx, a, Compound::Complement, true)
);
binary!(
    SET_SYMMETRIC_DIFFERENCE,
    "symmetric_difference",
    "other",
    |ctx, a| construct(ctx, a, Compound::SymmetricDifference, false)
);
binary!(SET_IS_DISJOINT, "is_disjoint", "other", |ctx, a| {
    let intersection = dispatch(ctx, a, "intersect", super::set_intersect)?;
    Ok(Value::Bool(ctx.host.eq(
        &intersection,
        &Value::Expr(ctx.core.set_singleton(Compound::EmptySet)),
    )?))
});
binary!(SET_ISDISJOINT, "isdisjoint", "other", |ctx, a| dispatch(
    ctx,
    a,
    "is_disjoint",
    |ctx, a| SET_IS_DISJOINT.run(ctx, a)
));
binary!(SET_IS_SUBSET, "is_subset", "other", |ctx, a| subset(
    ctx, a, false, false
));
binary!(SET_ISSUBSET, "issubset", "other", |ctx, a| dispatch(
    ctx,
    a,
    "is_subset",
    |ctx, a| subset(ctx, a, false, false)
));
binary!(
    SET_IS_PROPER_SUBSET,
    "is_proper_subset",
    "other",
    |ctx, a| subset(ctx, a, false, true)
);
binary!(SET_IS_SUPERSET, "is_superset", "other", |ctx, a| subset(
    ctx, a, true, false
));
binary!(SET_ISSUPERSET, "issuperset", "other", |ctx, a| dispatch(
    ctx,
    a,
    "is_superset",
    |ctx, a| subset(ctx, a, true, false)
));
binary!(
    SET_IS_PROPER_SUPERSET,
    "is_proper_superset",
    "other",
    |ctx, a| subset(ctx, a, true, true)
);
binary!(SET_CONTAINS, "contains", "other", contains);

pub static SET_POWERSET: Op = Op::method(
    "Set.powerset",
    "sympy.sets.sets.Set.powerset",
    "Set",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |ctx, a| {
        let s = a.value(0);
        if ctx.host.set_member_override(&s, "_eval_powerset")? {
            return ctx
                .host
                .call_method_preserving(&s, "_eval_powerset", vec![], vec![]);
        }
        Ok(Value::Expr(ctx.core.set_powerset(&a.expr(ctx, 0)?)?))
    },
)
.borrow_objects();
pub static UNION_IS_SUBSET: Op = Op::method(
    "Union.is_subset",
    "sympy.sets.sets.Union.is_subset",
    "Union",
    &[pos("self", Ty::Basic), pos("other", Ty::Any)],
    Ty::Any,
    |ctx, a| subset(ctx, a, false, false),
)
.borrow_objects();

fn dispatch(
    ctx: &Ctx<'_>,
    a: &Args,
    name: &str,
    default: impl FnOnce(&Ctx<'_>, &Args) -> Result<Value>,
) -> Result<Value> {
    let s = a.value(0);
    if ctx.host.overrides(&s, name) {
        ctx.host
            .call_method_preserving(&s, name, vec![a.value(1)], vec![])
    } else {
        default(ctx, a)
    }
}

fn construct(ctx: &Ctx<'_>, a: &Args, kind: Compound, reverse: bool) -> Result<Value> {
    let s = a.expr(ctx, 0)?;
    let value = a.value(1);
    let other = match kind {
        Compound::Complement => {
            if ctx.host.type_name(&value) == "NoneType" {
                return Err(crate::NativeError::Sympify {
                    value: Value::None,
                    message: "SympifyError: None".into(),
                });
            }
            let e = ctx.strict_sympify(&value)?;
            if !bela_core::set_node::is_set(&e) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'is_subset'",
                    bela_core::order::class_name(&e)
                ))
                .into());
            }
            e
        }
        Compound::SymmetricDifference => {
            if ctx
                .host
                .set_member_override(&value, "_symmetric_difference")?
            {
                return ctx.host.call_method_preserving(
                    &value,
                    "_symmetric_difference",
                    vec![a.value(0)],
                    vec![],
                );
            }
            if !ctx.host.instance_of(&value, &Value::Class("Set".into()))? {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute '_symmetric_difference'",
                    ctx.host.type_name(&value)
                ))
                .into());
            }
            ctx.strict_sympify(&value)?
        }
        _ => {
            let normalized = match value {
                v @ (Value::None | Value::List(_) | Value::Dict(_)) => v,
                v => ctx.sympify(&v)?,
            };
            if matches!(&normalized, Value::List(_) | Value::Dict(_)) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'func'",
                    ctx.host.type_name(&normalized)
                ))
                .into());
            }
            super::set_operand(ctx, normalized)?
        }
    };
    let elements = if reverse {
        vec![other, s]
    } else {
        vec![s, other]
    };
    Ok(Value::Expr(ctx.core.set_new(
        kind,
        elements,
        bela_core::parameters::evaluate(),
    )?))
}

fn subset(ctx: &Ctx<'_>, a: &Args, reverse: bool, proper: bool) -> Result<Value> {
    let s = a.expr(ctx, 0)?;
    let other = a.value(1);
    // These methods check isinstance, not sympify(other). Preserve the raw
    // operand's spelling and do not accidentally accept strings/containers.
    if !ctx.host.instance_of(&other, &Value::Class("Set".into()))? {
        return Err(Error::InvalidArgument(format!(
            "Unknown argument '{}'",
            ctx.host.to_str(&other)?
        ))
        .into());
    }
    let o = ctx.strict_sympify(&other)?;
    if proper && ctx.host.eq(&Value::Expr(s.clone()), &other)? {
        return Ok(Value::Bool(false));
    }
    let (lhs, rhs) = if reverse { (&o, &s) } else { (&s, &o) };
    // Delegation in the superset spelling is observable for user overrides.
    if reverse && ctx.host.overrides(&other, "is_subset") {
        return ctx
            .host
            .call_method_preserving(&other, "is_subset", vec![a.value(0)], vec![]);
    }
    if proper && !reverse && ctx.host.overrides(&a.value(0), "is_subset") {
        return ctx
            .host
            .call_method_preserving(&a.value(0), "is_subset", vec![other], vec![]);
    }
    Ok(ctx
        .core
        .set_is_subset(lhs, rhs)?
        .map(Value::Bool)
        .unwrap_or(Value::None))
}

fn contains(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.expr(ctx, 0)?;
    let x = ctx.strict_sympify(&a.value(1))?;
    if ctx.host.set_member_override(&a.value(0), "_contains")? {
        let result = ctx.host.call_method(
            &a.value(0),
            "_contains",
            vec![Value::Expr(x.clone())],
            vec![],
        )?;
        return match result {
            Value::None => Ok(Value::Expr(
                ctx.core.set_unevaluated(Compound::Contains, vec![x, s])?,
            )),
            Value::Bool(b) => Ok(Value::Expr(ctx.core.boolean(b))),
            result => {
                // SymPy's tfn[c] hashes before comparing its true/false keys.
                // Preserve unhashable errors and avoid unrelated user __eq__ calls.
                let keys = [true, false]
                    .into_iter()
                    .flat_map(|b| {
                        let output = Value::Expr(ctx.core.boolean(b));
                        [(Value::Bool(b), output.clone()), (output.clone(), output)]
                    })
                    .collect();
                if let Some(found) = ctx.host.mapping_get(&Value::Dict(keys), &result)? {
                    return Ok(found.unwrap_or(result));
                }
                let hash = ctx.host.hash_value(&result)?;
                for b in [true, false] {
                    for key in [Value::Bool(b), Value::Expr(ctx.core.boolean(b))] {
                        if hash == ctx.host.hash_value(&key)? && ctx.host.eq(&result, &key)? {
                            return Ok(Value::Expr(ctx.core.boolean(b)));
                        }
                    }
                }
                Ok(result)
            }
        };
    }
    Ok(Value::Expr(ctx.core.set_contains(&s, &x)?))
}

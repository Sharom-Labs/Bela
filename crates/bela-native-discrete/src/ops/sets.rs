//! `sympy.sets`: `Range.__bool__`, `Interval.open`/`Lopen`/`Ropen`,
//! `Set.intersect`.
//!
//! The truth of a range is the engine's (`Context::range_nonnull`), the
//! same one C's truth conversion of a `Range` value uses: pinned master's
//! rule (the adopted #30589 cancellation safety), where the endpoints not
//! known infinite are assumed finite.
use bela_sets::prelude::ByNameContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

pub mod functional;
pub mod relational;
pub use functional::*;
pub use relational::*;

/// Constructor prerequisite: normalized native arguments plus runtime class
/// allocation. Constructors are outside the pinned public-method denominator.
pub static INTERVAL_NEW: Op = Op::method(
    "Interval.__new__",
    "sympy.sets.sets.Interval.__new__",
    "Interval",
    &[
        pos("cls", Ty::Any),
        pos("start", Ty::Any),
        pos("end", Ty::Any),
        opt("left_open", Ty::Any, Lit::Bool(false)),
        opt("right_open", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let values = (1..5)
            .map(|i| {
                let value = a.value(i);
                if value.is_none() {
                    return Err(NativeError::Sympify {
                        value,
                        message: "SympifyError: None".into(),
                    });
                }
                ctx.strict_sympify(&value)
            })
            .collect::<Result<Vec<_>>>()?;
        let expression = ctx
            .core
            .set_new(bela_core::Compound::Interval, values, true)?;
        let class = a.value(0);
        if matches!(
            expression.node(),
            bela_core::Node::Compound(bela_core::Compound::Interval, _)
        ) && !ctx
            .host
            .same_object(&class, &Value::Class("Interval".into()))
        {
            ctx.host.allocate_set_class(&class, &expression)
        } else {
            Ok(Value::Expr(expression))
        }
    },
)
.borrow_objects();

pub static RANGE_BOOL: Op = Op::method(
    "Range.__bool__",
    "sympy.sets.fancysets.Range.__bool__",
    "Range",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    range_bool,
);

/// `bool(Range(...))`: False for a range known to be null, True for one
/// known not to be, and `ValueError` when undecided.
fn range_bool(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = a.expr(ctx, 0)?;
    // C dispatches on the name: another receiver lacks the method.
    if !matches!(
        r.node(),
        bela_core::Node::Compound(bela_core::Compound::Range, _)
    ) {
        // `Range.__bool__` reads `self.start` first.
        return Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'start'",
            ctx.host.type_name(&a.value(0))
        ))
        .into());
    }
    Ok(Value::Bool(ctx.core.range_nonnull(&r)?))
}

macro_rules! interval_constructor {
    ($stat:ident, $name:literal, $left:literal, $right:literal) => {
        pub static $stat: Op = Op::method(
            concat!("Interval.", $name),
            concat!("sympy.sets.sets.Interval.", $name),
            "Interval",
            &[pos("cls", Ty::Any), pos("a", Ty::Any), pos("b", Ty::Any)],
            Ty::Any,
            |ctx, a| interval_with(ctx, a, $left, $right),
        )
        .classmethod();
    };
}

interval_constructor!(INTERVAL_OPEN, "open", true, true);
interval_constructor!(INTERVAL_LOPEN, "Lopen", true, false);
interval_constructor!(INTERVAL_ROPEN, "Ropen", false, true);

/// `cls(a, b, left_open, right_open)`: the host's class called (a
/// subclass's own constructor runs), natively `Interval(...)`.
fn interval_with(ctx: &Ctx<'_>, a: &Args, left: bool, right: bool) -> Result<Value> {
    let cls = a.value(0);
    let args = vec![
        a.value(1),
        a.value(2),
        Value::Bool(left),
        Value::Bool(right),
    ];
    // A host class other than `Interval` itself (a subclass's own
    // constructor runs); `Interval` is the native constructor below.
    if !matches!(cls, Value::Class(_) | Value::Str(_))
        && !ctx.host.eq(&cls, &Value::Class("Interval".into()))?
    {
        return ctx.host.call(&cls, args);
    }
    // `Interval.__new__`: each argument by `_sympify`.
    let xs = vec![
        ctx.strict_sympify(&args[0])?,
        ctx.strict_sympify(&args[1])?,
        ctx.core.boolean(left),
        ctx.core.boolean(right),
    ];
    Ok(Value::Expr(ctx.core.set_new(
        bela_core::Compound::Interval,
        xs,
        true,
    )?))
}

pub static SET_INTERSECT: Op = Op::method(
    "Set.intersect",
    "sympy.sets.sets.Set.intersect",
    "Set",
    &[pos("self", Ty::Basic), pos("other", Ty::Any)],
    Ty::Any,
    set_intersect,
);

/// `Set.intersect(self, other)`: `Intersection(self, other)`, whose
/// `list(ordered(set(_sympify(args))))` sympifies the items of the
/// argument tuple without `strict` (a Python `set` becomes a `FiniteSet`,
/// a string is parsed), then refuses an unhashable item (`set(...)`) and
/// `None` (no `func` to order it by).
fn set_intersect(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let s = a.expr(ctx, 0)?;
    let other = set_operand(ctx, a.value(1))?;
    let k = bela_sets::set_class("Intersection").expect("a set class");
    let evaluate = bela_core::parameters::evaluate();
    Ok(Value::Expr(ctx.core.set_new(
        k,
        vec![s, other],
        evaluate,
    )?))
}

/// Common constructor operand normalization, including container/hash errors.
fn set_operand(ctx: &Ctx<'_>, value: Value) -> Result<bela_core::Expr> {
    let other = match value {
        Value::None => {
            return Err(NativeError::Core(Error::Attribute(
                "'NoneType' object has no attribute 'func'".into(),
            )));
        }
        // `sympify` keeps a list (or dict) a list, which `set()` refuses.
        v @ (Value::List(_) | Value::Dict(_)) => v,
        v => ctx.sympify(&v)?,
    };
    let other = match other {
        Value::None => {
            return Err(
                Error::Attribute("'NoneType' object has no attribute 'func'".into()).into(),
            );
        }
        Value::Expr(e) => e,
        v @ (Value::List(_) | Value::Dict(_)) => {
            let t = ctx.host.type_name(&v);
            return Err(NativeError::Core(Error::Type(format!(
                "cannot use '{t}' as a set element (unhashable type: '{t}')"
            ))));
        }
        v => ctx.convert(&v)?,
    };
    Ok(other)
}

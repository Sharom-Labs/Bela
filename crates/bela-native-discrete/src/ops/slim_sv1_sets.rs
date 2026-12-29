//! SV1 set transport. Mathematical operations remain in the frozen kernel.
use crate::Value;
use crate::op::{Lit, Op, Ty, opt, pos};
use bela_core::expr::{Compound, Node, Special};
use bela_core::{Error, Expr};
use bela_sets::RangeSlice;
use bela_sets::prelude::ConditionContext as _;
use bela_sets::prelude::DisjointContext as _;
use bela_sets::prelude::PowersetContext as _;
use bela_sets::prelude::PropsContext as _;
use bela_sets::prelude::RangeContext as _;
use bela_sets::prelude::RangeSliceContext as _;
use bela_sets::prelude::SubsetContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

pub static SV1_SET_EXPR: Op = Op::function(
    "slim_sv1_set_expr",
    "sympy_bela._runtime.slim_sv1_set_expr",
    &[
        pos("op", Ty::Str),
        pos("s", Ty::Basic),
        opt("other", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        let s = a.expr(c, 1)?;
        let other = a.opt_expr(c, 2)?;
        let need = || {
            other
                .as_ref()
                .ok_or_else(|| Error::InvalidArgument(format!("{op} needs an argument")))
        };
        let value = match op.as_str() {
            "contains" => {
                let o = need()?;
                c.detached(|| c.core.set_contains(&s, o))?
            }
            "inf" => c.detached(|| c.core.set_inf(&s))?,
            "sup" => c.detached(|| c.core.set_sup(&s))?,
            "measure" => c.detached(|| c.core.set_measure(&s))?,
            "boundary" => c.detached(|| c.core.set_boundary(&s))?,
            "closure" => c.detached(|| c.core.set_closure(&s))?,
            "interior" => c.detached(|| c.core.set_interior(&s))?,
            "as_relational" => {
                let o = need()?;
                c.detached(|| c.core.set_as_relational(&s, o))?
            }
            "size" => c.detached(|| c.core.range_size(&s))?,
            "reversed" => c.detached(|| c.core.range_reversed(&s))?,
            "as_set" => c.detached(|| c.core.as_set(&s))?,
            "rewrite_union" => c.detached(|| c.core.disjoint_union_as_union(&s))?,
            "powerset" => c.detached(|| c.core.set_powerset(&s))?,
            "condition_of_set" => c.detached(|| c.core.condition_set_set_condition(&s))?,
            _ => return Err(Error::InvalidArgument(format!("unknown set operation {op}")).into()),
        };
        // SymPy deliberately returns a Python int for these literal zero
        // measures, not Integer(0). C retains that scalar distinction too.
        if op == "measure" && value.is_zero() && c.core.set_measure_is_literal_zero(&s) {
            Ok(Value::int(0))
        } else {
            Ok(Value::Expr(value))
        }
    },
);
pub static SV1_SET_BOOL: Op = Op::function(
    "slim_sv1_set_bool",
    "sympy_bela._runtime.slim_sv1_set_bool",
    &[
        pos("op", Ty::Str),
        pos("s", Ty::Basic),
        opt("other", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let op = c.string(&a.value(0), "op")?;
        if op == "in" && c.host.set_member_override(&a.value(1), "_contains")? {
            // A set defined in Python answers for itself.
            let answer = c.host.call_method(&a.value(1), "contains", vec![a.value(2)], vec![])?;
            return match &answer {
                Value::Expr(e) if matches!(e.node(), Node::Special(Special::True)) => {
                    Ok(Value::Bool(true))
                }
                Value::Expr(e) if matches!(e.node(), Node::Special(Special::False)) => {
                    Ok(Value::Bool(false))
                }
                Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Contains, _)) => {
                    Err(Error::Type("did not evaluate to a bool: None".into()).into())
                }
                _ => {
                    let shown = c.host.to_str(&answer)?;
                    Err(Error::Type(format!("did not evaluate to a bool: {shown}")).into())
                }
            };
        }
        let s = a.expr(c, 1)?;
        let other: Option<Expr> = a.opt_expr(c, 2)?;
        let need = || {
            other
                .as_ref()
                .ok_or_else(|| Error::InvalidArgument(format!("{op} needs an argument")))
        };
        let result = match op.as_str() {
            "is_subset" => {
                let o = need()?;
                c.detached(|| c.core.set_is_subset(&s, o))?
            }
            "is_proper_subset" => {
                let o = need()?;
                c.detached(|| c.core.set_is_proper_subset(&s, o))?
            }
            "is_empty" => c.detached(|| c.core.set_is_empty(&s))?,
            "is_finite_set" => c.detached(|| c.core.set_is_finite_set(&s))?,
            "is_open" => c.detached(|| c.core.set_is_open(&s))?,
            "is_closed" => c.detached(|| c.core.set_is_closed(&s))?,
            "in" => {
                let o = need()?;
                Some(c.detached(|| c.core.set_in(&s, o))?)
            }
            _ => return Err(Error::InvalidArgument(format!("unknown set predicate {op}")).into()),
        };
        Ok(result.map(Value::Bool).unwrap_or(Value::None))
    },
);
pub static SV1_RANGE_SLICE: Op = Op::function(
    "slim_sv1_range_slice",
    "sympy_bela._runtime.slim_sv1_range_slice",
    &[pos("s", Ty::Basic), pos("i", Ty::Any)],
    Ty::Expr,
    |c, a| {
        let range = a.expr(c, 0)?;
        let Value::Slice(slice) = a.value(1) else {
            return Err(Error::Type("expected a slice".into()).into());
        };
        let spec = match c.core.range_slice_len(&range)? {
            Some(None) => RangeSlice::Finite(0.into(), 0.into(), 1.into()),
            Some(Some(len)) => {
                let (start, stop, step) = slice.indices(c, &len)?;
                RangeSlice::Finite(start, stop, step)
            }
            None => {
                let index = |v: &Value| -> crate::Result<_> {
                    if v.is_none() || c.host.same_object(v, &Value::None) {
                        Ok(None)
                    } else {
                        Ok(Some(c.host.index_integer(v)?.to_big()))
                    }
                };
                // The infinite path's old order is start, stop, step; unlike
                // finite slice.indices, it must not pre-coerce the step.
                RangeSlice::Infinite(
                    index(&slice.start)?,
                    index(&slice.stop)?,
                    index(&slice.step)?,
                )
            }
        };
        Ok(Value::Expr(c.core.range_getitem_slice(&range, spec)?))
    },
);
pub static SV1_POWER_SET_ITER: Op = Op::function(
    "slim_sv1_power_set_iter",
    "sympy_bela._runtime.slim_sv1_power_set_iter",
    &[pos("elements", Ty::Any)],
    Ty::Any,
    |_, a| Ok(power_set_iter(a.value(0))),
);

pub fn power_set_iter(elements: Value) -> Value {
    let mut inner = bela_sets::powerset::PowerSetIter::new();
    let mut started = false;
    let mut pending = std::collections::VecDeque::new();
    Value::iter(move || {
        crate::iter_ctx(|c| {
            if !started {
                started = true;
                return Ok(Some(Value::Expr(inner.start(c.core))));
            }
            loop {
                if let Some(subset) = pending.pop_front() {
                    return Ok(Some(Value::Expr(subset)));
                }
                // Keep iter(elements) lazy and repeat it as the old view did:
                // no iterator callback is made before yielding EmptySet.
                let iterator = crate::object::iter::of(c, &elements)?;
                let Some(element) = c.host.next_item(&iterator)? else {
                    return Ok(None);
                };
                pending.extend(inner.push(c.core, &c.convert(&element)?)?);
            }
        })
    })
}
crate::register_ops! { SV1_SET_EXPR, SV1_SET_BOOL, SV1_RANGE_SLICE, SV1_POWER_SET_ITER }

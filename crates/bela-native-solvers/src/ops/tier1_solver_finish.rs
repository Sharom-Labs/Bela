//! ODE constants/infinitesimal verification, PDE solving and numeric roots.
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
use crate::runtime_object::RuntimeObject;
use crate::bind::Args;
use crate::context::Items;
use crate::{Ctx, NativeError, Result, Value};
use std::sync::Arc;
use bela_core::{Compound, Error, Expr, Node};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
use bela_ode::ode;
use bela_ode::pde::PdeAllValue;
use bela_pde::{PdeAnswer, Solutions};
use bela_solvers::nsolve::NsolveArgs;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

fn optional(c: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    if v.is_none() {
        Ok(None)
    } else {
        c.sympify_expr(v).map(Some)
    }
}
fn unsigned(c: &Ctx<'_>, v: &Value, name: &str) -> Result<usize> {
    usize::try_from(c.index(v, name)?)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()).into())
}
fn iterable(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if matches!(v, Value::Str(_) | Value::Dict(_)) || crate::object::dict::of(v).is_some() {
        return Ok(false);
    }
    if matches!(v, Value::Foreign(_))
        && (c
            .host
            .instance_of(v, &Value::Class("builtins.str".into()))?
            || c.host
                .instance_of(v, &Value::Class("builtins.dict".into()))?)
    {
        return Ok(false);
    }
    if let Some(flag) = c.host.optional_attribute(v, "_iterable")? {
        return c.truthy(&flag);
    }
    Ok(crate::object::list::of(v).is_some()
        || crate::object::set::of(v).is_some()
        || c.host.iterable(v)?)
}
fn expressions(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    crate::context::readers::list(c, v)?
        .iter()
        .map(|e| c.sympify_expr(e))
        .collect()
}

pub static GET_NUMBERED_CONSTANTS: Op = Op::function(
    "get_numbered_constants",
    "sympy.solvers.ode.ode.get_numbered_constants",
    &[
        pos("eq", Ty::Any),
        opt("num", Ty::Any, Lit::Int(1)),
        opt("start", Ty::Any, Lit::Int(1)),
        opt("prefix", Ty::Any, Lit::Str("C")),
    ],
    Ty::Any,
    |c, a| {
        let eq = a.value(0);
        let eqs = if iterable(c, &eq)? {
            expressions(c, &eq)?
        } else if matches!(eq, Value::Expr(_)) || c.host.is_expression(&eq)? {
            vec![c.sympify_expr(&eq)?]
        } else {
            return Err(Error::InvalidArgument(format!(
                "Expected Expr or iterable but got {}",
                c.host.to_str(&eq)?
            ))
            .into());
        };
        let num = c.host.index_integer(&a.value(1))?;
        let prefix = c
            .string_value(&a.value(3))
            .ok_or_else(|| Error::Type("prefix must be str".into()))?;
        let values = ode::problem::numbered_constants(
            c.core,
            &eqs,
            &prefix,
            &num,
            a.value(2),
            |index| c.host.to_str(index),
            |index, step| {
                crate::raw_ops::binary(c, crate::Arith::Add, index, &Value::Int(step.clone()))
            },
        )?;
        Ok(match values {
            ode::problem::NumberedConstants::One(value) => Value::Expr(value),
            ode::problem::NumberedConstants::Many(values) => {
                Value::Tuple(values.into_iter().map(Value::Expr).collect())
            }
        })
    },
);
pub static CHECKINFSOL: Op = Op::function(
    "checkinfsol",
    "sympy.solvers.ode.ode.checkinfsol",
    &[
        pos("eq", Ty::Any),
        pos("infinitesimals", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let eq = c.sympify_expr(&a.value(0))?;
        let func = optional(c, &a.value(2))?;
        let order = if a.value(3).is_none() {
            None
        } else {
            Some(unsigned(c, &a.value(3), "order")?)
        };
        let check = c.detached(|| {
            ode::lie_group::InfinitesimalCheck::prepare(c.core, &eq, func.as_ref(), order)
        })?;
        let key = |name| {
            c.core.apply(
                &bela_core::function::FunctionHead::undefined(name, &[])?,
                &[check.variable().clone(), check.function().clone()],
            )
        };
        let (xi, eta) = (Value::Expr(key("xi")?), Value::Expr(key("eta")?));
        let mut pairs = Vec::new();
        for sol in crate::context::readers::list(c, &a.value(1))? {
            pairs.push((
                c.sympify_expr(&c.host.item_object(c, &sol, &xi)?)?,
                c.sympify_expr(&c.host.item_object(c, &sol, &eta)?)?,
            ));
        }
        let result = c.detached(|| check.check(c.core, &pairs))?;
        Ok(Value::List(
            result
                .into_iter()
                .map(|(ok, residual)| Value::Tuple(vec![Value::Bool(ok), Value::Expr(residual)]))
                .collect(),
        ))
    },
);
/// A typed exception value used in pdsolve's per-hint result dictionary.
fn exception(error: Error) -> Value {
    let error = NativeError::Core(error);
    let name = crate::exception_class(&error).unwrap_or("RuntimeError");
    let message = crate::error::error_message(&error);
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: format!("builtins.{name}"),
        fields: vec![("args".into(), Value::Tuple(vec![Value::str(&message)]))],
        text: Some(message),
        original: None,
    }))
}
/// The items of `ics`, one of the keywords SymPy's `pdsolve` hands on.
fn initial_data(c: &Ctx<'_>, a: &Args) -> Result<Vec<(Expr, Expr)>> {
    let Some((_, ics)) = a.varkw.iter().find(|(name, _)| name == "ics") else {
        return Ok(vec![]);
    };
    if ics.is_none() {
        return Ok(vec![]);
    }
    match c.items(ics)? {
        Some(Items::Mapping(pairs)) => pairs
            .iter()
            .map(|(k, v)| Ok((c.sympify_expr(k)?, c.sympify_expr(v)?)))
            .collect(),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'items'",
            c.host.type_name(ics)
        ))
        .into()),
    }
}
pub static PDSOLVE: Op = Op::function(
    "pdsolve",
    "sympy.solvers.pde.pdsolve",
    &[
        pos("eq", Ty::Any),
        opt("func", Ty::Any, Lit::None),
        opt("hint", Ty::Any, Lit::Str("default")),
        opt("dict", Ty::Any, Lit::Bool(false)),
        opt("solvefun", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let eq = c.sympify_expr(&a.value(0))?;
        let func = optional(c, &a.value(1))?;
        let hint = c
            .string_value(&a.value(2))
            .ok_or_else(|| Error::Type("hint must be str".into()))?;
        let solvefun = a.value(4);
        let applied = if c.truthy(&solvefun)? {
            c.sympify_expr(&c.call_value(&solvefun, vec![Value::Expr(c.core.symbol("x"))])?)?
        } else {
            c.core.apply(
                &bela_core::function::FunctionHead::undefined("F", &[])?,
                &[c.core.symbol("x")],
            )?
        };
        let Node::Apply(head, _) = applied.node() else {
            return Err(Error::Type("solvefun must be a function".into()).into());
        };
        let ics = initial_data(c, a)?;
        Ok(
            match c
                .detached(|| bela_pde::pdsolve(c.core, &eq, func.as_ref(), &hint, head, &ics))?
            {
                PdeAnswer::Solutions(Solutions::One(sol)) => Value::Expr(sol),
                PdeAnswer::Solutions(Solutions::Several(all)) => {
                    Value::List(all.into_iter().map(Value::Expr).collect())
                }
                PdeAnswer::All(items) => Value::Dict(
                    items
                        .into_iter()
                        .map(|(key, value)| {
                            (
                                Value::str(&key),
                                match value {
                                    PdeAllValue::Sol(sol) => Value::Expr(sol),
                                    PdeAllValue::Hint(h) => {
                                        h.map(|h| Value::str(&h)).unwrap_or(Value::None)
                                    }
                                    PdeAllValue::Order(n) => Value::int(n as i64),
                                    PdeAllValue::Failed(e) => exception(e),
                                },
                            )
                        })
                        .collect(),
                ),
            },
        )
    },
);
fn equation(c: &Ctx<'_>, value: &Value) -> Result<Expr> {
    let e = c.sympify_expr(value)?;
    if let Node::Compound(Compound::Equality, args) = e.node() {
        Ok(c.core.sub(&args[0], &args[1])?)
    } else {
        Ok(e)
    }
}
pub static NSOLVE: Op = Op::function(
    "nsolve",
    "sympy.solvers.solvers.nsolve",
    &[
        varargs("args", Ty::Any),
        kwonly("dict", Ty::Any, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let get = |name: &str| {
            a.varkw
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        };
        if get("method").is_some() {
            return Err(Error::InvalidArgument("\nKeyword \"method\" should not be used in this context.  When using some\nmpmath solvers directly, the keyword \"method\" is used, but when using\nnsolve (and findroot) the keyword to use is \"solver\".".into()).into());
        }
        let default = Value::RuntimeObject(Arc::new(RuntimeObject {
            class: "mpmath.ctx_mp.MPContext".into(),
            fields: vec![("prec".into(), Value::int(53))],
            text: None,
            original: None,
        }));
        let context = c.host.module_value("mpmath", "mp", default)?;
        let precision = if let Some(dps) = get("prec") {
            let dps = c.index(&dps, "prec")?;
            ((dps as f64 + 1.0) * std::f64::consts::LOG2_10)
                .round_ties_even()
                .max(1.0) as i64
        } else {
            c.index(&c.host.get_attr(&context, "prec")?, "prec")?
        };
        let n = a.varargs.len();
        let (f, fargs, x0) = match a.varargs.as_slice() {
            [f, vars, x0] => {
                if iterable(c, vars)? && iterable(c, x0)? {
                    let (nv, nx) = (c.host.len_object(vars)?, c.host.len_object(x0)?);
                    if nv != nx {
                        return Err(Error::Type(format!(
                            "nsolve expected exactly {nv} guess vectors, got {nx}"
                        ))
                        .into());
                    }
                }
                (f.clone(), Some(vars.clone()), x0.clone())
            }
            [f, x0] => {
                if iterable(c, f)? {
                    return Err(Error::Type("nsolve expected 3 arguments, got 2".into()).into());
                }
                (f.clone(), None, x0.clone())
            }
            _ => {
                return Err(Error::Type(if n < 2 {
                    format!("nsolve expected at least 2 arguments, got {n}")
                } else {
                    format!("nsolve expected at most 3 arguments, got {n}")
                })
                .into());
            }
        };
        for name in ["J", "norm", "multidimensional"] {
            if get(name).is_some_and(|value| !value.is_none()) {
                return Err(Error::NotImplemented(format!("nsolve with {name}=")).into());
            }
        }
        let system = iterable(c, &f)?;
        let equations = if system {
            crate::context::readers::list(c, &f)?
                .iter()
                .map(|v| equation(c, v))
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![equation(c, &f)?]
        };
        let x0 = if iterable(c, &x0)? {
            expressions(c, &x0)?
        } else {
            vec![c.sympify_expr(&x0)?]
        };
        let fargs = fargs
            .map(|v| {
                if iterable(c, &v)? {
                    expressions(c, &v)
                } else {
                    Ok(vec![c.sympify_expr(&v)?])
                }
            })
            .transpose()?;
        let solver = get("solver")
            .filter(|v| !v.is_none())
            .map(|v| {
                c.string_value(&v)
                    .ok_or_else(|| NativeError::from(Error::Type("solver must be str".into())))
            })
            .transpose()?;
        let tol = get("tol")
            .filter(|v| !v.is_none())
            .map(|v| c.sympify_expr(&v))
            .transpose()?;
        let maxsteps = get("maxsteps")
            .filter(|v| !v.is_none())
            .map(|v| unsigned(c, &v, "maxsteps"))
            .transpose()?;
        let verify = get("verify")
            .map(|v| c.truthy(&v))
            .transpose()?
            .unwrap_or(true);
        let args = NsolveArgs {
            f: equations.clone(),
            fargs: fargs.clone(),
            x0,
            system,
            prec: precision,
            solver,
            tol,
            maxsteps,
            verify,
        };
        let roots = c.detached(|| c.core.nsolve(&args))?;
        if c.truthy(&a.value(1))? {
            let vars = if let Some(vars) = fargs {
                vars
            } else {
                c.core.free_symbols(&equations[0]).into_iter().collect()
            };
            return Ok(Value::List(vec![Value::Dict(
                vars.into_iter()
                    .zip(roots)
                    .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                    .collect(),
            )]));
        }
        Ok(if system {
            matrix_owner::values::from_arc(Arc::new((
                bela_core::matrix_data::Matrix::new(roots.len(), 1, roots),
                matrix_owner::MatrixClass::MutableDense,
            )))
        } else {
            Value::Expr(roots[0].clone())
        })
    },
);
crate::register_ops! { GET_NUMBERED_CONSTANTS,CHECKINFSOL,PDSOLVE,NSOLVE, }

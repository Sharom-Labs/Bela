//! `Basic.subs` with a function class: the shared `subs`'s host step
//! (`bela_native`'s `Host::subs_function`), which rebuilds applications
//! by calling the Python classes.

use std::collections::HashMap;

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_core::order::sympy_args;
use bela_core::{Compound, Expr, Node, Special, traverse};

use super::{node_isinstance, node_type_is, obj};
use crate::core::classes;
use crate::{Out, require};

fn is_function_class(o: &Bound<'_, PyAny>) -> PyResult<bool> {
    o.is_instance(&classes::function_class(o.py())?)
}

/// `e._subs(old, new)` where `old` is a function class (or `old` is `E`
/// and `new` a function class): `f(x).subs(f, g)`.
pub(crate) fn subs_function<'py>(
    e: &Bound<'py, PyAny>,
    old: &Bound<'py, PyAny>,
    new: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let e1 = classes::s(py, "Exp1")?;
    let new_fc = is_function_class(new)?;
    let exp_like = old.is(&classes::exp(py)?) || old.eq(&e1)?;
    function_step(e, old, new, new_fc, exp_like)
}

/// `f(x).subs(f, g)`: the applications of the function class `old`
/// rebuilt as applications of `new`. With `old` E or `exp`, `exp(x)` and
/// `E**x` become `new(x)` (or `new**x` for an expression `new`).
fn function_step<'py>(
    e: &Bound<'py, PyAny>,
    old: &Bound<'py, PyAny>,
    new: &Bound<'py, PyAny>,
    new_fc: bool,
    exp_like: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    let root = require(e)?;
    let exp = classes::exp(py)?;
    let pow = classes::pow(py)?;
    let mut memo: HashMap<Expr, Bound<'py, PyAny>> = HashMap::new();
    for n in traverse::post_order(std::slice::from_ref(&root)) {
        if bela_core::raw::as_function_class(&n).is_some() {
            // A class held as an argument: SymPy calls the unbound
            // `cls._subs(old, new)`.
            return Err(PyTypeError::new_err(
                "Basic._subs() missing 1 required positional argument: 'new'",
            ));
        }
        let nargs = sympy_args(&n);
        let mut changed = false;
        let mut args = Vec::with_capacity(nargs.len());
        for a in &nargs {
            match memo.get(a) {
                Some(v) => {
                    changed = true;
                    args.push(v.clone());
                }
                None => args.push(obj(py, a)?),
            }
        }
        let epow = matches!(n.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)))
            && node_isinstance(py, &n, &pow)?;
        if exp_like && (epow || node_type_is(py, &n, &exp)) {
            let x = args
                .last()
                .cloned()
                .ok_or_else(|| PyValueError::new_err("exp of nothing"))?;
            let r = if new_fc {
                new.call1((x,))?
            } else {
                new.pow(x, py.None())?
            };
            memo.insert(n, r);
        } else if node_type_is(py, &n, old) && crate::core::function::accepts(new, args.len())? {
            memo.insert(n, new.call1(PyTuple::new(py, args)?)?);
        } else if changed {
            let orig = PyList::new(py, nargs.iter().map(|a| Out(a.clone())))?;
            if matches!(n.node(), Node::Compound(Compound::Derivative, _)) {
                // `Derivative._eval_subs`: the variables must stay valid.
                if let Some(r) = derivative_step(&n, &args, old, new, new_fc, exp_like)? {
                    memo.insert(n, r);
                }
                continue;
            }
            let args = PyList::new(py, args)?;
            if args.ne(&orig)? {
                let r = obj(py, &n)?.getattr("func")?.call1(args.to_tuple())?;
                memo.insert(n, r);
            }
        }
    }
    let rv = match memo.remove(&root) {
        Some(v) => v,
        None => e.clone(),
    };
    let e1 = classes::s(py, "Exp1")?;
    if old.eq(&e1)?
        && rv
            .call_method1(pyo3::intern!(rv.py(), "has"), (old,))?
            .is_truthy()?
    {
        return Err(PyTypeError::new_err(format!(
            "cannot substitute the function {} for the expression {}",
            new.str()?,
            old.str()?
        )));
    }
    Ok(rv)
}

/// The Derivative `d` with its arguments substituted to `args` by the
/// function class `old`, as `Derivative._eval_subs` rebuilds it (a variable
/// that is no longer valid becomes a `Subs`), or None when unchanged.
fn derivative_step<'py>(
    d: &Expr,
    args: &[Bound<'py, PyAny>],
    old: &Bound<'py, PyAny>,
    new: &Bound<'py, PyAny>,
    new_fc: bool,
    exp_like: bool,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = old.py();
    let exprs = args.iter().map(require).collect::<PyResult<Vec<_>>>()?;
    if exprs.iter().zip(d.args()).all(|(a, b)| a == b) {
        return Ok(None);
    }
    let new_vc = exprs[1..]
        .iter()
        .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
        .collect();
    let new_e = if new_fc { None } else { Some(require(new)?) };
    let sub = |e: &Expr| -> bela_core::Result<Expr> {
        let r = Out(e.clone())
            .into_pyobject(py)
            .and_then(|e| function_step(&e, old, new, new_fc, exp_like))
            .and_then(|r| require(&r));
        r.map_err(|e| {
            crate::stash(e);
            bela_core::Error::Unsupported("a substitution raised".into())
        })
    };
    let r =
        d.context()
            .derivative_subs_args(d, exprs[0].clone(), new_vc, None, new_e.as_ref(), &sub);
    crate::take_callback_error()?;
    match r.map_err(crate::err)? {
        Some(r) => Ok(Some(Out(r).into_pyobject(py)?)),
        // `Subs(self, old, new)` of a function class: as SymPy, the
        // rebuilt derivative's error.
        None => {
            let args = PyTuple::new(py, args)?;
            obj(py, d)?.getattr("func")?.call1(args).map(Some)
        }
    }
}

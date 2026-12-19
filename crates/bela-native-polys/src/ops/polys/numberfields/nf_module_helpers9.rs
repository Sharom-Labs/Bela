//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_module9::{MODULE, get, method, method_kw, none, owned, polynomial};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{base, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `make_mod_elt(module, col, denom=1)`
pub static MAKE_MOD_ELT: Op = Op::function(
    "make_mod_elt",
    "sympy.polys.numberfields.modules.make_mod_elt",
    &[
        pos("module", Ty::Any),
        pos("col", Ty::Any),
        opt("denom", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    make_mod_elt,
)
.borrow_objects();

fn make_mod_elt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = if super::nf_module9::is_class(c, &a.value(0), "PowerBasis")? {
        "PowerBasisElement"
    } else {
        "ModuleElement"
    };
    super::nf_module9::construct(
        c,
        class,
        vec![a.value(0), a.value(1)],
        vec![("denom".into(), a.value(2))],
    )
}

/// `find_min_poly(alpha, domain, x=None, powers=None)`
pub static FIND_MIN_POLY: Op = Op::function(
    "find_min_poly",
    "sympy.polys.numberfields.modules.find_min_poly",
    &[
        pos("alpha", Ty::Any),
        pos("domain", Ty::Any),
        opt("x", Ty::Any, Lit::None),
        opt("powers", Ty::Any, Lit::None),
    ],
    Ty::Any,
    find_min_poly,
)
.borrow_objects();

fn find_min_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let alpha = a.value(0);
    let domain = a.value(1);
    let mut x = a.value(2);
    let mut powers = a.value(3);
    let ring = get(c, &alpha, "module")?;
    if !c
        .host
        .truthy(&method(c, &ring, "starts_with_unity", vec![])?)?
    {
        let msg = "alpha must belong to finitely generated ring with unity.";
        return Err(crate::error::NativeError::Raised {
            module: "sympy.polys.numberfields.exceptions",
            class: "MissingUnityError",
            args: vec![Value::str(msg)],
            message: msg.into(),
        });
    }
    if none(c, &powers) {
        powers = owned(vec![]);
    }
    let one = c.host.call_object(&ring, vec![Value::int(0)])?;
    method(c, &powers, "append", vec![one.clone()])?;
    let mut matrix = method_kw(
        c,
        &one,
        "column",
        vec![],
        vec![("domain".into(), domain.clone())],
    )?;
    let mut element = alpha.clone();
    let mut result = Value::None;
    let stop = crate::raw_ops::binary(c, crate::Arith::Add, &get(c, &ring, "n")?, &Value::int(1))?;
    let stop =
        c.host.index_integer(&stop)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
    for _k in 1..stop {
        method(c, &powers, "append", vec![element.clone()])?;
        let col = method_kw(
            c,
            &element,
            "column",
            vec![],
            vec![("domain".into(), domain.clone())],
        )?;
        let attempt = (|| -> Result<Value> {
            let solved = method(c, &matrix, "_solve", vec![col.clone()])?;
            slot::get_item(c, &solved, &Value::int(0))
        })();
        match attempt {
            Err(e) if super::nf_module9::is_bad_input(c, &e)? => {
                matrix = method(c, &matrix, "hstack", vec![col])?;
                element = super::nf_module9::inplace_multiply(c, &element, &alpha)?;
            }
            Err(e) => return Err(e),
            Ok(solution) => {
                let flat = method(c, &solution, "to_list_flat", vec![])?;
                let reversed = crate::object::iter::reversed(c, &flat)?;
                let mut coefficients = vec![Value::int(1)];
                while let Some(v) = c.host.next_object(&reversed)? {
                    coefficients.push(super::nf_module9::negate(c, &v)?);
                }
                if !c.host.truthy(&x)? {
                    x = base::call_global(
                        c,
                        MODULE,
                        "Dummy",
                        vec![Value::str("x")],
                        vec![],
                        |c, _| Ok(Value::Expr(c.core.dummy(Some("x"), &[], None)?)),
                    )?;
                }
                let kw = if c.host.truthy(&get(c, &domain, "is_FF")?)? {
                    vec![("modulus".into(), get(c, &domain, "mod")?)]
                } else {
                    vec![("domain".into(), domain.clone())]
                };
                result = polynomial(c, vec![owned(coefficients), x], kw)?;
                break;
            }
        }
    }
    Ok(result)
}

crate::register_ops! {
    MAKE_MOD_ELT,
    FIND_MIN_POLY,
}

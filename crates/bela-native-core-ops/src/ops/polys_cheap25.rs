//! Shared-table operations of `sympy.polys.matrices.domainmatrix` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `iter_values(self)`
pub static DOMAINMATRIX_ITER_VALUES: Op = Op::method(
    "DomainMatrix.iter_values",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.iter_values",
    "DomainMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    domainmatrix_iter_values,
)
.borrow_objects();

fn domainmatrix_iter_values(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &attr::get(c, &a.value(0), "rep")?, "iter_values", vec![])
}

/// `iter_items(self)`
pub static DOMAINMATRIX_ITER_ITEMS: Op = Op::method(
    "DomainMatrix.iter_items",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.iter_items",
    "DomainMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    domainmatrix_iter_items,
)
.borrow_objects();

fn domainmatrix_iter_items(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &attr::get(c, &a.value(0), "rep")?, "iter_items", vec![])
}

/// `new(self, a)`
pub static EXPRESSIONRAWDOMAIN_NEW: Op = Op::method(
    "ExpressionRawDomain.new",
    "sympy.polys.domains.expressionrawdomain.ExpressionRawDomain.new",
    "ExpressionRawDomain",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    expressionrawdomain_new,
)
.classmethod()
.borrow_objects();

fn expressionrawdomain_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.polys.domains.expressionrawdomain",
        "sympify",
        Value::Builtin("sympify"),
    )?;
    base::construct(c, &function, vec![a.value(1)], vec![])
}

/// `sdm_monomial_deg(M)`
pub static SDM_MONOMIAL_DEG: Op = Op::function(
    "sdm_monomial_deg",
    "sympy.polys.distributedmodules.sdm_monomial_deg",
    &[pos("M", Ty::Any)],
    Ty::Any,
    sdm_monomial_deg,
)
.borrow_objects();

fn sdm_monomial_deg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.polys.distributedmodules",
        "monomial_deg",
        Value::Builtin("monomial_deg"),
    )?;
    let tail = slot::get_item(
        c,
        &a.value(0),
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        })),
    )?;
    base::construct(c, &function, vec![tail], vec![])
}

crate::register_ops! {
    DOMAINMATRIX_ITER_VALUES,
    DOMAINMATRIX_ITER_ITEMS,
    EXPRESSIONRAWDOMAIN_NEW,
    SDM_MONOMIAL_DEG,
}

//! Shared-table operations of `sympy.polys.matrices.domainmatrix` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `_solve(A, b)`
pub static DOMAINMATRIX_SOLVE: Op = Op::method(
    "DomainMatrix._solve",
    "sympy.polys.matrices.domainmatrix.DomainMatrix._solve",
    "DomainMatrix",
    &[pos("A", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    domainmatrix_solve,
)
.borrow_objects();

fn domainmatrix_solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_polys::matrices::{DMError, Rep};
    let read = |v: &Value| -> Result<std::sync::Arc<Rep>> {
        c.domain_matrix(v)?
            .ok_or_else(|| Error::Type("expected DomainMatrix".into()).into())
    };
    let left = read(&a.value(0))?;
    let right = read(&a.value(1))?;
    let err = super::domainmatrix::dm_err;
    if left.shape().0 != right.shape().0 {
        return Err(err(DMError::Shape("Shape".into())));
    }
    if left.dom() != right.dom() || !left.dom().is_field() {
        return Err(err(DMError::NotAField("Not a field".into())));
    }
    let augmented = left.hstack(&[right.as_ref().clone()]).map_err(err)?;
    let (rref, pivots) = bela_polys::matrices::rref::rref(&augmented, "auto").map_err(err)?;
    if pivots.last() == Some(&(rref.shape().1 - 1)) {
        return Err(err(DMError::BadInput("Column out of range".into())));
    }
    let particular = rref.to_sparse().particular().map_err(err)?;
    let particular = Rep::Sparse(particular).to_fmt(rref.is_dense());
    let (rows, columns) = rref.shape();
    let coefficient = rref.extract(
        &(0..rows).collect::<Vec<_>>(),
        &(0..columns.saturating_sub(1)).collect::<Vec<_>>(),
    );
    let nullspace = coefficient.nullspace(false).map_err(err)?;
    Ok(Value::Tuple(vec![
        Value::DomainMatrix(std::sync::Arc::new(particular)),
        Value::DomainMatrix(std::sync::Arc::new(nullspace)),
    ]))
}

crate::register_ops! {
    DOMAINMATRIX_SOLVE,
}

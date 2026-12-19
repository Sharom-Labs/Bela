//! Shared truth conversion for typed API values without expression projection.
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Error, Expr, Node, Result};
use num_traits::Zero;
#[allow(unused_imports)]
use bela_sets::prelude::*;

fn array(shape: &[usize]) -> Result<bool> {
    let n = bela_tensor::array::size(shape).map_err(|_| length_overflow())?;
    if n > isize::MAX as usize {
        return Err(length_overflow());
    }
    Ok(n != 0)
}
fn length_overflow() -> Error {
    Error::Overflow("cannot fit 'int' into an index-sized integer".into())
}
fn expression(e: &Expr) -> Result<bool> {
    match e.node() {
        Node::Compound(k, _) if k.is_relational() => return Err(Error::RelationalTruth(e.clone())),
        Node::Compound(Compound::Tuple | Compound::FiniteSet | Compound::EmptySet, args) => {
            return Ok(!args.is_empty());
        }
        Node::Compound(Compound::Range, _) => return e.context().range_nonnull(e),
        _ => {}
    }
    if bela_tensor::array::expr::is_array(e) {
        return array(&bela_tensor::array::expr::shape(&e.args()[1])?);
    }
    if bela_tensor::array::expr::is_dict(e) {
        return Ok(!e.args().is_empty());
    }
    if bela_matrices::expressions::is_explicit(e) {
        return Ok(!bela_core::matrix_node::to_matrix(e)?.data.is_empty());
    }
    Ok(bela_geometry::py_truthy(e))
}
pub(in crate::objects) fn truth(value: &Value) -> Result<bool> {
    Ok(match value {
        Value::None => false,
        Value::NotImplemented => {
            return Err(Error::Type(
                "NotImplemented should not be used in a boolean context".into(),
            ));
        }
        Value::KnowledgeBase(_) | Value::Callable(_) | Value::Iterator(_) => true,
        Value::Bool(b) => *b,
        Value::Int(n) => *n != 0,
        Value::Float(n) => *n != 0.0,
        Value::Complex(n) => n.re != 0.0 || n.im != 0.0,
        Value::BigInt(n) => !n.is_zero(),
        Value::Str(s) => !s.is_empty(),
        Value::List(v)
        | Value::Tuple(v)
        | Value::SymbolicTuple(v)
        | Value::Set(v)
        | Value::FrozenSet(v) => !v.is_empty(),
        Value::Dict(v) | Value::DefaultIntDict(v) => !v.is_empty(),
        Value::Slice(_) => true,
        Value::Matrix(m) => !m.lock()?.data.is_empty(),
        Value::Array(a) => {
            let a = a.lock()?;
            !a.valueless && array(&a.array.shape)?
        }
        Value::Expr(e) => expression(e)?,
        Value::Object(o) => expression(&o.snapshot()?)?,
    })
}

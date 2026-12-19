//! SymPy 1.14 index_methods.py: free-index conformance and nested contraction
//! grouping. Repeated indices are grouped in first-occurrence order; a power
//! is a universal operation, not a repeated multiplication.
pub use crate::indexed::index_methods::{Key, Structure, Value, remove_repeated};
use crate::indexed::{Kind, kind};
use crate::{Error, Expr, Node, Result};

fn union(out: &mut Vec<Expr>, xs: impl IntoIterator<Item = Expr>) {
    for x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }
}
fn same(a: &[Expr], b: &[Expr]) -> bool {
    a.len() == b.len() && a.iter().all(|i| b.contains(i))
}
fn is_function(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(..) | Node::Apply(..))
}
fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(crate::Func::Piecewise, _))
}
fn has_indexed(e: &Expr) -> bool {
    kind(e) == Some(Kind::Indexed) || e.args().iter().any(has_indexed)
}
pub fn get_indices(e: &Expr) -> Result<Vec<Expr>> {
    if kind(e) == Some(Kind::Indexed) {
        return Ok(remove_repeated(e.args()[1..].iter().cloned()).0);
    }
    if kind(e) == Some(Kind::Idx) {
        return Ok(vec![e.clone()]);
    }
    if is_piecewise(e) {
        return Ok(vec![]);
    }
    match e.node() {
        Node::Mul(a) => Ok(remove_repeated(
            a.iter()
                .map(get_indices)
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .flatten(),
        )
        .0),
        Node::Add(a) => {
            let indices = a.iter().map(get_indices).collect::<Result<Vec<_>>>()?;
            let Some(first) = indices.iter().find(|i| !i.is_empty()) else {
                return Ok(vec![]);
            };
            if indices
                .iter()
                .filter(|i| !i.is_empty())
                .any(|i| !same(first, i))
            {
                return Err(Error::IndexConformance(format!(
                    "Indices are not consistent: {e}"
                )));
            }
            Ok(first.clone())
        }
        Node::Pow(a) => {
            let mut r = get_indices(&a[0])?;
            union(&mut r, get_indices(&a[1])?);
            Ok(r)
        }
        _ if is_function(e) => {
            let mut r = vec![];
            for a in e.args() {
                union(&mut r, get_indices(a)?);
            }
            Ok(r)
        }
        _ if !has_indexed(e) => Ok(vec![]),
        _ => Err(Error::NotImplemented(format!(
            "FIXME: No specialized handling of type {}",
            crate::order::class_name(e)
        ))),
    }
}
fn key(v: Vec<Expr>) -> Key {
    if v.is_empty() {
        Key::None
    } else {
        Key::Indices(v)
    }
}
fn trivial(e: &Expr, k: Key) -> Structure {
    vec![(k, Value::Terms(vec![e.clone()]))]
}
fn nontrivial(s: &Structure) -> bool {
    s.len() != 1 || s[0].0 != Key::None
}
fn append(out: &mut Structure, k: Key, v: Value) -> Result<()> {
    if let Some((_, old)) = out.iter_mut().find(|(key, _)| *key == k) {
        match (old, v) {
            (Value::Terms(a), Value::Terms(b)) => union(a, b),
            (Value::Nested(a), Value::Nested(b)) => a.extend(b),
            (a, b) => {
                let name = |v: &Value| match v {
                    Value::Terms(_) => "set".to_string(),
                    Value::Nested(_) => "list".to_string(),
                    Value::Single(e) => crate::order::class_name(e).to_string(),
                };
                return Err(Error::Type(format!(
                    "unsupported operand type(s) for |=: '{}' and '{}'",
                    name(a),
                    name(&b)
                )));
            }
        }
    } else {
        out.push((k, v));
    }
    Ok(())
}
pub fn get_contraction_structure(e: &Expr) -> Result<Structure> {
    contraction_with_order(e, &mut |v| Ok(v))
}
/// The binding supplies its host set iteration order without changing expression
/// hashes. SymPy converts each factor's free indices to a set before grouping.
pub fn contraction_with_order(
    e: &Expr,
    set_order: &mut dyn FnMut(Vec<Expr>) -> Result<Vec<Expr>>,
) -> Result<Structure> {
    if kind(e) == Some(Kind::Indexed) {
        return Ok(trivial(
            e,
            key(remove_repeated(e.args()[1..].iter().cloned()).1),
        ));
    }
    match e.node() {
        Node::Mul(_) => {
            let a = crate::order::sympy_args(e);
            let indices = a
                .iter()
                .map(|x| set_order(get_indices(x)?))
                .collect::<Result<Vec<_>>>()?;
            let mut out = trivial(e, key(remove_repeated(indices.into_iter().flatten()).1));
            let nested = a
                .iter()
                .map(|x| contraction_with_order(x, set_order))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .filter(nontrivial)
                .collect::<Vec<_>>();
            if !nested.is_empty() {
                out.push((Key::Expr(e.clone()), Value::Nested(nested)));
            }
            Ok(out)
        }
        Node::Pow(a) => {
            let mut nested = vec![];
            for x in a {
                let s = contraction_with_order(x, set_order)?;
                if nontrivial(&s) {
                    nested.push(s);
                }
            }
            let mut out = trivial(e, Key::None);
            if !nested.is_empty() {
                out.push((Key::Expr(e.clone()), Value::Nested(nested)));
            }
            Ok(out)
        }
        Node::Add(_) => {
            let a = crate::order::sympy_args(e);
            let mut out = vec![];
            for x in &a {
                for (k, v) in contraction_with_order(x, set_order)? {
                    append(&mut out, k, v)?;
                }
            }
            Ok(out)
        }
        _ if is_piecewise(e) => Ok(vec![(Key::None, Value::Single(e.clone()))]),
        _ if is_function(e) => {
            let mut nested = vec![];
            for x in e.args() {
                let s = contraction_with_order(x, set_order)?;
                if nontrivial(&s) {
                    nested.push(s);
                }
            }
            let mut out = trivial(e, Key::None);
            if !nested.is_empty() {
                out.push((Key::Expr(e.clone()), Value::Nested(nested)));
            }
            Ok(out)
        }
        _ if !has_indexed(e) => Ok(trivial(e, Key::None)),
        _ => Err(Error::NotImplemented(
            "FIXME: No specialized handling of type".into(),
        )),
    }
}
#[cfg(test)]
#[path = "index_methods/tests.rs"]
mod tests;

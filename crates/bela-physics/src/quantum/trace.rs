//! The trace `Tr` (`trace.py`): construction (linear over sums, scalars
//! pulled out, matrices traced), `doit` through the argument's
//! `_eval_trace`, and cyclic permutation.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QRole, info, is, opt};
use super::represent::as_matrix;
use crate::error::Error;
use crate::opaque::OpaqueClass;
use crate::order::args_cnc;
use crate::{Compound, Context, Expr, Node, Result};

/// `_is_scalar(e)`: a number or a commutative symbol.
fn is_scalar(e: &Expr) -> bool {
    match e.node() {
        Node::Number(_) => true,
        Node::Symbol(_) => crate::assume::commutes(e),
        _ => false,
    }
}

/// `_cycle_permute(l)`: the rotation of `l` starting at its least item
/// (by `default_sort_key`), the least such rotation when that item
/// repeats. (SymPy compares the candidate rotations with Python's list
/// order on the items; they are compared here by their sort keys.)
fn cycle_permute(l: Vec<Expr>) -> Vec<Expr> {
    if l.len() <= 1 {
        return l;
    }
    let keys: Vec<_> = l.iter().map(crate::order::sort_key).collect();
    let min = (0..l.len()).fold(0, |m, i| if keys[i] < keys[m] { i } else { m });
    let starts: Vec<usize> = (0..l.len()).filter(|&i| l[i] == l[min]).collect();
    let n = l.len();
    // The sublist from each occurrence to the next (cyclically).
    let sub = |k: usize| {
        let s = starts[k];
        let e = if k + 1 < starts.len() {
            starts[k + 1]
        } else {
            n + starts[0]
        };
        (s..e).map(|j| &keys[j % n]).collect::<Vec<_>>()
    };
    let best = (0..starts.len()).fold(0, |b, k| if sub(k) < sub(b) { k } else { b });
    (0..n).map(|j| l[(starts[best] + j) % n].clone()).collect()
}

/// The equality key of `Tr(*args)` (`Tr._hashable_content`): the factors
/// of a product in their canonical cyclic order, and the indices; `None`
/// for a class that isn't `Tr` (`Some(None)` keeps the default).
pub(crate) fn tr_eq_key(c: &Context, class: &OpaqueClass, args: &[Expr]) -> Option<Option<Expr>> {
    let i = super::registry::class_info(class)?;
    if !i.is(QRole::Tr) || i.defines("_hashable_content") {
        return None;
    }
    let [x, indices] = args else {
        return Some(None);
    };
    let mut items = if let Node::Mul(_) = x.node() {
        // `_rearrange_args`: the last factor moved first, multiplied out.
        let l = crate::order::sympy_args(x);
        let mut moved = vec![l[l.len() - 1].clone()];
        moved.extend(l[..l.len() - 1].iter().cloned());
        let m = c.mul_(moved);
        cycle_permute(match m.node() {
            Node::Mul(_) => crate::order::sympy_args(&m),
            _ => vec![m],
        })
    } else {
        vec![x.clone()]
    };
    items.push(indices.clone());
    Some(c.tuple(&items).ok())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumTraceContext {
    /// `Tr.doit()`: the argument's `_eval_trace(indices=...)`, if it has
    /// one.
    fn tr_doit(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumTraceContext for crate::Context {
    fn tr_doit(&self, e: &Expr) -> Result<Expr> {
        let (x, indices) = (&e.args()[0], &e.args()[1]);
        let opts: Opts = vec![("indices".into(), QArg::Expr(indices.clone()))];
        if let Some(m) = as_matrix(x) {
            return self.matrix_trace(&m).map_err(Into::into);
        }
        match self.q_method(x, "_eval_trace", &[], &opts) {
            Some(r) => match r? {
                QArg::Expr(v) => Ok(v),
                // A Python number, sympified by the arithmetic around it.
                QArg::Int(i) => Ok(self.integer(i)),
                _ => Err(Error::Type("_eval_trace must return an expression".into())),
            },
            None => Ok(e.clone()),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumTraceContextInternal {
    /// `Tr.__new__(cls, *args)`.
    fn tr_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    /// `Tr.permute(pos)`.
    fn tr_permute(&self, e: &Expr, pos: i64) -> Result<Expr>;
    /// The `_eval_trace(bra, **kwargs)` of a ket, or `TensorProduct`'s
    /// and `OuterProduct`'s `_eval_trace(**kwargs)`.
    fn trace_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumTraceContextInternal for crate::Context {
    fn tr_new(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let (expr, indices) = match args {
            [e, i] => {
                let idx = if matches!(i.node(), Node::Compound(Compound::Tuple, _)) {
                    i.clone()
                } else {
                    self.tuple(std::slice::from_ref(i))?
                };
                (e, idx)
            }
            [e] => (e, self.tuple(&[])?),
            _ => {
                return Err(Error::InvalidArgument(
                    "Arguments to Tr should be of form (expr[, [indices]])".into(),
                ));
            }
        };
        if let Some(m) = as_matrix(expr) {
            return self.matrix_trace(&m).map_err(Into::into);
        }
        let tr = |x: &Expr| self.q_role_new(QRole::Tr, vec![x.clone(), indices.clone()]);
        match expr.node() {
            Node::Add(_) => {
                let terms = crate::order::sympy_args(expr)
                    .iter()
                    .map(tr)
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(terms))
            }
            Node::Mul(_) => {
                let (c, nc) = args_cnc(expr);
                if nc.is_empty() {
                    return Ok(self.mul_(c));
                }
                let obj = self.q_raw(class, vec![self.mul_(nc), indices])?;
                if c.is_empty() {
                    Ok(obj)
                } else {
                    Ok(self.mul_(vec![self.mul_(c), obj]))
                }
            }
            Node::Pow([b, x]) if is_scalar(b) && is_scalar(x) => Ok(expr.clone()),
            _ if is_scalar(expr) => Ok(expr.clone()),
            _ => self.q_raw(class, vec![expr.clone(), indices]),
        }
    }
    fn tr_permute(&self, e: &Expr, pos: i64) -> Result<Expr> {
        let f = crate::order::sympy_args(&e.args()[0]);
        let n = f.len() as i64;
        if n == 0 {
            return Err(Error::ZeroDivision("integer modulo by zero".into()));
        }
        let pos = if pos > 0 { pos % n } else { -(pos.abs() % n) };
        // `args[-pos:] + args[0:-pos]`
        let split = if pos > 0 { n - pos } else { -pos } as usize;
        let mut args: Vec<Expr> = f[split..].to_vec();
        args.extend(f[..split].iter().cloned());
        self.q_role_new(QRole::Tr, vec![self.mul_(args)])
    }
    fn trace_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        if role == QRole::Tr && name == "_hashable_content" {
            let key = tr_eq_key(self, &info(e)?.class, e.args())??;
            return Some(Ok(QArg::List(
                key.args().iter().cloned().map(QArg::Expr).collect(),
            )));
        }
        if name != "_eval_trace" {
            return None;
        }
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        match role {
            QRole::OuterProduct => {
                let a = e.args();
                let (ket, bra) = (&a[0], &a[1]);
                if info(ket).is_none() {
                    return Some(Err(Error::Attribute(format!(
                        "'{}' object has no attribute '_eval_trace'",
                        super::qexpr::class_name(ket)
                    ))));
                }
                match self.q_method(ket, "_eval_trace", &[QArg::Expr(bra.clone())], opts) {
                    Some(r) => Some(r),
                    None => Some(Err(Error::Attribute(format!(
                        "'{}' object has no attribute '_eval_trace'",
                        super::qexpr::class_name(ket)
                    )))),
                }
            }
            QRole::SpinState => {
                let bra = args.first()?.expr()?.clone();
                ex(self.doit(&self.mul_(vec![bra, e.clone()])))
            }
            QRole::TensorProduct => ex((|| {
                let indices: Option<Vec<Expr>> = match opt(opts, "indices") {
                    Some(QArg::Expr(t)) => Some(t.args().to_vec()),
                    Some(QArg::List(v)) => Some(v.iter().filter_map(QArg::sympified).collect()),
                    _ => None,
                };
                let tr_doit = |x: &Expr| -> Result<Expr> {
                    let t = self.q_role_new(QRole::Tr, vec![x.clone()])?;
                    if is(&t, QRole::Tr) {
                        self.tr_doit(&t)
                    } else {
                        self.doit(&t)
                    }
                };
                let parts = e
                    .args()
                    .iter()
                    .enumerate()
                    .map(|(k, x)| match &indices {
                        Some(ix) if !ix.is_empty() => {
                            if ix.contains(&self.integer(k as i64)) {
                                tr_doit(x)
                            } else {
                                Ok(x.clone())
                            }
                        }
                        _ => tr_doit(x),
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.mul_(parts))
            })()),
            _ => None,
        }
    }
}

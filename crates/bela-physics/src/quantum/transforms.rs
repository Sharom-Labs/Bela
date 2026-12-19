//! The constructor postprocessors of states, operators and tensor products
//! (`transforms.py`): a bra next to a ket in a product becomes their inner
//! product, a ket next to a bra their outer product, and so on.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QRole, info, is};
use crate::assume::Fact;
use crate::error::Error;
use crate::kind::Kind;
use crate::{Expr, Node, Result};

/// The error of a power whose postprocessor returns None (SymPy's `Pow`
/// is then None, and the operation using it fails like this).
pub use crate::ext::POW_IS_NONE;

/// Whether a power with this base or exponent is postprocessed (a state
/// or a tensor product).
pub fn postprocesses_pow(e: &Expr) -> bool {
    info(e).is_some_and(|i| i.is(QRole::StateBase) || i.is(QRole::TensorProduct))
}

/// The kind of a quantum node (`None` for one that isn't).
pub(crate) fn node_kind(e: &Expr) -> Option<Kind> {
    let i = info(e)?;
    if i.is(QRole::KetBase) {
        return Some(Kind::Ket);
    }
    if i.is(QRole::BraBase) {
        return Some(Kind::Bra);
    }
    if i.is(QRole::Operator) {
        return Some(Kind::Operator);
    }
    if i.is(QRole::InnerProduct) {
        return Some(Kind::Number);
    }
    if i.is(QRole::TensorProduct) {
        // `KindDispatcher(commutative=True)` over the arguments' kinds.
        let kinds: Vec<Kind> = e.args().iter().map(crate::kind::kind).collect();
        return Some(reduce_same(&kinds));
    }
    if i.is(QRole::Commutator) || i.is(QRole::AntiCommutator) {
        let kinds: Vec<Kind> = e.args().iter().map(crate::kind::kind).collect();
        return Some(if kinds.iter().all(|k| *k == Kind::Operator) {
            Kind::Operator
        } else {
            Kind::Undefined
        });
    }
    Some(Kind::Undefined)
}

/// The dispatcher of `TensorProduct`'s kinds (commutative, so over the
/// set of kinds): one kind throughout is that kind; mixed kinds have no
/// registered relation.
fn reduce_same(kinds: &[Kind]) -> Kind {
    let Some(first) = kinds.first() else {
        return Kind::Undefined;
    };
    if kinds.iter().all(|k| k == first) {
        first.clone()
    } else {
        Kind::Undefined
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumTransformsContext {
    /// `_postprocess_state_mul(expr)`.
    fn q_postprocess_mul(&self, e: &Expr) -> Result<Expr>;
    /// The postprocessors of a power with a state or tensor product
    /// argument (base or exponent): `_postprocess_state_pow` raises for a
    /// bra or ket base, and `_postprocess_tp_pow` multiplies out a tensor
    /// product of operators to a positive integer power. Both return None
    /// otherwise, which makes SymPy's `Pow(...)` itself None: that is the
    /// error [`POW_IS_NONE`].
    fn q_postprocess_pow(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumTransformsContext for crate::Context {
    fn q_postprocess_mul(&self, e: &Expr) -> Result<Expr> {
        let mut args: std::collections::VecDeque<Expr> = crate::order::sympy_args(e).into();
        let mut result = vec![];
        while args.len() > 1 {
            let first = args.pop_front().unwrap();
            let second = args[0].clone();
            match self.transform_state_pair(&first, &second)? {
                None => result.push(first),
                Some(mut t) => {
                    args.pop_front();
                    let last = t.pop().unwrap();
                    args.push_front(last);
                    result.extend(t);
                }
            }
        }
        result.extend(args);
        Ok(match result.len() {
            0 => self.one(),
            1 => result.pop().unwrap(),
            // `Mul._from_args(result, is_commutative=False)`: in the order
            // the pairs were transformed (an inner product formed after a
            // noncommutative factor stays after it).
            _ => self.ordered_assoc(result, Node::Mul, 1),
        })
    }
    fn q_postprocess_pow(&self, e: &Expr) -> Result<Expr> {
        let Node::Pow([base, exp]) = e.node() else {
            return Ok(e.clone());
        };
        let has = |r: QRole| is(base, r) || is(exp, r);
        if has(QRole::StateBase) {
            let k = self.q_kind(base);
            if k == Kind::Ket || k == Kind::Bra {
                return Err(Error::Type(
                    "A bra or ket to a power is invalid, use TensorProduct instead.".into(),
                ));
            }
            return Err(Error::Type(POW_IS_NONE.into()));
        }
        if has(QRole::TensorProduct) {
            use crate::assume::ask;
            if is(base, QRole::TensorProduct)
                && ask(exp, Fact::Integer) == Some(true)
                && ask(exp, Fact::Positive) == Some(true)
                && self.q_kind(base) == Kind::Operator
            {
                let new = base.args().iter().map(|a| self.pow_(a, exp)).collect();
                return self.q_role_new(QRole::TensorProduct, new);
            }
            return Err(Error::Type(POW_IS_NONE.into()));
        }
        Ok(e.clone())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumTransformsContextInternal {
    /// `_transform_state_pair(a, b)`: `None` to leave the pair.
    fn transform_state_pair(&self, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `e.kind` of a quantum object.
    fn q_kind(&self, e: &Expr) -> Kind;
}

impl QuantumTransformsContextInternal for crate::Context {
    fn transform_state_pair(&self, a: &Expr, b: &Expr) -> Result<Option<Vec<Expr>>> {
        let identity = |e: &Expr| is(e, QRole::IdentityOperator);
        // The registrations are on (class, class) pairs: the most derived
        // matching signature wins, as the dispatcher picks it.
        if identity(a) && identity(b) {
            return Ok(Some(vec![self.one()]));
        }
        if identity(a) && !is(b, QRole::IdentityOperator) {
            return Ok(Some(vec![b.clone()]));
        }
        if identity(b) {
            return Ok(Some(vec![a.clone()]));
        }
        let (ket, bra) = (QRole::KetBase, QRole::BraBase);
        let outer = QRole::OuterProduct;
        let tp = QRole::TensorProduct;
        if is(a, bra) && is(b, ket) {
            return Ok(Some(vec![
                self.q_role_new(QRole::InnerProduct, vec![a.clone(), b.clone()])?,
            ]));
        }
        if is(a, ket) && is(b, bra) {
            return Ok(Some(vec![
                self.q_role_new(outer, vec![a.clone(), b.clone()])?,
            ]));
        }
        if is(a, ket) && is(b, ket) {
            return Err(Error::Type(
                "Multiplication of two kets is not allowed. Use TensorProduct instead.".into(),
            ));
        }
        if is(a, bra) && is(b, bra) {
            return Err(Error::Type(
                "Multiplication of two bras is not allowed. Use TensorProduct instead.".into(),
            ));
        }
        if is(a, outer) && is(b, ket) {
            let ip = self.q_role_new(QRole::InnerProduct, vec![a.args()[1].clone(), b.clone()])?;
            return Ok(Some(vec![ip, a.args()[0].clone()]));
        }
        if is(a, bra) && is(b, outer) {
            let ip = self.q_role_new(QRole::InnerProduct, vec![a.clone(), b.args()[0].clone()])?;
            return Ok(Some(vec![ip, b.args()[1].clone()]));
        }
        if is(a, tp) && is(b, ket) {
            if self.q_kind(a) == Kind::Ket {
                return Err(Error::Type(
                    "Multiplication of TensorProduct(*kets)*ket is invalid.".into(),
                ));
            }
            return Ok(None);
        }
        if is(a, ket) && is(b, tp) {
            if self.q_kind(b) == Kind::Ket {
                return Err(Error::Type(
                    "Multiplication of ket*TensorProduct(*kets) is invalid.".into(),
                ));
            }
            return Ok(None);
        }
        if is(a, tp) && is(b, bra) {
            if self.q_kind(a) == Kind::Bra {
                return Err(Error::Type(
                    "Multiplication of TensorProduct(*bras)*bra is invalid.".into(),
                ));
            }
            return Ok(None);
        }
        if is(a, bra) && is(b, tp) {
            if self.q_kind(b) == Kind::Bra {
                return Err(Error::Type(
                    "Multiplication of bra*TensorProduct(*bras) is invalid.".into(),
                ));
            }
            return Ok(None);
        }
        if is(a, tp) && is(b, tp) {
            if a.args().len() == b.args().len() {
                if self.q_kind(a) == Kind::Bra && self.q_kind(b) == Kind::Ket {
                    let ips = a
                        .args()
                        .iter()
                        .zip(b.args())
                        .map(|(i, j)| {
                            self.q_role_new(QRole::InnerProduct, vec![i.clone(), j.clone()])
                        })
                        .collect::<Result<Vec<_>>>()?;
                    return Ok(Some(ips));
                }
                let prods = a
                    .args()
                    .iter()
                    .zip(b.args())
                    .map(|(i, j)| self.mul_(vec![i.clone(), j.clone()]))
                    .collect();
                return Ok(Some(vec![self.q_role_new(tp, prods)?]));
            }
            return Ok(None);
        }
        if is(a, outer) && is(b, outer) {
            let ip = self.q_role_new(
                QRole::InnerProduct,
                vec![a.args()[1].clone(), b.args()[0].clone()],
            )?;
            let op = self.q_role_new(outer, vec![a.args()[0].clone(), b.args()[1].clone()])?;
            return Ok(Some(vec![ip, op]));
        }
        Ok(None)
    }
    fn q_kind(&self, e: &Expr) -> Kind {
        crate::kind::kind(e)
    }
}

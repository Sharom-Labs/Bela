//! Hilbert spaces (`hilbert.py`): `HilbertSpace`, `ComplexSpace`, `L2`,
//! `FockSpace` and their tensor products, tensor powers and direct sums.
#[allow(unused_imports)]
use crate::prelude::*;

use super::qexpr::class_of;
use super::registry::{QRole, info, is};
use crate::display::to_str;
use crate::error::Error;
use crate::number::Number;
use crate::opaque::OpaqueClass;
use crate::{Expr, Node, Result, Special};

/// `expr.atoms()`: the distinct leaves.
pub(crate) fn atoms(e: &Expr) -> Vec<Expr> {
    let mut out: Vec<Expr> = Vec::new();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        if n.args().is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn is_integer(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

fn is_oo(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::Infinity))
}

fn is_positive_integer(e: &Expr) -> bool {
    matches!(e.as_number(), Some(n @ Number::Integer(_)) if n.is_positive())
}

fn is_nonnegative_integer(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(i)) if !i.is_negative())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumHilbertContext {
    /// `base**exp` of a Hilbert space.
    fn hilbert_pow(&self, base: &Expr, exp: &Expr) -> Result<Expr>;
    /// `a*b` of Hilbert spaces.
    fn hilbert_mul(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a + b` of Hilbert spaces.
    fn hilbert_add(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `space.dimension`.
    fn hilbert_dimension(&self, space: &Expr) -> Result<Expr>;
}

impl QuantumHilbertContext for crate::Context {
    fn hilbert_pow(&self, base: &Expr, exp: &Expr) -> Result<Expr> {
        self.tensor_power_space(
            &class_of(QRole::TensorPowerHilbertSpace)?,
            &[base.clone(), exp.clone()],
        )
    }
    fn hilbert_mul(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.tensor_product_space(
            &class_of(QRole::TensorProductHilbertSpace)?,
            &[a.clone(), b.clone()],
        )
    }
    fn hilbert_add(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.direct_sum_space(
            &class_of(QRole::DirectSumHilbertSpace)?,
            &[a.clone(), b.clone()],
        )
    }
    fn hilbert_dimension(&self, space: &Expr) -> Result<Expr> {
        let oo = self.special(Special::Infinity);
        let i = info(space).ok_or_else(|| Error::Attribute("dimension".into()))?;
        let dims = |s: &Expr| -> Result<Vec<Expr>> {
            s.args().iter().map(|a| self.hilbert_dimension(a)).collect()
        };
        Ok(match i.role() {
            QRole::ComplexSpace => space.args()[0].clone(),
            QRole::L2 | QRole::FockSpace => oo,
            QRole::TensorProductHilbertSpace => {
                let d = dims(space)?;
                if d.contains(&oo) { oo } else { self.mul_(d) }
            }
            QRole::DirectSumHilbertSpace => {
                let d = dims(space)?;
                if d.contains(&oo) { oo } else { self.add_(d) }
            }
            QRole::TensorPowerHilbertSpace => {
                let b = self.hilbert_dimension(&space.args()[0])?;
                if b == oo {
                    oo
                } else {
                    self.pow_(&b, &space.args()[1])
                }
            }
            _ => {
                return Err(Error::NotImplemented(
                    "This Hilbert space has no dimension.".into(),
                ));
            }
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumHilbertContextInternal {
    fn complex_space(&self, class: &OpaqueClass, dim: &Expr) -> Result<Expr>;
    fn l2_space(&self, class: &OpaqueClass, interval: &Expr) -> Result<Expr>;
    /// `TensorProductHilbertSpace(*args)`.
    fn tensor_product_space(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    fn direct_sum_space(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
    fn tensor_power_space(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;
}

impl QuantumHilbertContextInternal for crate::Context {
    fn complex_space(&self, class: &OpaqueClass, dim: &Expr) -> Result<Expr> {
        let atoms = atoms(dim);
        if atoms.len() == 1 {
            if !(is_positive_integer(dim) || is_oo(dim) || is_symbol(dim)) {
                return Err(Error::Type(format!(
                    "The dimension of a ComplexSpace can onlybe a positive integer, oo, or a Symbol: {}",
                    to_str(dim)
                )));
            }
        } else {
            for d in &atoms {
                if !(is_integer(d) || is_oo(d) || is_symbol(d)) {
                    return Err(Error::Type(format!(
                        "The dimension of a ComplexSpace can only contain integers, oo, or a Symbol: {}",
                        to_str(d)
                    )));
                }
            }
        }
        self.q_raw(class, vec![dim.clone()])
    }
    fn l2_space(&self, class: &OpaqueClass, interval: &Expr) -> Result<Expr> {
        if !matches!(
            interval.node(),
            Node::Compound(crate::Compound::Interval, _)
        ) {
            return Err(Error::Type(format!(
                "L2 interval must be an Interval instance: {}",
                to_str(interval)
            )));
        }
        self.q_raw(class, vec![interval.clone()])
    }
    fn tensor_product_space(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let mut new_args = vec![];
        let mut recall = false;
        for a in args {
            if is(a, QRole::TensorProductHilbertSpace) {
                new_args.extend(a.args().iter().cloned());
                recall = true;
            } else if is(a, QRole::HilbertSpace) {
                new_args.push(a.clone());
            } else {
                return Err(Error::Type(format!(
                    "Hilbert spaces can only be multiplied by                 other Hilbert spaces: {}",
                    to_str(a)
                )));
            }
        }
        let mut comb: Vec<Expr> = vec![];
        let mut prev: Option<Expr> = None;
        let power = |e: &Expr| is(e, QRole::TensorPowerHilbertSpace);
        for new in new_args {
            let Some(p) = prev.take() else {
                prev = Some(new);
                continue;
            };
            prev = Some(
                if power(&new) && power(&p) && new.args()[0] == p.args()[0] {
                    let exp = self.add_(vec![new.args()[1].clone(), p.args()[1].clone()]);
                    self.hilbert_pow(&new.args()[0], &exp)?
                } else if power(&new) && new.args()[0] == p {
                    let exp = self.add_(vec![new.args()[1].clone(), self.one()]);
                    self.hilbert_pow(&p, &exp)?
                } else if power(&p) && new == p.args()[0] {
                    let exp = self.add_(vec![p.args()[1].clone(), self.one()]);
                    self.hilbert_pow(&new, &exp)?
                } else if new == p {
                    self.hilbert_pow(&new, &self.integer(2))?
                } else {
                    comb.push(p);
                    new
                },
            );
        }
        comb.extend(prev);
        if recall {
            return self.tensor_product_space(class, &comb);
        }
        if comb.len() == 1 {
            let c = &comb[0];
            if !power(c) {
                // SymPy reads `.base` of a space that has none.
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'base'",
                    info(c).map_or("HilbertSpace".into(), |i| i.name().to_string())
                )));
            }
            return self.tensor_power_space(
                &class_of(QRole::TensorPowerHilbertSpace)?,
                &[c.args()[0].clone(), c.args()[1].clone()],
            );
        }
        self.q_raw(class, comb)
    }
    fn direct_sum_space(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let mut new_args = vec![];
        let mut recall = false;
        for a in args {
            if is(a, QRole::DirectSumHilbertSpace) {
                new_args.extend(a.args().iter().cloned());
                recall = true;
            } else if is(a, QRole::HilbertSpace) {
                new_args.push(a.clone());
            } else {
                return Err(Error::Type(format!(
                    "Hilbert spaces can only be summed with other                 Hilbert spaces: {}",
                    to_str(a)
                )));
            }
        }
        if recall {
            return self.direct_sum_space(class, &new_args);
        }
        self.q_raw(class, new_args)
    }
    fn tensor_power_space(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr> {
        let (base, exp) = (&args[0], &args[1]);
        if exp.is_one() {
            return Ok(base.clone());
        }
        if exp.is_zero() {
            return Ok(self.one());
        }
        let atoms = atoms(exp);
        if atoms.len() == 1 {
            if !(is_nonnegative_integer(exp) || is_symbol(exp)) {
                return Err(Error::InvalidArgument(format!(
                    "Hilbert spaces can only be raised to                 positive integers or Symbols: {}",
                    to_str(exp)
                )));
            }
        } else {
            for p in &atoms {
                if !(is_integer(p) || is_symbol(p)) {
                    return Err(Error::InvalidArgument(format!(
                        "Tensor powers can only contain integers                     or Symbols: {}",
                        to_str(p)
                    )));
                }
            }
        }
        self.q_raw(class, vec![base.clone(), exp.clone()])
    }
}

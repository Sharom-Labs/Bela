//! `normalize_theta_set(theta)`: a set of angles normalized to `[0, 2*pi)`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Special};
use crate::set_node::is_true;
use crate::set_node::set_kind;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsNormalizeThetaContext {
    /// `normalize_theta_set(theta)`.
    fn normalize_theta_set(&self, theta: &Expr) -> Result<Expr>;
}

impl FancysetsNormalizeThetaContext for crate::Context {
    fn normalize_theta_set(&self, theta: &Expr) -> Result<Expr> {
        crate::install();
        let pi = self.special(Special::Pi);
        let two_pi = self.mul([self.int(2), pi.clone()])?;
        match set_kind(theta) {
            Some(Compound::Interval | Compound::Reals) => {
                let iv = self.iv(theta).expect("interval");
                let len = self.set_measure(theta)?;
                let ge = self.relational(Compound::GreaterThan, &len, &two_pi)?;
                if self.rel_truth(&ge)? {
                    if len == two_pi && iv.lo && iv.ro {
                        let k = self.pi_coeff_or_err(&iv.start)?;
                        let kp = self.mul([k, pi.clone()])?;
                        let a = self.interval(&self.zero(), &kp, false, true)?;
                        let b = self.interval(&kp, &two_pi, true, true)?;
                        return self.union2(&a, &b);
                    }
                    return self.interval(&self.zero(), &two_pi, false, true);
                }
                let (Some(ks), Some(ke)) =
                    (self.pi_coeff_pub(&iv.start), self.pi_coeff_pub(&iv.end))
                else {
                    return Err(Error::NotImplemented(
                        "Normalizing theta without pi as coefficient is not yet implemented".into(),
                    ));
                };
                let new_start = self.mul([ks, pi.clone()])?;
                let new_end = self.mul([ke, pi])?;
                let gt = self.relational(Compound::StrictGreaterThan, &new_start, &new_end)?;
                if is_true(&gt) {
                    let a = self.interval(&self.zero(), &new_end, false, iv.ro)?;
                    let b = self.interval(&new_start, &two_pi, iv.lo, true)?;
                    self.union2(&a, &b)
                } else {
                    self.interval(&new_start, &new_end, iv.lo, iv.ro)
                }
            }
            Some(Compound::FiniteSet | Compound::EmptySet) => {
                let mut out = vec![];
                for el in self.elements(theta).to_vec() {
                    let Some(k) = self.pi_coeff_pub(&el) else {
                        return Err(Error::NotImplemented(
                            "Normalizing theta without pi as coefficient, is not Implemented."
                                .into(),
                        ));
                    };
                    out.push(self.mul([k, pi.clone()])?);
                }
                self.finite_set(out, true)
            }
            Some(Compound::Union) => {
                let mut parts = vec![];
                for a in theta.args() {
                    parts.push(self.normalize_theta_set(a)?);
                }
                self.set_union(parts, true)
            }
            _ => {
                // `theta.is_Interval` is a Set attribute.
                if !crate::set_node::is_set(theta) {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'is_Interval'",
                        crate::order::class_name(theta)
                    )));
                }
                if self.set_is_subset(theta, &self.reals())? == Some(true) {
                    return Err(Error::NotImplemented(format!(
                        "Normalizing theta when, it is of type {} is not implemented",
                        crate::order::class_name(theta)
                    )));
                }
                Err(Error::InvalidArgument(format!(
                    " {} is not a real set",
                    crate::display::to_str(theta)
                )))
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FancysetsNormalizeThetaContextInternal {
    fn pi_coeff_or_err(&self, e: &Expr) -> Result<Expr>;
}

impl FancysetsNormalizeThetaContextInternal for crate::Context {
    fn pi_coeff_or_err(&self, e: &Expr) -> Result<Expr> {
        self.pi_coeff_pub(e).ok_or_else(|| {
            Error::NotImplemented(
                "Normalizing theta without pi as coefficient is not yet implemented".into(),
            )
        })
    }
}

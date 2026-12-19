//! Traces of products of gamma matrices (`gamma_trace`).
use super::{Dirac, Gamma, times, truthy};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_tensor::tens as tn;
use bela_tensor::tens::T;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HepTraceContext {
    /// `gamma_trace(t)`.
    fn hep_gamma_trace(&self, t: &Expr, d: Dirac<'_>) -> Result<Expr>;
}

impl HepTraceContext for crate::Context {
    fn hep_gamma_trace(&self, t: &Expr, d: Dirac<'_>) -> Result<Expr> {
        if tn::is(t, T::TensAdd) {
            let terms = t
                .args()
                .iter()
                .map(|x| self.hep_gamma_trace(x, d))
                .collect::<Result<Vec<_>>>()?;
            return tn::add::new(self, terms);
        }
        let t = self.hep_simplify_single_line(t, d)?;
        self.hep_trace_single_line(t, d)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HepTraceContextInternal {
    /// The metric of the Lorentz index type.
    fn hep_metric(&self, d: Dirac<'_>) -> Result<Expr>;
    /// `g(a, b)`.
    fn hep_g(&self, g: &Expr, a: &Expr, b: &Expr) -> Result<Expr>;
    /// The first index of a factor.
    fn hep_first_index(&self, t: &Expr) -> Result<Expr>;
    /// `_trace_single_line(t)`.
    fn hep_trace_single_line(&self, t: Gamma, d: Dirac<'_>) -> Result<Expr>;
    /// `_trace_single_line1(t)` for one product.
    fn hep_trace_single_line1(&self, t: &Expr, d: Dirac<'_>) -> Result<Expr>;
    /// `_gamma_trace1(*a)`: the trace of at most four gamma matrices.
    fn hep_gamma_trace1(&self, a: &[Expr], g: &Expr) -> Result<Expr>;
}

impl HepTraceContextInternal for crate::Context {
    fn hep_metric(&self, d: Dirac<'_>) -> Result<Expr> {
        tn::index::metric(d.lorentz)?
            .ok_or_else(|| Error::Attribute("'NoneType' object is not callable".into()))
    }
    fn hep_g(&self, g: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        tn::head::call(g, vec![a.clone(), b.clone()])
    }
    fn hep_first_index(&self, t: &Expr) -> Result<Expr> {
        tn::expr::get_indices(t)?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("list index out of range".into()))
    }
    fn hep_trace_single_line(&self, t: Gamma, d: Dirac<'_>) -> Result<Expr> {
        let t = match t {
            Gamma::Matrix(m) => {
                let data = m
                    .data
                    .iter()
                    .map(|e| self.expand(e))
                    .collect::<Result<Vec<_>>>()?;
                let m = crate::matrix_data::Matrix::new(m.rows, m.cols, data);
                return Ok(self.matrix_trace(&m)?);
            }
            Gamma::Expr(e) => tn::canon::expand(&e)?,
        };
        if tn::is(&t, T::TensAdd) {
            let terms = t
                .args()
                .iter()
                .map(|x| {
                    times(
                        self,
                        &self.hep_trace_single_line1(x, d)?,
                        &tn::expr::coeff(x)?,
                    )
                })
                .collect::<Result<Vec<_>>>()?;
            return tn::add::new(self, terms);
        }
        if tn::is_tensor(&t) || tn::is(&t, T::TensMul) {
            return times(
                self,
                &tn::expr::coeff(&t)?,
                &self.hep_trace_single_line1(&t, d)?,
            );
        }
        Err(Error::Type(format!(
            "trace of a non-matrix {} is not defined",
            crate::order::class_name(&t)
        )))
    }
    fn hep_trace_single_line1(&self, t: &Expr, d: Dirac<'_>) -> Result<Expr> {
        let t = tn::mul::sorted_components(t)?;
        let components = tn::expr::components(&t)?;
        let n = components.len();
        let g = self.hep_metric(d)?;
        let first = components.iter().position(|c| c == d.gamma);
        let (i, hit) = match first {
            Some(i) => (i, 1),
            None => (n.saturating_sub(1), 0),
        };
        let j = (i + hit..n)
            .find(|&j| &components[j] != d.gamma)
            .unwrap_or(n);
        let num_g = j - i;
        if num_g == 0 {
            let c = tn::expr::coeff(&t)?;
            return if truthy(&c) {
                tn::expr::nocoeff(&t)
            } else {
                Ok(t)
            };
        }
        if num_g % 2 == 1 {
            return tn::mul::from_data(self, &self.zero(), &[], vec![], vec![]);
        }
        let a = tn::mul::split(&t)?;
        if num_g > 4 {
            let ind1 = self.hep_first_index(&a[i])?;
            let ind2 = self.hep_first_index(&a[i + 1])?;
            let rest: Vec<Expr> = a[..i].iter().chain(&a[i + 2..]).cloned().collect();
            let t1 = times(
                self,
                &tn::canon::tensor_mul(self, &rest)?,
                &self.hep_g(&g, &ind1, &ind2)?,
            )?;
            let mut terms = vec![tn::canon::contract_metric(&t1, &g)?];
            let mut sign = 1;
            for k in i + 2..j {
                sign = -sign;
                let ind2 = self.hep_first_index(&a[k])?;
                let rest: Vec<Expr> = a[..i]
                    .iter()
                    .chain(&a[i + 1..k])
                    .chain(&a[k + 1..])
                    .cloned()
                    .collect();
                let t2 = times(self, &self.int(sign), &tn::canon::tensor_mul(self, &rest)?)?;
                let t2 = times(self, &t2, &self.hep_g(&g, &ind1, &ind2)?)?;
                let t2 = tn::canon::contract_metric(&t2, &g)?;
                terms.push(self.hep_simplify_gpgp(&t2, false, d)?);
            }
            let t3 = tn::add::new(self, terms)?;
            return self.hep_trace_single_line(Gamma::Expr(t3), d);
        }
        let t1 = self.hep_gamma_trace1(&a[i..j], &g)?;
        let rest: Vec<Expr> = a[..i].iter().chain(&a[j..]).cloned().collect();
        let t2 = tn::canon::tensor_mul(self, &rest)?;
        let t3 = times(self, &t1, &t2)?;
        if !truthy(&t3) {
            return Ok(t3);
        }
        tn::canon::contract_metric(&t3, &g)
    }
    fn hep_gamma_trace1(&self, a: &[Expr], g: &Expr) -> Result<Expr> {
        let gctr = self.int(4);
        match a.len() {
            0 => Ok(gctr),
            n if n % 2 == 1 => Ok(self.zero()),
            2 => {
                let (i0, i1) = (self.hep_first_index(&a[0])?, self.hep_first_index(&a[1])?);
                times(self, &gctr, &self.hep_g(g, &i0, &i1)?)
            }
            4 => {
                let ind = a
                    .iter()
                    .map(|x| self.hep_first_index(x))
                    .collect::<Result<Vec<_>>>()?;
                let gg = |p: usize, q: usize, r: usize, s: usize| -> Result<Expr> {
                    times(
                        self,
                        &self.hep_g(g, &ind[p], &ind[q])?,
                        &self.hep_g(g, &ind[r], &ind[s])?,
                    )
                };
                let sum = tn::expr::sub(&gg(0, 1, 2, 3)?, &gg(0, 2, 1, 3)?)?;
                let sum = tn::expr::add(&sum, &gg(0, 3, 1, 2)?)?;
                times(self, &gctr, &sum)
            }
            _ => Err(Error::Type(
                "unsupported operand type(s) for *: 'int' and 'NoneType'".into(),
            )),
        }
    }
}

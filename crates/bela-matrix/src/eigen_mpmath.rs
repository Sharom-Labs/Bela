//! Eigenvalues and eigenvectors of numeric matrices with Floats, which
//! SymPy computes with `mpmath.eig` at increasing precision until the
//! eigenvalues settle (`_eigenvals_eigenvects_mpmath` in
//! `sympy/matrices/eigen.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::mpf::{self as mp, Mpf, Rnd};
use bela_mp::special::Num;

use super::{MResult, Matrix, MatrixError};
use crate::assume::is_number;
use crate::build::evalf::{EvalfOptions, dps_to_prec, prec_to_dps};
use crate::expr::{Expr, Node, Special};
use crate::number::Number;
use crate::traverse::has_float;

/// SymPy's `DEFAULT_MAXPREC`.
const MAXPREC: i64 = 333;
const RND: Rnd = Rnd::Nearest;

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

/// `mpmath.eig(A)` of a non-square `A` (SymPy's `eigenvects` hands a
/// numeric matrix with Floats to mpmath before checking its shape). With
/// one row, `eig` returns `[A[0]]` (the first entry) and `[[1]]`. Otherwise
/// it works on `A.rows` rows and columns: a tall matrix reads past its last
/// column (`IndexError`), and a wide one's `Q * ER` has incompatible
/// dimensions (`ValueError`).
fn eig_nonsquare(a: Vec<Vec<Num>>) -> MResult<(Vec<Num>, Vec<Vec<Num>>)> {
    let cols = a.first().map_or(0, Vec::len);
    if a.len() == 1 {
        let first = a.into_iter().next().and_then(|r| r.into_iter().next());
        let first = first.unwrap_or(Num::R(Mpf::zero()));
        return Ok((vec![first], vec![vec![Num::R(Mpf::new(0, 1.into(), 0, 1))]]));
    }
    if cols < a.len() {
        return Err(MatrixError::Index("matrix index out of range".into()));
    }
    Err(MatrixError::Value(
        "dimensions not compatible for multiplication".into(),
    ))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EigenMpmathContext {
    /// Whether SymPy computes the eigenvalues with mpmath: the entries
    /// aren't all rational (`M._rep.domain not in (ZZ, QQ)`), are all
    /// numbers, and contain a Float.
    fn matrix_eig_by_mpmath_pub(&self, m: &Matrix) -> bool;
    /// The test of [`Context::matrix_eig_by_mpmath_pub`].
    fn matrix_eig_by_mpmath(&self, m: &Matrix) -> bool;
    /// `_eigenvects_mpmath(M)`: `(value, 1, [column])` for each eigenvalue,
    /// in mpmath's order.
    fn matrix_eigenvects_mpmath(&self, m: &Matrix) -> MResult<Vec<super::Eigenvect>>;
}

impl EigenMpmathContext for crate::Context {
    fn matrix_eig_by_mpmath_pub(&self, m: &Matrix) -> bool {
        self.matrix_eig_by_mpmath(m)
    }
    fn matrix_eig_by_mpmath(&self, m: &Matrix) -> bool {
        !m.data.iter().all(is_rational)
            && m.data.iter().all(is_number)
            && m.data.iter().any(has_float)
    }
    fn matrix_eigenvects_mpmath(&self, m: &Matrix) -> MResult<Vec<super::Eigenvect>> {
        let (e, er) = self.eig_mpmath(m)?;
        Ok(e.iter()
            .enumerate()
            .map(|(i, x)| {
                let col: Vec<Expr> = er.iter().map(|row| self.eig_sympify(&row[i])).collect();
                (self.eig_sympify(x), 1, vec![Matrix::new(col.len(), 1, col)])
            })
            .collect())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait EigenMpmathContextInternal {
    /// `_eigenvals_eigenvects_mpmath(M)`: the eigenvalues and the right
    /// eigenvectors (as columns of a matrix) from `mpmath.eig`, once two
    /// precisions agree on the 2-norm of the eigenvalues.
    fn eig_mpmath(&self, m: &Matrix) -> MResult<(Vec<Num>, Vec<Vec<Num>>)>;
    /// An entry of `mp.matrix(M.evalf(n=dps))` at `prec` bits: the entry
    /// evaluated to `dps` digits (zeros, unstored, stay integers), then
    /// converted as `ctx.convert` does.
    fn eig_entry(&self, e: &Expr, dps: i64, prec: i64) -> MResult<Num>;
    /// `mp.convert` uses Rational, `_mpf_` and `_mpc_` protocols, not
    /// Expr._to_mpmath's general numerical evaluator. In particular,
    /// SymPy's infinities and NaN do not expose an mpf tuple. Add/Mul's
    /// complex protocol constructs Float coefficients at default precision.
    fn eig_convert(&self, value: &Expr, prec: i64) -> Option<Num>;
    /// `_sympify(x)` of an mpmath result at the default 53 bits:
    /// `Float._new` of each part, the imaginary one times `I`.
    fn eig_sympify(&self, x: &Num) -> Expr;
    /// `_eigenvals_mpmath(M, multiple)`: the values, or `dict(Counter(..))`
    /// pairs.
    fn eigenvals_mpmath(&self, m: &Matrix) -> MResult<Vec<Expr>>;
}

impl EigenMpmathContextInternal for crate::Context {
    fn eig_mpmath(&self, m: &Matrix) -> MResult<(Vec<Num>, Vec<Vec<Num>>)> {
        let mut prec = 0;
        for e in &m.data {
            for x in crate::traverse::post_order(std::slice::from_ref(e)) {
                if let Node::Number(Number::Float(f)) = x.node() {
                    prec = prec.max(f.prec());
                }
            }
        }
        // `eps = 2**-prec`, a Python float compared exactly.
        let eps = Mpf::new(0, 1.into(), -prec, 1);
        let mut v1: Option<Mpf> = None;
        // Long and large entries need more bits: `eps` is an absolute error.
        let first = prec;
        let mut limit = MAXPREC.max(4 * first + 1);
        while prec < limit {
            let n = prec_to_dps(prec);
            let entries = m
                .data
                .iter()
                .map(|e| self.eig_entry(e, n, prec))
                .collect::<MResult<Vec<Num>>>()?;
            let a: Vec<Vec<Num>> = entries.chunks(m.cols.max(1)).map(<[Num]>::to_vec).collect();
            let (e, er) = if m.rows == m.cols {
                bela_mp::special::eig(&a, prec)
                    .map_err(|e| MatrixError::Value(format!("mpmath.eig: {e:?}")))?
            } else {
                eig_nonsquare(a)?
            };
            // norm2([re, im of each eigenvalue]): sqrt(sum(i**2)).
            let mut s = Mpf::zero();
            for x in &e {
                let (re, im) = match x {
                    Num::R(r) => (r.clone(), Mpf::zero()),
                    Num::C((r, i)) => (r.clone(), i.clone()),
                };
                for p in [re, im] {
                    let sq = mp::mpf_pow_int(&p, &2.into(), prec, RND)
                        .map_err(|e| MatrixError::Value(format!("{e:?}")))?;
                    s = mp::mpf_add(&s, &sq, prec, RND);
                }
            }
            let v2 =
                mp::mpf_sqrt(&s, prec, RND).map_err(|e| MatrixError::Value(format!("{e:?}")))?;
            if let Some(v1) = &v1 {
                let d = mp::mpf_abs(&mp::mpf_sub(v1, &v2, prec, RND), prec, RND);
                if mp::mpf_lt(&d, &eps) {
                    return Ok((e, er));
                }
            }
            let size = if v2.is_zero() {
                0
            } else {
                (v2.exp.clone() + v2.bc)
                    .to_i64()
                    .unwrap_or(0)
                    .clamp(0, 10_000)
            };
            limit = limit.max(4 * (first + size) + 1);
            v1 = Some(v2);
            prec *= 2;
        }
        Err(MatrixError::PrecisionExhausted(String::new()))
    }
    fn eig_entry(&self, e: &Expr, dps: i64, prec: i64) -> MResult<Num> {
        let v = if super::stored(e) {
            self.evalf(e, dps, &EvalfOptions::default())
                .map_err(|e| MatrixError::Value(format!("{e:?}")))?
        } else {
            e.clone()
        };
        let _ = dps_to_prec;
        let nan = |e: &Expr| matches!(e.node(), Node::Special(Special::NaN));
        if nan(&v) && !nan(e) {
            return Err(crate::Context::undecided_divisor().into());
        }
        self.eig_convert(&v, prec).ok_or_else(|| {
            MatrixError::Type(format!(
                "cannot create mpf from {}",
                crate::display::to_str(&v)
            ))
        })
    }
    fn eig_convert(&self, value: &Expr, prec: i64) -> Option<Num> {
        if let Some(number) = value.as_number() {
            // A Float's `_mpf_` is taken as it is (`make_mpf`), with all of
            // its bits: `evalf(n=prec_to_dps(prec))` may give more than
            // the working precision.
            return Some(Num::R(match number {
                Number::Float(f) => f.mpf().clone(),
                _ => number.to_mpf(prec),
            }));
        }
        let (real, imag) = self.pure_complex(value)?;
        let part = |coefficient: crate::build::num::Coeff| {
            let expr = coefficient.expr(self);
            let number = expr.as_number()?;
            let bits = match number {
                Number::Float(f) => f.prec(),
                _ => 53,
            };
            Some(number.to_mpf(bits))
        };
        Some(Num::C((part(real)?, part(imag)?)))
    }
    fn eig_sympify(&self, x: &Num) -> Expr {
        match x {
            Num::R(r) => self.float_mpf(r.clone(), 53, true),
            Num::C((r, i)) => {
                let re = self.float_mpf(r.clone(), 53, true);
                let im = self.float_mpf(i.clone(), 53, true);
                let i_unit = self.special(Special::ImaginaryUnit);
                self.add_(vec![re, self.mul_(vec![im, i_unit])])
            }
        }
    }
    fn eigenvals_mpmath(&self, m: &Matrix) -> MResult<Vec<Expr>> {
        let (e, _) = self.eig_mpmath(m)?;
        Ok(e.iter().map(|x| self.eig_sympify(x)).collect())
    }
}

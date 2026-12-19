//! `sympy.polys.subresultants_qq_zz`: Sylvester's and Bézout's matrices,
//! and the Euclidean, Sturmian and subresultant polynomial remainder
//! sequences of two polynomials in `Z[x]` or `Q[x]` by the methods of
//! Akritas, Malaschonok and Vigklas.
//!
//! - [`matrices`]: `sylvester`, `bezout` and the subresultants as
//!   determinants of their submatrices (`subresultants_sylv`,
//!   `subresultants_bezout`, ..., `subresultants_rem`);
//! - [`sturm`]: the Sturmian and Euclidean sequences (`sturm_pg`,
//!   `sturm_q`, `sturm_amv`, `euclid_*`) and the resultants `res_q`,
//!   `res_z`;
//! - [`amv`]: the subresultant sequences from remainders with sign
//!   corrections (`subresultants_pg`, `subresultants_amv`, ...);
//! - [`vv`]: Van Vleck's triangularization (`subresultants_vv`,
//!   `subresultants_vv_2`).
//!
//! The functions work on expressions as SymPy's do, through the
//! function-level polynomial operations (`degree`, `LC`, `rem`, ...).
//!
//! Ported from SymPy 1.14 (`sympy/polys/subresultants_qq_zz.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub mod amv;
pub mod matrices;
pub mod sturm;
pub mod vv;

use bela_polys::domain::Dom;

use crate::Result;
use crate::error::Error;
use crate::expr::{Context, Expr, Func, Special};
use crate::matrix_data::{DetMethod, Matrix, ZeroTest};
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;

/// A degree: `None` for the zero polynomial's `-oo`.
pub type Deg = Option<i64>;

/// `d < 0` (for `-oo` too).
fn negative(d: Deg) -> bool {
    d.is_none_or(|d| d < 0)
}

/// A matrix by rows, as the functions here build and cut them.
#[derive(Clone, Debug, PartialEq)]
pub struct Rows {
    pub rows: Vec<Vec<Expr>>,
    pub cols: usize,
}

impl Rows {
    pub fn zeros(c: &Context, rows: usize, cols: usize) -> Rows {
        Rows {
            rows: vec![vec![c.zero(); cols]; rows],
            cols,
        }
    }

    /// `Matrix([])`.
    pub fn empty() -> Rows {
        Rows {
            rows: vec![],
            cols: 0,
        }
    }

    pub fn nrows(&self) -> usize {
        self.rows.len()
    }

    /// `M[:, a:b]`.
    pub fn cols_slice(&self, a: usize, b: usize) -> Rows {
        Rows {
            rows: self.rows.iter().map(|r| r[a..b].to_vec()).collect(),
            cols: b - a,
        }
    }

    /// `M[a:b, :]`.
    pub fn rows_slice(&self, a: usize, b: usize) -> Rows {
        Rows {
            rows: self.rows[a..b].to_vec(),
            cols: self.cols,
        }
    }

    pub fn row_del(&mut self, i: usize) {
        self.rows.remove(i);
    }

    pub fn col_del(&mut self, j: usize) {
        for r in &mut self.rows {
            r.remove(j);
        }
        self.cols -= 1;
    }

    pub fn col_swap(&mut self, a: usize, b: usize) {
        for r in &mut self.rows {
            r.swap(a, b);
        }
    }

    pub fn row_swap(&mut self, a: usize, b: usize) {
        self.rows.swap(a, b);
    }

    pub fn to_matrix(&self) -> Matrix {
        Matrix::new(
            self.rows.len(),
            self.cols,
            self.rows.iter().flatten().cloned().collect(),
        )
    }

    pub fn from_matrix(m: &Matrix) -> Rows {
        Rows {
            rows: (0..m.rows)
                .map(|i| (0..m.cols).map(|j| m.get(i, j).clone()).collect())
                .collect(),
            cols: m.cols,
        }
    }
}

/// Drop the last element when it is `nan` or `0`.
pub(crate) fn pop_nan_or_zero(c: &Context, seq: &mut Vec<Expr>) {
    if seq.last().is_some_and(|e| c.sr_nan_or_zero(e)) {
        seq.pop();
    }
}

/// The checks every sequence function starts with: `[f, g]` for a zero or
/// constant input; otherwise `(f, g)` with `deg f >= deg g`, and the
/// degrees.
pub(crate) enum Start {
    Done(Vec<Expr>),
    Go(Expr, Expr, i64, i64),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SubresultantsQqZzContextInternal {
    /// `M.det()` (Bareiss).
    fn sr_det(&self, m: &Rows) -> Result<Expr>;
    /// `Poly(f, *gens, domain=dom)`.
    fn sr_poly(&self, f: &Expr, gens: &[Expr], dom: Option<Dom>) -> Result<Poly>;
    /// `degree(f, x)`.
    fn sr_degree(&self, f: &Expr, x: &Expr) -> Result<Deg>;
    /// `degree(-oo)` as an expression.
    fn sr_deg_expr(&self, d: Deg) -> Expr;
    /// `LC(f, x)` (`LC(f)` with no generator).
    fn sr_lc(&self, f: &Expr, x: Option<&Expr>) -> Result<Expr>;
    /// The pair of polys of a binary function `f(p, q, *gens, domain=...)`.
    fn sr_pair(&self, p: &Expr, q: &Expr, gens: &[Expr], qq: bool) -> Result<(Poly, Poly)>;
    /// `rem(p, q, x)`, or `rem(p, q, domain=QQ)` with `qq`.
    fn sr_rem(&self, p: &Expr, q: &Expr, x: Option<&Expr>, qq: bool) -> Result<Expr>;
    /// `quo(p, q, *gens)`.
    fn sr_quo(&self, p: &Expr, q: &Expr, gens: &[Expr]) -> Result<Expr>;
    /// `prem(p, q, x)`.
    fn sr_prem(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr>;
    /// `pquo(p, q, x)`.
    fn sr_pquo(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr>;
    /// `Poly(coeffs, x).as_expr()`: the coefficients highest degree first.
    fn sr_from_coeffs(&self, coeffs: &[Expr], x: &Expr) -> Result<Expr>;
    /// `Poly(f, x, domain=...).all_coeffs()`.
    fn sr_all_coeffs(&self, f: &Expr, x: &Expr, qq: bool) -> Result<Vec<Expr>>;
    fn sr_simplify(&self, e: &Expr) -> Result<Expr>;
    fn sr_abs(&self, e: &Expr) -> Expr;
    fn sr_sign(&self, e: &Expr) -> Expr;
    /// `(-1)**n` for a Python integer `n`.
    fn sr_neg1_pow(&self, n: i64) -> Expr;
    /// `e > 0` (numbers; SymPy's `TypeError` when undecided, e.g. `nan`).
    fn sr_positive(&self, e: &Expr) -> Result<bool>;
    /// `e < 0` (numbers).
    fn sr_negative(&self, e: &Expr) -> Result<bool>;
    fn sr_truth(&self, b: Option<bool>) -> Result<bool>;
    /// `e == nan or e == 0`: the last element of a sequence to drop.
    fn sr_nan_or_zero(&self, e: &Expr) -> bool;
    /// `[-i for i in seq]`.
    fn sr_negate_all(&self, seq: &[Expr]) -> Vec<Expr>;
    fn sr_start(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Start>;
}

impl SubresultantsQqZzContextInternal for crate::Context {
    fn sr_det(&self, m: &Rows) -> Result<Expr> {
        crate::matrix_algorithms::algorithms()
            .det_with_zero(
                self,
                &m.to_matrix(),
                DetMethod::Bareiss,
                ZeroTest::ExpandMul,
            )
            .map_err(|e| Error::InvalidArgument(format!("{e:?}")))
    }
    fn sr_poly(&self, f: &Expr, gens: &[Expr], dom: Option<Dom>) -> Result<Poly> {
        let opts = PolyOpts {
            gens: gens.to_vec(),
            domain: dom,
            ..PolyOpts::default()
        };
        self.poly_new_opts(f, &opts)
    }
    fn sr_degree(&self, f: &Expr, x: &Expr) -> Result<Deg> {
        if let Some(n) = f.as_number() {
            return Ok((!n.is_zero()).then_some(0));
        }
        let p = self.sr_poly(f, std::slice::from_ref(x), None)?;
        Ok(self.poly_degree(&p, 0))
    }
    fn sr_deg_expr(&self, d: Deg) -> Expr {
        match d {
            Some(d) => self.int(d),
            None => self.special(Special::NegativeInfinity),
        }
    }
    fn sr_lc(&self, f: &Expr, x: Option<&Expr>) -> Result<Expr> {
        let gens: Vec<Expr> = x.into_iter().cloned().collect();
        let p = self.sr_poly(f, &gens, None)?;
        Ok(self.poly_lc(&p))
    }
    fn sr_pair(&self, p: &Expr, q: &Expr, gens: &[Expr], qq: bool) -> Result<(Poly, Poly)> {
        let opts = PolyOpts {
            gens: gens.to_vec(),
            domain: qq.then_some(Dom::QQ),
            ..PolyOpts::default()
        };
        match self.parallel_poly_from_expr_opts(&[p.clone(), q.clone()], &opts)? {
            Ok(ps) => Ok((ps[0].clone(), ps[1].clone())),
            Err(_) => Err(Error::Polynomial(format!(
                "ComputationFailed: can't compute with {} and {}",
                crate::display::to_str(p),
                crate::display::to_str(q)
            ))),
        }
    }
    fn sr_rem(&self, p: &Expr, q: &Expr, x: Option<&Expr>, qq: bool) -> Result<Expr> {
        let gens: Vec<Expr> = x.into_iter().cloned().collect();
        let (f, g) = self.sr_pair(p, q, &gens, qq)?;
        Ok(self.poly_as_expr(&self.poly_rem(&f, &g)?))
    }
    fn sr_quo(&self, p: &Expr, q: &Expr, gens: &[Expr]) -> Result<Expr> {
        let (f, g) = self.sr_pair(p, q, gens, false)?;
        Ok(self.poly_as_expr(&self.poly_quo(&f, &g)?))
    }
    fn sr_prem(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr> {
        let (f, g) = self.sr_pair(p, q, std::slice::from_ref(x), false)?;
        Ok(self.poly_as_expr(&self.poly_prem(&f, &g)?))
    }
    fn sr_pquo(&self, p: &Expr, q: &Expr, x: &Expr) -> Result<Expr> {
        let (f, g) = self.sr_pair(p, q, std::slice::from_ref(x), false)?;
        Ok(self.poly_as_expr(&self.poly_pquo(&f, &g)?))
    }
    fn sr_from_coeffs(&self, coeffs: &[Expr], x: &Expr) -> Result<Expr> {
        let n = coeffs.len();
        let terms = coeffs
            .iter()
            .enumerate()
            .map(|(i, c)| self.mul_(vec![c.clone(), self.pow_(x, &self.int((n - 1 - i) as i64))]))
            .collect();
        let p = self.sr_poly(&self.add_(terms), std::slice::from_ref(x), None)?;
        Ok(self.poly_as_expr(&p))
    }
    fn sr_all_coeffs(&self, f: &Expr, x: &Expr, qq: bool) -> Result<Vec<Expr>> {
        let p = self.sr_poly(f, std::slice::from_ref(x), qq.then_some(Dom::QQ))?;
        self.poly_all_coeffs(&p)
    }
    fn sr_simplify(&self, e: &Expr) -> Result<Expr> {
        self.simplify(e, Default::default())
    }
    fn sr_abs(&self, e: &Expr) -> Expr {
        self.func_(Func::Abs, vec![e.clone()])
    }
    fn sr_sign(&self, e: &Expr) -> Expr {
        self.func_(Func::Sign, vec![e.clone()])
    }
    fn sr_neg1_pow(&self, n: i64) -> Expr {
        self.int(if n.rem_euclid(2) == 0 { 1 } else { -1 })
    }
    fn sr_positive(&self, e: &Expr) -> Result<bool> {
        self.sr_truth(self.is_lt(&self.zero(), e))
    }
    fn sr_negative(&self, e: &Expr) -> Result<bool> {
        self.sr_truth(self.is_lt(e, &self.zero()))
    }
    fn sr_truth(&self, b: Option<bool>) -> Result<bool> {
        b.ok_or_else(|| Error::Type("Invalid NaN comparison".into()))
    }
    fn sr_nan_or_zero(&self, e: &Expr) -> bool {
        e.is_zero() || matches!(e.node(), crate::expr::Node::Special(Special::NaN))
    }
    fn sr_negate_all(&self, seq: &[Expr]) -> Vec<Expr> {
        seq.iter().map(|e| self.neg_(e)).collect()
    }
    fn sr_start(&self, f: &Expr, g: &Expr, x: &Expr) -> Result<Start> {
        if f.is_zero() || g.is_zero() {
            return Ok(Start::Done(vec![f.clone(), g.clone()]));
        }
        let d0 = self.sr_degree(f, x)?.unwrap_or(i64::MIN);
        let d1 = self.sr_degree(g, x)?.unwrap_or(i64::MIN);
        if d0 == 0 && d1 == 0 {
            return Ok(Start::Done(vec![f.clone(), g.clone()]));
        }
        let (f, g, d0, d1) = if d1 > d0 {
            (g.clone(), f.clone(), d1, d0)
        } else {
            (f.clone(), g.clone(), d0, d1)
        };
        if d0 > 0 && d1 == 0 {
            return Ok(Start::Done(vec![f, g]));
        }
        Ok(Start::Go(f, g, d0, d1))
    }
}

//! Modules over the integers inside number fields
//! (`sympy/polys/numberfields/modules.py`): the power basis `ZZ[theta]` of
//! a monogenic order, submodules of modules given by integer matrices and
//! a denominator, and their elements.

use std::sync::{Arc, Mutex};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use super::{NFError, NFResult};
use crate::domain::{Coef, Dom};
use crate::matrices::{DMat, Rep};

mod element;
mod module;

pub type Z = BigInt;
pub type Q = BigRational;

/// The multiplication table: `tab[u][v - u]` is the product of basis
/// elements `u <= v` in the module's basis.
pub type MultTab = Vec<Vec<Vec<Z>>>;

/// What a module is.
#[derive(Debug)]
pub enum Kind {
    /// `PowerBasis(T)`: `T` monic over `ZZ`, highest degree first.
    Power { t: Vec<Z> },
    /// `Submodule(parent, matrix, denom)`: the columns of `matrix` (over
    /// `ZZ`) divided by `denom`, in terms of the parent's basis.
    Sub {
        parent: Arc<Module>,
        matrix: DMat,
        denom: Z,
    },
}

/// A module (SymPy's `Module`), with its lazily computed properties.
#[derive(Debug)]
pub struct Module {
    pub kind: Kind,
    pub n: usize,
    pub mult_tab: Mutex<Option<MultTab>>,
    pub starts_with_unity: Mutex<Option<bool>>,
    pub sq_maxrank_hnf: Mutex<Option<bool>>,
}

/// An element of a module: `col / denom` in the module's basis.
#[derive(Clone, Debug)]
pub struct ModElt {
    pub module: Arc<Module>,
    pub col: Vec<Z>,
    pub denom: Z,
}

pub(crate) fn zi(n: i64) -> Z {
    Z::from(n)
}

fn ilcm(a: &Z, b: &Z) -> Z {
    a.lcm(b)
}

/// `to_col(coeffs)`: a column over `ZZ`.
pub fn to_col(c: &[Z]) -> DMat {
    DMat::new(
        c.iter().map(|x| vec![Coef::Int(x.clone())]).collect(),
        c.len(),
        1,
        Dom::ZZ,
    )
}

/// The integers of a column over `ZZ`.
pub fn col_ints(m: &DMat) -> Vec<Z> {
    m.a.iter()
        .map(|r| match &r[0] {
            Coef::Int(n) => n.clone(),
            Coef::Rat(q) => q.to_integer(),
            Coef::Mod(v) => v.clone(),
            _ => panic!("an integer"),
        })
        .collect()
}

/// The integers of a matrix over `ZZ`, by column.
pub fn columns(m: &DMat) -> Vec<Vec<Z>> {
    (0..m.cols)
        .map(|j| {
            (0..m.rows)
                .map(|i| match &m.a[i][j] {
                    Coef::Int(n) => n.clone(),
                    Coef::Mod(v) => v.clone(),
                    Coef::Rat(q) => q.to_integer(),
                    _ => panic!("an integer"),
                })
                .collect()
        })
        .collect()
}

/// A matrix over `ZZ` of columns.
pub fn from_columns(cols: &[Vec<Z>], rows: usize) -> DMat {
    let n = cols.len();
    let mut a = vec![vec![Coef::Int(Z::zero()); n]; rows];
    for (j, c) in cols.iter().enumerate() {
        for (i, x) in c.iter().enumerate() {
            a[i][j] = Coef::Int(x.clone());
        }
    }
    DMat::new(a, rows, n, Dom::ZZ)
}

/// `is_sq_maxrank_HNF(dm)`.
pub fn is_sq_maxrank_hnf(dm: &DMat) -> bool {
    if dm.dom != Dom::ZZ || dm.rows != dm.cols || !dm.is_upper() {
        return false;
    }
    let n = dm.rows;
    for i in 0..n {
        let d = dm.a[i][i].as_int();
        if !d.is_positive() {
            return false;
        }
        for j in i + 1..n {
            let x = dm.a[i][j].as_int();
            if x.is_negative() || x >= d {
                return false;
            }
        }
    }
    true
}

/// `hermite_normal_form(B, D=modulus)`.
pub fn hnf_of(b: &DMat, modulus: Option<&Z>) -> NFResult<DMat> {
    let r = Rep::Dense(b.clone());
    Ok(match modulus {
        Some(d) => crate::matrices::normalforms::hermite_normal_form_modulo_d(&r, d)?,
        None => crate::matrices::normalforms::hermite_normal_form(&r)?,
    })
}

/// A particular solution of `A x = b` over `QQ` (`A._solve(b)[0]`), or
/// `None` when there is none.
pub fn solve_qq(a: &[Vec<Q>], b: &[Q]) -> Option<Vec<Q>> {
    let rows = a.len();
    let cols = a.first().map_or(0, Vec::len);
    let mut aug: Vec<Vec<Coef>> = a
        .iter()
        .zip(b)
        .map(|(r, x)| {
            let mut v: Vec<Coef> = r.iter().map(|q| Coef::Rat(q.clone())).collect();
            v.push(Coef::Rat(x.clone()));
            v
        })
        .collect();
    let m = DMat::new(std::mem::take(&mut aug), rows, cols + 1, Dom::QQ);
    let (r, pivots) = crate::matrices::rref::rref(&Rep::Dense(m), "auto").ok()?;
    if pivots.last() == Some(&cols) {
        return None;
    }
    let r = r.to_dense();
    let mut x = vec![Q::zero(); cols];
    for (i, &j) in pivots.iter().enumerate() {
        x[j] = match &r.a[i][cols] {
            Coef::Rat(q) => q.clone(),
            _ => Q::zero(),
        };
    }
    Some(x)
}

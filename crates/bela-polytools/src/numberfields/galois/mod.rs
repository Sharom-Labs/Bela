//! Galois groups of polynomials of degree up to 6 over `QQ`
//! (`sympy.polys.numberfields.galoisgroups`): by resolvents, found from
//! the lookup table of their coefficients or numerically, with
//! Tschirnhausen transformations when a resolvent isn't squarefree.
//!
//! Ported from SymPy 1.14 (`sympy/polys/numberfields/galoisgroups.py`,
//! `galois_resolvents.py`), Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod lookup;
mod resolvent;

use std::collections::{HashMap, HashSet};

use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};
use bela_polys::numberfields::utilities::CoeffSearch;

pub use resolvent::Resolvent;
use resolvent::{dup_eval, dup_of, poly_of};

use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::poly::{Poly, poly_err};

/// A dense polynomial over `ZZ`, the leading coefficient first.
pub type Dup = Vec<BigInt>;

/// A permutation of `0..n` in array form (`Permutation.array_form`).
pub type Perm = Vec<usize>;

/// A Galois group: the degree, the name of its member of
/// `S<n>TransitiveSubgroups`, and whether it is in the alternating group.
pub type GaloisGroup = (usize, &'static str, bool);

pub(crate) fn gerr(msg: impl Into<String>) -> Error {
    Error::InvalidArgument(msg.into())
}

fn max_tries_error() -> Error {
    gerr("MaxTriesException")
}

fn coefs(f: &[BigInt]) -> Vec<Coef> {
    f.iter().map(|c| Coef::Int(c.clone())).collect()
}

fn sqf_p(f: &[BigInt]) -> Result<bool> {
    bela_polys::sqfreetools::dup_sqf_p(&coefs(f), &Dom::ZZ).map_err(poly_err)
}

fn discriminant(f: &[BigInt]) -> Result<BigInt> {
    let d = bela_polys::euclidtools::dup_discriminant(&coefs(f), &Dom::ZZ).map_err(poly_err)?;
    Ok(d.as_int().clone())
}

fn is_square(n: &BigInt) -> bool {
    !n.is_negative() && bela_ntheory::primetest::is_square(n)
}

/// `has_square_disc(T)`.
fn has_square_disc(f: &[BigInt]) -> Result<bool> {
    Ok(is_square(&discriminant(f)?))
}

fn irreducible_p(f: &[BigInt]) -> Result<bool> {
    bela_polys::factorization::dup_irreducible_p(&coefs(f), &Dom::ZZ).map_err(poly_err)
}

/// The degrees of the irreducible factors (with multiplicity), and the
/// factors.
fn factors(f: &[BigInt]) -> Result<Vec<Dup>> {
    let (_, fl) =
        bela_polys::factorization::dup_factor_list(&coefs(f), &Dom::ZZ).map_err(poly_err)?;
    let mut out = vec![];
    for (g, e) in fl {
        let g: Dup = g.iter().map(|c| c.as_int().clone()).collect();
        for _ in 0..e {
            out.push(g.clone());
        }
    }
    Ok(out)
}

/// `get_resolvent_by_lookup(T, number)`.
fn resolvent_by_lookup(t: &[BigInt], number: usize) -> Result<Dup> {
    let n = t.len() - 1;
    let table = lookup::TABLE
        .iter()
        .find(|(k, _)| *k == (n, number))
        .ok_or_else(|| gerr("no resolvent of that degree"))?
        .1;
    let s = &t[1..];
    let mut out = vec![BigInt::one()];
    for coeff in table {
        let mut v = BigInt::zero();
        for (c, e) in coeff.iter() {
            let mut term = BigInt::from(*c);
            for (si, &ei) in s.iter().zip(e.iter()) {
                if ei > 0 {
                    term *= num_traits::pow(si.clone(), ei as usize);
                }
            }
            v += term;
        }
        out.push(v);
    }
    Ok(out)
}

/// `Permutation(n - 1)(i, j)`.
fn transposition(n: usize, i: usize, j: usize) -> Perm {
    let mut p: Perm = (0..n).collect();
    p.swap(i, j);
    p
}

/// `p*q` (`q` after `p`): `[q[p[i]]]`.
fn perm_mul(p: &Perm, q: &Perm) -> Perm {
    p.iter().map(|&i| q[i]).collect()
}

/// A form as terms over `X_0..X_{n-1}`.
type Form = Vec<(i64, Vec<usize>)>;

fn monomial(n: usize, exps: &[(usize, usize)]) -> Vec<usize> {
    let mut m = vec![0; n];
    for &(i, e) in exps {
        m[i] += e;
    }
    m
}

/// `F.subs(zip(X, sigma(X)), simultaneous=True)`: `X_i -> X_{sigma[i]}`.
fn permute_form(f: &Form, sigma: &Perm) -> Form {
    f.iter()
        .map(|(c, m)| {
            let mut out = vec![0; m.len()];
            for (i, &e) in m.iter().enumerate() {
                out[sigma[i]] += e;
            }
            (*c, out)
        })
        .collect()
}

/// `X_0*X_1**2 + X_1*X_2**2 + ... + X_{n-1}*X_0**2`.
fn cyclic_form(n: usize) -> Form {
    (0..n)
        .map(|i| (1, monomial(n, &[(i, 1), ((i + 1) % n, 2)])))
        .collect()
}

/// The form of the resolvent `(5, 1)` (`define_resolvents`).
fn form_51() -> Form {
    let n = 5;
    let mut f = vec![];
    for (sq, a, b, c, d) in [
        (0, 1, 4, 2, 3),
        (1, 2, 0, 3, 4),
        (2, 3, 1, 4, 0),
        (3, 4, 2, 0, 1),
        (4, 0, 3, 1, 2),
    ] {
        f.push((1, monomial(n, &[(sq, 2), (a, 1), (b, 1)])));
        f.push((1, monomial(n, &[(sq, 2), (c, 1), (d, 1)])));
    }
    f
}

fn s51() -> Vec<Perm> {
    vec![
        (0..5).collect(),
        transposition(5, 0, 1),
        transposition(5, 0, 2),
        transposition(5, 0, 3),
        transposition(5, 0, 4),
        transposition(5, 1, 4),
    ]
}

/// A deterministic stand-in for `random` (the randomized searches).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// `random.randint(a, b)`.
    fn randint(&mut self, a: i64, b: i64) -> i64 {
        a + (self.next() % ((b - a + 1) as u64)) as i64
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumberfieldsGaloisContext {
    /// `tschirnhausen_transformation(T, max_coeff, max_tries, history,
    /// fixed_order)`: `(A, U)` with `U` the minimal polynomial of `A(theta)`
    /// for a root `theta` of `T`, squarefree and not in `history`.
    fn tschirnhausen(
        &self,
        t: &[BigInt],
        max_coeff: i64,
        max_tries: usize,
        history: &mut HashSet<Dup>,
        fixed_order: bool,
    ) -> Result<(Dup, Dup)>;
    /// `_galois_group_degree_4_root_approx(T)`.
    fn galois_group_degree_4_root_approx(
        &self,
        t: &[BigInt],
        x: &Expr,
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)>;
    /// `_galois_group_degree_5_hybrid(T)`.
    fn galois_group_degree_5_hybrid(
        &self,
        t: &[BigInt],
        x: &Expr,
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)>;
    /// `Poly.galois_group(by_name, max_tries, randomize)`: the degree, the
    /// group's name in `S<n>TransitiveSubgroups` and whether it is in the
    /// alternating group.
    fn poly_galois_group(&self, f: &Poly, max_tries: usize, randomize: bool)
    -> Result<GaloisGroup>;
    /// `tschirnhausen_transformation(T, ...)` of a `Poly`: `(A, U)`, `U`
    /// in the new variable `X`.
    fn poly_tschirnhausen(
        &self,
        f: &Poly,
        max_coeff: i64,
        max_tries: usize,
        fixed_order: bool,
        x: &Expr,
    ) -> Result<(Poly, Poly)>;
    /// The monic integer polynomial of a `Poly` over `ZZ`, for the degree
    /// functions.
    fn galois_dup(&self, f: &Poly) -> Result<Dup>;
}

impl NumberfieldsGaloisContext for crate::Context {
    fn tschirnhausen(
        &self,
        t: &[BigInt],
        max_coeff: i64,
        max_tries: usize,
        history: &mut HashSet<Dup>,
        fixed_order: bool,
    ) -> Result<(Dup, Dup)> {
        let n = t.len() - 1;
        history.insert(t.to_vec());
        let mut gens: HashMap<usize, CoeffSearch> = HashMap::new();
        let mut deg_coeff_sum = 3usize;
        let mut current_degree = 2usize;
        let mut rng = Rng(0x5eed);
        for i in 0..max_tries {
            let a: Dup = if fixed_order {
                let mut coeffs = gens
                    .entry(current_degree)
                    .or_insert_with(|| CoeffSearch::new(current_degree, 1))
                    .next()
                    .expect("an endless search");
                let m = coeffs
                    .iter()
                    .map(|c| c.unsigned_abs() as usize)
                    .max()
                    .unwrap_or(0);
                if current_degree + m > deg_coeff_sum {
                    if current_degree == 2 {
                        deg_coeff_sum += 1;
                        current_degree = deg_coeff_sum - 1;
                    } else {
                        current_degree -= 1;
                    }
                    coeffs = gens
                        .entry(current_degree)
                        .or_insert_with(|| CoeffSearch::new(current_degree, 1))
                        .next()
                        .expect("an endless search");
                }
                std::iter::once(BigInt::one())
                    .chain(coeffs.into_iter().map(BigInt::from))
                    .collect()
            } else {
                let c = ((i / 5 + 1) as i64).min(max_coeff);
                let d = rng.randint(2, n as i64 - 1).max(2) as usize;
                // `dup_random(d, -C, C, ZZ)`: a nonzero leading coefficient.
                let mut a: Dup = (0..=d).map(|_| BigInt::from(rng.randint(-c, c))).collect();
                if a[0].is_zero() {
                    a[0] = BigInt::one();
                }
                a
            };
            let u = self.tschirnhausen_resultant(t, &a)?;
            if !history.contains(&u) && sqf_p(&u)? {
                return Ok((a, u));
            }
        }
        Err(max_tries_error())
    }
    fn galois_group_degree_4_root_approx(
        &self,
        t: &[BigInt],
        x: &Expr,
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)> {
        let n = 4;
        let f1: Form = vec![
            (1, monomial(n, &[(0, 1), (2, 1)])),
            (1, monomial(n, &[(1, 1), (3, 1)])),
        ];
        let s1 = vec![
            (0..4).collect(),
            transposition(4, 0, 1),
            transposition(4, 0, 3),
        ];
        let r1 = Resolvent::new(f1, s1.clone())?;
        let f2_pre = cyclic_form(4);
        let s2_pre: Vec<Perm> = vec![(0..4).collect(), transposition(4, 0, 2)];
        let mut history = HashSet::new();
        let mut t = t.to_vec();
        for i in 0..max_tries {
            if i > 0 {
                t = self.retry(&t, max_tries, &mut history, randomize)?;
            }
            let tp = poly_of(&t, std::slice::from_ref(x));
            let (r, _, i0) = r1.eval_for_poly(self, &tp, true)?;
            if !sqf_p(&r)? {
                continue;
            }
            let sq_disc = has_square_disc(&t)?;
            let Some(i0) = i0 else {
                return Ok(if sq_disc { ("A4", true) } else { ("S4", false) });
            };
            if sq_disc {
                return Ok(("V", true));
            }
            let sigma = &s1[i0];
            let f2 = permute_form(&f2_pre, sigma);
            let s2 = s2_pre
                .iter()
                .map(|tau| perm_mul(&perm_mul(sigma, tau), sigma))
                .collect();
            let r2 = Resolvent::new(f2, s2)?;
            let (r, _, _) = r2.eval_for_poly(self, &tp, false)?;
            let d = discriminant(&r)?;
            if d.is_zero() {
                continue;
            }
            return Ok(if is_square(&d) {
                ("C4", false)
            } else {
                ("D4", false)
            });
        }
        Err(max_tries_error())
    }
    fn galois_group_degree_5_hybrid(
        &self,
        t: &[BigInt],
        x: &Expr,
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)> {
        let s51 = s51();
        let r51 = Resolvent::new(form_51(), s51.clone())?;
        let mut history = HashSet::new();
        let mut reached_second_stage = false;
        let mut t = t.to_vec();
        for i in 0..max_tries {
            if i > 0 {
                t = self.retry(&t, max_tries, &mut history, randomize)?;
            }
            let r51_dup = resolvent_by_lookup(&t, 1)?;
            if !sqf_p(&r51_dup)? {
                continue;
            }
            if !reached_second_stage {
                let sq_disc = has_square_disc(&t)?;
                if irreducible_p(&r51_dup)? {
                    return Ok(if sq_disc { ("A5", true) } else { ("S5", false) });
                }
                if !sq_disc {
                    return Ok(("M20", false));
                }
            }
            reached_second_stage = true;
            let tp = poly_of(&t, std::slice::from_ref(x));
            let rounded = r51.round_roots_to_integers_for_poly(self, &tp)?;
            // The first candidate that is a root (the last one if none is,
            // as SymPy's loop leaves it).
            let mut index = None;
            for (pi, cand) in &rounded {
                index = Some(*pi);
                if dup_eval(&r51_dup, cand).is_zero() {
                    break;
                }
            }
            let Some(i0) = index else {
                return Err(gerr("NameError: name 'permutation_index' is not defined"));
            };
            let f2_pre = cyclic_form(5);
            let mut tau1: Perm = (0..5).collect();
            tau1.swap(0, 1);
            tau1.swap(2, 4);
            let s2_pre = [(0..5).collect::<Perm>(), tau1];
            let sigma = &s51[i0];
            let f2 = permute_form(&f2_pre, sigma);
            let s2 = s2_pre
                .iter()
                .map(|tau| perm_mul(&perm_mul(sigma, tau), sigma))
                .collect();
            let r2 = Resolvent::new(f2, s2)?;
            let (r, _, _) = r2.eval_for_poly(self, &tp, false)?;
            let d = discriminant(&r)?;
            if d.is_zero() {
                continue;
            }
            return Ok(if is_square(&d) {
                ("C5", true)
            } else {
                ("D5", true)
            });
        }
        Err(max_tries_error())
    }
    fn poly_galois_group(
        &self,
        f: &Poly,
        max_tries: usize,
        randomize: bool,
    ) -> Result<GaloisGroup> {
        let bad = || {
            Error::InvalidArgument(
                "Polynomial must be irreducible and univariate over ZZ or QQ.".into(),
            )
        };
        if f.gens.len() != 1 {
            return Err(bad());
        }
        if !self.poly_is_irreducible(f)? || !matches!(f.dom, Dom::ZZ | Dom::QQ) {
            return Err(bad());
        }
        let n = self.poly_degree(f, 0).unwrap_or(-1);
        if n > 6 {
            return Err(Error::InvalidArgument(
                "Only polynomials up to degree 6 are supported.".into(),
            ));
        }
        if n < 1 {
            return Err(Error::InvalidArgument(
                "Constant polynomial has no Galois group.".into(),
            ));
        }
        let n = n as usize;
        if n == 1 {
            return Ok((1, "S1", true));
        }
        if n == 2 {
            return Ok((2, "S2", false));
        }
        let (g, _) = self.poly_make_monic_over_integers(f)?;
        let t = dup_of(&g);
        let x = &g.gens[0];
        let (name, alt) = match n {
            3 => self.galois_group_degree_3(&t)?,
            4 => self.galois_group_degree_4_lookup(&t, max_tries, randomize)?,
            5 => self.galois_group_degree_5_lookup_ext_factor(&t, x, max_tries, randomize)?,
            _ => self.galois_group_degree_6_lookup(&t, max_tries, randomize)?,
        };
        Ok((n, name, alt))
    }
    fn poly_tschirnhausen(
        &self,
        f: &Poly,
        max_coeff: i64,
        max_tries: usize,
        fixed_order: bool,
        x: &Expr,
    ) -> Result<(Poly, Poly)> {
        let t = dup_of(&self.poly_to_ring(f)?);
        let mut history = HashSet::new();
        let (a, u) = self.tschirnhausen(&t, max_coeff, max_tries, &mut history, fixed_order)?;
        Ok((poly_of(&a, &f.gens), poly_of(&u, std::slice::from_ref(x))))
    }
    fn galois_dup(&self, f: &Poly) -> Result<Dup> {
        Ok(dup_of(&self.poly_to_ring(f)?))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NumberfieldsGaloisContextInternal {
    /// `Poly(T.resultant(X - A), X)`: `Res_x(T(x), X - A(x))`.
    fn tschirnhausen_resultant(&self, t: &[BigInt], a: &[BigInt]) -> Result<Dup>;
    /// The next Tschirnhausen transformation's polynomial.
    fn retry(
        &self,
        t: &[BigInt],
        max_tries: usize,
        history: &mut HashSet<Dup>,
        randomize: bool,
    ) -> Result<Dup>;
    /// `_galois_group_degree_3(T)`.
    fn galois_group_degree_3(&self, t: &[BigInt]) -> Result<(&'static str, bool)>;
    /// `_galois_group_degree_4_lookup(T)`.
    fn galois_group_degree_4_lookup(
        &self,
        t: &[BigInt],
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)>;
    /// `_galois_group_degree_5_lookup_ext_factor(T)`.
    fn galois_group_degree_5_lookup_ext_factor(
        &self,
        t0: &[BigInt],
        x: &Expr,
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)>;
    /// `_galois_group_degree_6_lookup(T)`.
    fn galois_group_degree_6_lookup(
        &self,
        t: &[BigInt],
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)>;
}

impl NumberfieldsGaloisContextInternal for crate::Context {
    fn tschirnhausen_resultant(&self, t: &[BigInt], a: &[BigInt]) -> Result<Dup> {
        let k = Dom::ZZ;
        let ground = |c: &BigInt| -> Dmp {
            if c.is_zero() {
                Dmp::L(vec![])
            } else {
                Dmp::L(vec![Coef::Int(c.clone())])
            }
        };
        // `T(x)` and `X - A(x)` in `ZZ[x][X]`, `x` the main variable.
        let f = Dmp::N(t.iter().map(ground).collect());
        let d = a.len() - 1;
        let mut g: Vec<Dmp> = a.iter().map(|c| ground(&-c)).collect();
        g[d] = Dmp::L(vec![Coef::Int(BigInt::one()), Coef::Int(-a[d].clone())]);
        let g = Dmp::N(g);
        let f = bela_polys::densebasic::dmp_strip(f, 1);
        let g = bela_polys::densebasic::dmp_strip(g, 1);
        let r = bela_polys::euclidtools::dmp_resultant(&f, &g, 1, &k).map_err(poly_err)?;
        Ok(r.leaf().iter().map(|c| c.as_int().clone()).collect())
    }
    fn retry(
        &self,
        t: &[BigInt],
        max_tries: usize,
        history: &mut HashSet<Dup>,
        randomize: bool,
    ) -> Result<Dup> {
        Ok(self.tschirnhausen(t, 10, max_tries, history, !randomize)?.1)
    }
    fn galois_group_degree_3(&self, t: &[BigInt]) -> Result<(&'static str, bool)> {
        Ok(if has_square_disc(t)? {
            ("A3", true)
        } else {
            ("S3", false)
        })
    }
    fn galois_group_degree_4_lookup(
        &self,
        t: &[BigInt],
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)> {
        let mut history = HashSet::new();
        let mut t = t.to_vec();
        let mut found = None;
        for _ in 0..max_tries {
            let r = resolvent_by_lookup(&t, 0)?;
            if sqf_p(&r)? {
                found = Some(r);
                break;
            }
            t = self.retry(&t, max_tries, &mut history, randomize)?;
        }
        let r = found.ok_or_else(max_tries_error)?;
        let mut l: Vec<usize> = factors(&r)?.iter().map(|f| f.len() - 1).collect();
        l.sort();
        Ok(match l.as_slice() {
            [6] => {
                if has_square_disc(&t)? {
                    ("A4", true)
                } else {
                    ("S4", false)
                }
            }
            [1, 1, 4] => ("C4", false),
            [2, 2, 2] => ("V", true),
            [2, 4] => ("D4", false),
            _ => return Err(gerr("AssertionError: unexpected resolvent factors")),
        })
    }
    fn galois_group_degree_5_lookup_ext_factor(
        &self,
        t0: &[BigInt],
        x: &Expr,
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)> {
        let mut history = HashSet::new();
        let mut t = t0.to_vec();
        let mut found = None;
        for _ in 0..max_tries {
            let r = resolvent_by_lookup(&t, 1)?;
            if sqf_p(&r)? {
                found = Some(r);
                break;
            }
            t = self.retry(&t, max_tries, &mut history, randomize)?;
        }
        let r = found.ok_or_else(max_tries_error)?;
        let sq_disc = has_square_disc(&t)?;
        if irreducible_p(&r)? {
            return Ok(if sq_disc { ("A5", true) } else { ("S5", false) });
        }
        if !sq_disc {
            return Ok(("M20", false));
        }
        // C5 or D5: of order 5 exactly when `T` splits over the field of
        // one of its roots (`ZZ.alg_field_from_poly(T)`, the last root).
        let tp = poly_of(t0, std::slice::from_ref(x));
        let n = (t0.len() - 1) as i64;
        let root = self.crootof_new(crate::rootof::PolyArg::Poly(&tp), None, n - 1, false)?;
        let k = self.nf_algebraic_field(&[root], None)?;
        let dom = Dom::Alg(k);
        let rep = tp
            .rep
            .leaf()
            .iter()
            .map(|c| dom.convert_from(c, &Dom::ZZ))
            .collect::<bela_polys::domain::PResult<Vec<_>>>()
            .map_err(poly_err)?;
        let pk = Poly {
            rep: Dmp::L(rep),
            gens: tp.gens.clone(),
            dom,
        };
        let (_, fl) = self.poly_factor_list_pub(&pk)?;
        Ok(if fl.len() == 5 {
            ("C5", true)
        } else {
            ("D5", true)
        })
    }
    fn galois_group_degree_6_lookup(
        &self,
        t: &[BigInt],
        max_tries: usize,
        randomize: bool,
    ) -> Result<(&'static str, bool)> {
        let mut history = HashSet::new();
        let mut t = t.to_vec();
        let mut found = None;
        for _ in 0..max_tries {
            let r = resolvent_by_lookup(&t, 1)?;
            if sqf_p(&r)? {
                found = Some(r);
                break;
            }
            t = self.retry(&t, max_tries, &mut history, randomize)?;
        }
        let r = found.ok_or_else(max_tries_error)?;
        // The factors by degree, in the order of appearance.
        let (_, fl) =
            bela_polys::factorization::dup_factor_list(&coefs(&r), &Dom::ZZ).map_err(poly_err)?;
        let mut by_deg: Vec<(usize, Vec<Dup>)> = vec![];
        for (g, _) in fl {
            let g: Dup = g.iter().map(|c| c.as_int().clone()).collect();
            let d = g.len() - 1;
            match by_deg.iter_mut().find(|(e, _)| *e == d) {
                Some((_, v)) => v.push(g),
                None => by_deg.push((d, vec![g])),
            }
        }
        let mut l: Vec<usize> = by_deg
            .iter()
            .flat_map(|(d, ff)| std::iter::repeat_n(*d, ff.len()))
            .collect();
        l.sort();
        let of_deg =
            |d: usize| -> &Vec<Dup> { &by_deg.iter().find(|(e, _)| *e == d).expect("a factor").1 };
        let t_sq = has_square_disc(&t)?;
        match l.as_slice() {
            [1, 2, 3] => {
                let f1 = &of_deg(3)[0];
                return Ok(if has_square_disc(f1)? {
                    ("C6", false)
                } else {
                    ("D6", false)
                });
            }
            [3, 3] => {
                let ff = of_deg(3);
                let any = has_square_disc(&ff[0])? || has_square_disc(&ff[1])?;
                return Ok(if any { ("G18", false) } else { ("G36m", false) });
            }
            [2, 4] => {
                if t_sq {
                    return Ok(("S4p", true));
                }
                let f1 = &of_deg(4)[0];
                return Ok(if has_square_disc(f1)? {
                    ("A4xC2", false)
                } else {
                    ("S4xC2", false)
                });
            }
            [1, 1, 4] => return Ok(if t_sq { ("A4", true) } else { ("S4m", false) }),
            [1, 5] => {
                return Ok(if t_sq {
                    ("PSL2F5", true)
                } else {
                    ("PGL2F5", false)
                });
            }
            [1, 1, 1, 3] => return Ok(("S3", false)),
            [6] => {}
            _ => return Err(gerr("AssertionError: unexpected resolvent factors")),
        }
        let mut history = HashSet::new();
        let mut found = None;
        for _ in 0..max_tries {
            let r = resolvent_by_lookup(&t, 2)?;
            if sqf_p(&r)? {
                found = Some(r);
                break;
            }
            t = self.retry(&t, max_tries, &mut history, randomize)?;
        }
        let r = found.ok_or_else(max_tries_error)?;
        let t_sq = has_square_disc(&t)?;
        Ok(if irreducible_p(&r)? {
            if t_sq { ("A6", true) } else { ("S6", false) }
        } else if t_sq {
            ("G36p", true)
        } else {
            ("G72", false)
        })
    }
}

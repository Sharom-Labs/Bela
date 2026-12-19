//! Prime ideals of maximal orders (`sympy/polys/numberfields/primes.py`):
//! the decomposition of a rational prime, valuations, and two-element
//! representations.

use std::sync::{Arc, Mutex};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::basis::{check_residue_characteristic, gf_lift, gf_of, nilradical_mod_p};
use super::homs::{ff, find_min_poly, hom_kernel, hom_matrix, inner_columns};
use super::modules::{ModElt, Module, col_ints, columns, from_columns, to_col};
use super::utilities::{CoeffSearch, supplement_a_subspace};
use super::{NFError, NFResult};
use crate::domain::{Coef, Dom};
use crate::galoistools as gt;
use crate::matrices::{DMat, Rep};

type Z = BigInt;
type Q = BigRational;

fn small(p: &Z) -> NFResult<u64> {
    p.to_u64()
        .ok_or_else(|| NFError::NotImplemented("prime too large".into()))
}

/// `_check_formal_conditions_for_maximal_order(submodule)`.
pub fn check_maximal_order(zk: &Arc<Module>) -> NFResult<()> {
    let prefix = "The submodule representing the maximal order should ";
    let cond = if zk.is_power() || !zk.parent().expect("a submodule").is_power() {
        Some("be a direct submodule of a power basis.")
    } else if !Module::starts_with_unity(zk)? {
        Some("have 1 as its first generator.")
    } else if !Module::is_sq_maxrank_hnf(zk) {
        Some("have square matrix, of maximal rank, in Hermite Normal Form.")
    } else {
        None
    };
    match cond {
        Some(c) => Err(NFError::Structure(format!("{prefix}{c}"))),
        None => Ok(()),
    }
}

/// A prime ideal `(p, alpha)` of a maximal order `ZK`, with its
/// ramification index `e` and inertia degree `f`.
#[derive(Debug)]
pub struct PrimeIdeal {
    pub zk: Arc<Module>,
    pub p: Z,
    pub alpha: ModElt,
    pub f: usize,
    pub e: usize,
    test_factor: Mutex<Option<ModElt>>,
}

impl PrimeIdeal {
    pub fn new(
        zk: &Arc<Module>,
        p: Z,
        alpha: ModElt,
        f: usize,
        e: Option<usize>,
    ) -> NFResult<Arc<PrimeIdeal>> {
        check_maximal_order(zk)?;
        let mut pi = PrimeIdeal {
            zk: zk.clone(),
            p,
            alpha,
            f,
            e: 0,
            test_factor: Mutex::new(None),
        };
        pi.e = match e {
            Some(e) => e,
            None => {
                let pz = Module::mul_rational(zk, &Q::from_integer(pi.p.clone()));
                prime_valuation(&pz, &pi)?
            }
        };
        Ok(Arc::new(pi))
    }

    pub fn is_inert(&self) -> bool {
        self.f == self.zk.n
    }

    /// `P.as_submodule()`: `p*ZK + alpha*ZK`.
    pub fn as_submodule(&self) -> NFResult<Arc<Module>> {
        let pz = Module::mul_rational(&self.zk, &Q::from_integer(self.p.clone()));
        let az = Module::mul_element(&self.zk, &self.alpha, true, None)?;
        let m = Module::add(&pz, &az, true, None)?;
        *m.starts_with_unity.lock().unwrap() = Some(false);
        *m.sq_maxrank_hnf.lock().unwrap() = Some(true);
        Ok(m)
    }

    pub fn test_factor(&self) -> NFResult<ModElt> {
        if let Some(t) = self.test_factor.lock().unwrap().clone() {
            return Ok(t);
        }
        let t = compute_test_factor(&self.p, std::slice::from_ref(&self.alpha), &self.zk)?;
        *self.test_factor.lock().unwrap() = Some(t.clone());
        Ok(t)
    }

    pub fn reduce_element(&self, elt: &ModElt) -> NFResult<ModElt> {
        Module::reduce_element(&self.as_submodule()?, elt)
    }
}

/// `_compute_test_factor(p, gens, ZK)`.
fn compute_test_factor(p: &Z, gens: &[ModElt], zk: &Arc<Module>) -> NFResult<ModElt> {
    check_maximal_order(zk)?;
    let n = zk.n;
    let fp = ff(p);
    let mut rows: Vec<Vec<Coef>> = vec![];
    for g in gens {
        let cols = inner_columns(zk, g)?;
        let m = from_columns(&cols, n).convert_to(&fp)?;
        rows.extend(m.a);
    }
    let b = Rep::Dense(DMat::new(rows.clone(), rows.len(), n, fp.clone()));
    let ns = b.nullspace(false)?.to_dense();
    let x: Vec<Coef> = ns.a[0].clone();
    let xz = DMat::new(x.into_iter().map(|c| vec![c]).collect(), n, 1, fp).convert_to(&Dom::ZZ)?;
    let c = zk.matrix().matmul(&xz)?;
    Ok(ModElt::new(
        zk.parent().expect("a submodule"),
        col_ints(&c),
        zk.denom().clone(),
    ))
}

/// `prime_valuation(I, P)` for a submodule `I` of `ZK`'s parent.
pub fn prime_valuation(i: &Arc<Module>, pi: &PrimeIdeal) -> NFResult<usize> {
    let (p, zk) = (&pi.p, &pi.zk);
    let n = zk.n;
    let (w, d) = (zk.matrix(), zk.denom());
    let winv = w.convert_to(&Dom::QQ)?.inv()?;
    let im = i.matrix().convert_to(&Dom::QQ)?;
    let mut a = winv.matmul(&im)?;
    let scale = Q::new(d.clone(), i.denom().clone());
    a = a.mul_scalar(&Coef::Rat(scale), false);
    let mut a = a.convert_to(&Dom::ZZ)?;
    let det = a.det()?.as_int().clone();
    if !det.mod_floor(p).is_zero() {
        return Ok(0);
    }
    let beta = pi.test_factor()?;
    let f = num_traits::pow(d.clone(), n).div_floor(w.det()?.as_int());
    let need_complete = f.mod_floor(p).is_zero();
    let parent = zk.parent().expect("a submodule");
    let mut v = 0;
    loop {
        a = w.matmul(&a)?;
        let cols = columns(&a);
        for (j, col) in cols.iter().enumerate().take(n) {
            let c = ModElt::new(parent, col.clone(), d.clone()).mul(&beta)?;
            let c = Module::represent(zk, &c)?;
            for (ii, x) in c.into_iter().enumerate() {
                a.a[ii][j] = Coef::Int(x);
            }
        }
        if !a.a[n - 1][n - 1].as_int().mod_floor(p).is_zero() {
            break;
        }
        let aq = a
            .convert_to(&Dom::QQ)?
            .mul_scalar(&Coef::Rat(Q::new(Z::one(), p.clone())), false);
        match aq.convert_to(&Dom::ZZ) {
            Ok(z) => a = z,
            Err(e) => {
                if need_complete {
                    break;
                }
                return Err(e.into());
            }
        }
        v += 1;
    }
    Ok(v)
}

/// `g % p` for an element of a power basis: reduced modulo `p` times the
/// whole module.
fn mod_rational(g: &ModElt, p: &Z) -> NFResult<ModElt> {
    let m = Module::mul_rational(
        &Module::whole_submodule(&g.module),
        &Q::from_integer(p.clone()),
    );
    Module::reduce_element(&m, g)
}

/// Python's `sum(...)` of module elements, from 0.
fn sum_elts(m: &Arc<Module>, terms: Vec<ModElt>) -> NFResult<ModElt> {
    let mut acc: Option<ModElt> = None;
    for t in terms {
        acc = Some(match acc {
            // `0 + t`: `t + element_from_rational(0)`.
            None => t.add_rational(&Q::zero())?,
            Some(a) => a.add(&t)?,
        });
    }
    match acc {
        Some(a) => Ok(a),
        None => Module::element_from_rational(m, &Q::zero()),
    }
}

/// `_two_elt_rep(gens, ZK, p, f, Np)`.
pub fn two_elt_rep(
    gens: &[ModElt],
    zk: &Arc<Module>,
    p: &Z,
    f: Option<usize>,
    np: Option<Z>,
) -> NFResult<ModElt> {
    check_maximal_order(zk)?;
    let pb = zk.parent().expect("a submodule").clone();
    let t = pb.t().clone();
    let mut all_zero = true;
    for g in gens {
        if !mod_rational(g, p)?.equiv_rational(&Q::zero())? {
            all_zero = false;
            break;
        }
    }
    if all_zero {
        return Ok(Module::zero(&pb));
    }
    let np = match np {
        Some(n) => n,
        None => match f {
            Some(f) => num_traits::pow(p.clone(), f),
            None => Module::submodule_from_gens(&pb, gens, true, None)?
                .matrix()
                .det()?
                .as_int()
                .abs(),
        },
    };
    let omega = Module::basis_element_pullbacks(zk);
    let pq = Q::from_integer(p.clone());
    let mut beta: Vec<ModElt> = omega[1..].iter().map(|om| om.mul_rational(&pq)).collect();
    beta.extend(gens.iter().cloned());
    for c in CoeffSearch::new(beta.len(), 1) {
        let terms: Vec<ModElt> = c
            .iter()
            .zip(&beta)
            .map(|(ci, b)| b.mul_rational(&Q::from_integer(Z::from(*ci))))
            .collect();
        let alpha = sum_elts(&pb, terms)?;
        let n = alpha.norm(&t)?.to_integer().div_floor(&np);
        if !n.mod_floor(p).is_zero() {
            return mod_rational(&alpha, p);
        }
    }
    unreachable!("coeff_search is infinite")
}

/// `Poly(T, modulus=p).factor_list()[1]`, sorted as `_sort_factors`.
fn gf_factor_list(t: &[Z], p: u64) -> NFResult<Vec<(gt::Gf, usize)>> {
    let tb = gf_of(t, p);
    let (_, mut fl) = gt::gf_factor(&tb, p)?;
    // `_sort_factors`: by length, multiplicity, then the residues (in
    // `0..p`, as `ModularInteger`s compare).
    fl.sort_by(|(a, m), (b, n)| a.len().cmp(&b.len()).then(m.cmp(n)).then_with(|| a.cmp(b)));
    Ok(fl)
}

fn lifted_q(f: &gt::Gf, p: u64) -> Vec<Q> {
    gf_lift(f, p).into_iter().map(Q::from_integer).collect()
}

/// `_prime_decomp_easy_case(p, ZK)`.
fn easy_case(p: &Z, zk: &Arc<Module>) -> NFResult<Vec<Arc<PrimeIdeal>>> {
    let pb = zk.parent().expect("a submodule").clone();
    let pu = small(p)?;
    let fl = gf_factor_list(pb.t(), pu)?;
    if fl.len() == 1 && fl[0].1 == 1 {
        return Ok(vec![PrimeIdeal::new(
            zk,
            p.clone(),
            Module::zero(&pb),
            zk.n,
            Some(1),
        )?]);
    }
    fl.iter()
        .map(|(t, e)| {
            let alpha = Module::element_from_poly(&pb, &lifted_q(t, pu))?;
            PrimeIdeal::new(zk, p.clone(), alpha, gt::gf_degree(t) as usize, Some(*e))
        })
        .collect()
}

/// `_prime_decomp_compute_kernel(I, p, ZK)`.
fn compute_kernel(
    i: &Arc<Module>,
    p: &Z,
    zk: &Arc<Module>,
) -> NFResult<(Arc<Module>, Arc<Module>)> {
    let w = i.matrix();
    let (n, r) = (w.rows, w.cols);
    let mut b = if r == 0 {
        DMat::eye(n, n, &Dom::ZZ)
    } else {
        let e0 = DMat::eye(n, n, &Dom::ZZ).extract(&(0..n).collect::<Vec<_>>(), &[0]);
        w.hstack(&[e0])
    };
    if b.cols < n {
        let s = supplement_a_subspace(&Rep::Dense(b.convert_to(&ff(p))?))?;
        b = s.convert_to(&Dom::ZZ)?.to_dense();
    }
    let g = Module::submodule_from_matrix(zk, b, Z::one())?;
    Module::mult_tab(&g)?;
    let g = Module::discard_before(&g, r);
    let pe = p
        .to_u64()
        .ok_or_else(|| NFError::NotImplemented("prime".into()))?;
    let gg = g.clone();
    let m = hom_matrix(
        &g,
        g.n,
        &mut |x: &ModElt| Module::represent(&gg, &x.pow(pe)?.sub(x)?),
        Some(p),
    )?;
    let nk = hom_kernel(&g, m, Some(p))?;
    Ok((nk, g))
}

/// `_prime_decomp_maximal_ideal(I, p, ZK)`.
fn maximal_ideal(i: &Arc<Module>, p: &Z, zk: &Arc<Module>) -> NFResult<Arc<PrimeIdeal>> {
    let (m, n) = (i.matrix().rows, i.matrix().cols);
    let f = m - n;
    let g = zk.matrix().matmul(i.matrix())?;
    let pb = zk.parent().expect("a submodule");
    let gens: Vec<ModElt> = columns(&g)
        .into_iter()
        .map(|c| ModElt::new(pb, c, zk.denom().clone()))
        .collect();
    let alpha = two_elt_rep(&gens, zk, p, Some(f), None)?;
    PrimeIdeal::new(zk, p.clone(), alpha, f, None)
}

/// `_prime_decomp_split_ideal(I, p, N, G, ZK)`.
fn split_ideal(
    i: &Arc<Module>,
    p: &Z,
    nk: &Arc<Module>,
    _g: &Arc<Module>,
    zk: &Arc<Module>,
) -> NFResult<Vec<Arc<Module>>> {
    let pu = small(p)?;
    let fp = ff(p);
    let alpha = Module::basis_element(nk, 1).to_parent()?;
    let (m, powers) = find_min_poly(&alpha, &fp)?;
    let m = m.ok_or_else(|| NFError::Value("no minimal polynomial".into()))?;
    let mg: gt::Gf = m
        .iter()
        .map(|c| match c {
            Coef::Mod(v) => v.to_u64().unwrap_or(0),
            _ => 0,
        })
        .collect();
    let mg = gt::gf_strip(mg);
    let fl = {
        let (_, mut fl) = gt::gf_factor(&mg, pu)?;
        fl.sort_by(|(a, x), (b, y)| a.len().cmp(&b.len()).then(x.cmp(y)).then_with(|| a.cmp(b)));
        fl
    };
    let m1 = fl[0].0.clone();
    let m2 = gt::gf_quo(&mg, &m1, pu)?;
    let (u, _, gcd) = gt::gf_gcdex(&m1, &m2, pu)?;
    if gcd != vec![1] {
        return Err(NFError::Value("assertion failed: g == 1".into()));
    }
    let um1 = gt::gf_mul(&u, &m1, pu);
    let mut e: Vec<Z> = gf_lift(&um1, pu);
    e.reverse();
    let terms: Vec<ModElt> = e
        .iter()
        .enumerate()
        .map(|(k, c)| powers[k].mul_rational(&Q::from_integer(c.clone())))
        .collect();
    let eps1 = sum_elts(&alpha.module, terms)?;
    let eps2 = eps1.neg().add_rational(&Q::one())?;
    let mut out = vec![];
    for eps in [eps1, eps2] {
        let e = eps.to_parent()?;
        let mut d = i.matrix().convert_to(&fp)?;
        let cols: Vec<DMat> = Module::basis_elements(zk)
            .iter()
            .map(|om| Ok(to_col(&e.mul(om)?.col).convert_to(&fp)?))
            .collect::<NFResult<_>>()?;
        d = d.hstack(&cols);
        let dr = Rep::Dense(d);
        let (_, pivots) = crate::matrices::rref::rref(&dr, "auto")?;
        let cs = dr.extract(&(0..dr.shape().0).collect::<Vec<_>>(), &pivots);
        let w = cs.convert_to(&Dom::ZZ)?.to_dense();
        out.push(Module::submodule_from_matrix(zk, w, Z::one())?);
    }
    Ok(out)
}

/// `prime_decomp(p, ZK=ZK, dK=dK, radical=radical)` for the maximal order
/// `ZK` with discriminant `dK` of `T` (the parent's polynomial).
pub fn prime_decomp(
    p: &Z,
    zk: &Arc<Module>,
    dk: &Z,
    radical: Option<Arc<Module>>,
) -> NFResult<Vec<Arc<PrimeIdeal>>> {
    check_maximal_order(zk)?;
    let t = zk.parent().expect("a submodule").t().clone();
    let tc: Vec<Coef> = t.iter().map(|c| Coef::Int(c.clone())).collect();
    let dt = crate::euclidtools::dup_discriminant(&tc, &Dom::ZZ)?
        .as_int()
        .clone();
    // `dT // dK` and `f_squared % p`: zero raises ZeroDivisionError.
    if dk.is_zero() || p.is_zero() {
        return Err(NFError::Poly(crate::domain::PolyError::ZeroDivision));
    }
    // SymPy hangs on `p = +-1`, and decomposes `p = 4` in `QQ(sqrt(-3))`
    // into a "prime" ideal before failing an assertion.
    check_residue_characteristic(p)?;
    let f_squared = dt.div_floor(dk);
    if !f_squared.mod_floor(p).is_zero() {
        return easy_case(p, zk);
    }
    let radical = match radical {
        Some(r) => r,
        None => nilradical_mod_p(zk, p, None)?,
    };
    let mut stack = vec![radical];
    let mut primes = vec![];
    while let Some(i) = stack.pop() {
        let (nk, g) = compute_kernel(&i, p, zk)?;
        if nk.n == 1 {
            primes.push(maximal_ideal(&i, p, zk)?);
        } else {
            let fs = split_ideal(&i, p, &nk, &g, zk)?;
            stack.extend(fs);
        }
    }
    Ok(primes)
}

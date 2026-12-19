//! `dmp_alg_inject` and `dmp_lift` (`sympy/polys/densetools.py`): a
//! polynomial over `QQ<a>` (or a Gaussian domain) as one in `(a, X)` over
//! the ground, and its coefficients made rational by a resultant with the
//! minimal polynomial of `a`.

use num_traits::Zero as _;

use crate::densebasic::{Dmp, dmp_from_dict, dmp_to_dict};
use crate::domain::{Coef, Dom, PResult, PolyError};
use crate::euclidtools::dmp_resultant;

/// `dmp_alg_inject(f, u, K)`: `(F, u + 1, K.dom)` with `F` in `(a, X)`.
pub fn dmp_alg_inject(f: &Dmp, u: usize, k: &Dom) -> PResult<(Dmp, usize, Dom)> {
    let mut terms = vec![];
    let dom = match k {
        Dom::ZZ_I => Dom::ZZ,
        Dom::QQ_I => Dom::QQ,
        Dom::Alg(_) => Dom::QQ,
        _ => {
            return Err(PolyError::Domain(
                "computation can be done only in an algebraic domain".into(),
            ));
        }
    };
    let mut push = |a: usize, m: &[usize], c: Coef| {
        let mut monom = vec![a];
        monom.extend(m);
        terms.push((monom, c));
    };
    for (m, c) in dmp_to_dict(f, u) {
        match c {
            Coef::GInt(g) => {
                for (a, x) in [(0, &g.0), (1, &g.1)] {
                    if !x.is_zero() {
                        push(a, &m, Coef::Int(x.clone()));
                    }
                }
            }
            Coef::GRat(g) => {
                for (a, x) in [(0, &g.0), (1, &g.1)] {
                    if !x.is_zero() {
                        push(a, &m, Coef::Rat(x.clone()));
                    }
                }
            }
            Coef::Alg(v) => {
                let n = v.len();
                for (i, q) in v.iter().enumerate() {
                    if !q.is_zero() {
                        push(n - 1 - i, &m, Coef::Rat(q.clone()));
                    }
                }
            }
            _ => unreachable!("an algebraic coefficient"),
        }
    }
    Ok((dmp_from_dict(&terms, u + 1, &dom), u + 1, dom))
}

/// `dmp_lift(f, u, K)`: `res_a(minpoly(a), F(a, X))`, over `K.dom`.
pub fn dmp_lift(f: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    // The lift uses the norm order, also the order historically used in
    // SymPy after its internal degree sort (without a sign correction).
    if let Dom::Alg(a) = k {
        return super::norm::norm(f, u, &a.modulus);
    }
    let (big_f, v, k2) = dmp_alg_inject(f, u, k)?;
    let modulus: Vec<_> = [1, 0, 1].iter().map(|&n| k2.from_int(n)).collect();
    let n = modulus.len();
    let terms: Vec<_> = modulus
        .into_iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero())
        .map(|(i, c)| {
            let mut monom = vec![0; v + 1];
            monom[0] = n - 1 - i;
            (monom, c)
        })
        .collect();
    let p_a = dmp_from_dict(&terms, v, &k2);

    dmp_resultant(&p_a, &big_f, v, &k2)
}

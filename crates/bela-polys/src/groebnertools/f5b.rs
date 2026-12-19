//! `_f5b`: the F5B algorithm of Yao Sun and Dingkang Wang. Each
//! polynomial carries a signature (the path of its computation) and a
//! number (when it entered the basis); they tell many S-polynomials that
//! would reduce to zero apart, without reducing them.

use std::cmp::Ordering;
use std::sync::Arc;

use super::{key, monomial_divides, monomial_lcm, monomial_mul, red_groebner, sort_desc, term_div};
use crate::domain::{Coef, PResult};
use crate::rings::{Monom, PolyRing, SPoly};

/// A signature `(monomial, index)`.
pub type Sig = (Monom, usize);

/// A term `(monomial, coefficient)`.
pub type Term = (Monom, Coef);

/// A labeled polynomial `(signature, polynomial, number)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lbp {
    pub sig: Sig,
    pub poly: SPoly,
    pub num: usize,
}

/// A critical pair `(Sign(um*f), um, f, Sign(vm*g), vm, g)`: its
/// S-polynomial is `um*f - vm*g`.
#[derive(Clone, Debug, PartialEq)]
pub struct CritPair {
    pub sig_f: Sig,
    pub um: Term,
    pub f: Lbp,
    pub sig_g: Sig,
    pub vm: Term,
    pub g: Lbp,
}

/// `sig_key(s, order)`: `s < t` iff `s`'s index is larger, or the indices
/// are equal and `s`'s monomial is smaller.
pub fn sig_key(ring: &PolyRing, s: &Sig) -> (i64, Vec<i64>) {
    (-(s.1 as i64), key(ring, &s.0))
}

/// `sig_cmp(u, v, order)`: `-1` when `u < v`, else `1`.
fn sig_less(ring: &PolyRing, u: &Sig, v: &Sig) -> bool {
    u.1 > v.1 || (u.1 == v.1 && key(ring, &u.0) < key(ring, &v.0))
}

/// `sig_mult(s, m)`.
fn sig_mult(s: &Sig, m: &[usize]) -> Sig {
    (monomial_mul(&s.0, m), s.1)
}

/// `lbp_sub(f, g)`: the difference, labeled as the larger of `f` and `g`.
fn lbp_sub(f: &Lbp, g: &Lbp) -> Lbp {
    let max = if sig_less(&f.poly.ring, &f.sig, &g.sig) {
        g
    } else {
        f
    };
    Lbp {
        sig: max.sig.clone(),
        poly: f.poly.sub(&g.poly),
        num: max.num,
    }
}

/// `lbp_mul_term(f, cx)`.
fn lbp_mul_term(f: &Lbp, cx: &Term) -> Lbp {
    Lbp {
        sig: sig_mult(&f.sig, &cx.0),
        poly: f.poly.mul_term(&cx.0, &cx.1),
        num: f.num,
    }
}

/// `lbp_cmp(f, g) == -1`: `f`'s signature is smaller, or equal with a
/// larger number.
fn lbp_less(f: &Lbp, g: &Lbp) -> bool {
    sig_less(&f.poly.ring, &f.sig, &g.sig) || (f.sig == g.sig && f.num > g.num)
}

/// `lbp_key(f)`.
pub fn lbp_key(ring: &PolyRing, sig: &Sig, num: usize) -> ((i64, Vec<i64>), i64) {
    (sig_key(ring, sig), -(num as i64))
}

/// `cp_key(c, ring)`.
pub fn cp_key(ring: &PolyRing, c: &CritPair) -> [((i64, Vec<i64>), i64); 2] {
    [
        lbp_key(ring, &c.sig_f, c.f.num),
        lbp_key(ring, &c.sig_g, c.g.num),
    ]
}

/// `critical_pair(f, g, ring)`, the larger product first.
pub fn critical_pair(f: &Lbp, g: &Lbp, ring: &PolyRing) -> PResult<CritPair> {
    let (ltf, ltg) = (f.poly.lt(), g.poly.lt());
    let lt = (monomial_lcm(&ltf.0, &ltg.0), ring.dom.one());
    let um = term_div(ring, &lt, &ltf)?.expect("the lcm is a multiple");
    let vm = term_div(ring, &lt, &ltg)?.expect("the lcm is a multiple");
    // only the products with the leading terms are compared
    let lead = |p: &Lbp| Lbp {
        sig: p.sig.clone(),
        poly: p.poly.leading_term_poly(),
        num: p.num,
    };
    let fr = lbp_mul_term(&lead(f), &um);
    let gr = lbp_mul_term(&lead(g), &vm);
    Ok(if lbp_less(&fr, &gr) {
        CritPair {
            sig_f: gr.sig,
            um: vm,
            f: g.clone(),
            sig_g: fr.sig,
            vm: um,
            g: f.clone(),
        }
    } else {
        CritPair {
            sig_f: fr.sig,
            um,
            f: f.clone(),
            sig_g: gr.sig,
            vm,
            g: g.clone(),
        }
    })
}

/// `s_poly(cp)`: `um*f - vm*g`.
pub fn s_poly(cp: &CritPair) -> Lbp {
    lbp_sub(&lbp_mul_term(&cp.f, &cp.um), &lbp_mul_term(&cp.g, &cp.vm))
}

/// `is_rewritable_or_comparable(sign, num, B)`: whether a labeled
/// polynomial with this signature and number is redundant.
pub fn is_rewritable_or_comparable(sign: &Sig, num: usize, b: &[Lbp]) -> bool {
    b.iter().any(|h| {
        // comparable
        (sign.1 < h.sig.1 && monomial_divides(&h.poly.lm(), &sign.0))
            // rewritable
            || (sign.1 == h.sig.1 && num < h.num && monomial_divides(&h.sig.0, &sign.0))
    })
}

/// `f5_reduce(f, B)`: reduce `f` by the `h` in `B` whose leading terms
/// divide its leading term with `Sign(t*h) < Sign(f)`.
pub fn f5_reduce(f: &Lbp, b: &[Lbp]) -> PResult<Lbp> {
    let ring = f.poly.ring.clone();
    let mut f = f.clone();
    if f.poly.is_zero() {
        return Ok(f);
    }
    loop {
        let g = f.clone();
        for h in b {
            if h.poly.is_zero() || !monomial_divides(&h.poly.lm(), &f.poly.lm()) {
                continue;
            }
            let Some(t) = term_div(&ring, &f.poly.lt(), &h.poly.lt())? else {
                continue;
            };
            if sig_less(&ring, &sig_mult(&h.sig, &t.0), &f.sig) {
                f = lbp_sub(&f, &lbp_mul_term(h, &t));
                break;
            }
        }
        if g == f || f.poly.is_zero() {
            return Ok(f);
        }
    }
}

/// The pairs sorted so that `pop` takes the least (`sort(reverse=True)`).
fn sort_pairs(ring: &PolyRing, cp: &mut [CritPair]) {
    cp.sort_by_key(|c| std::cmp::Reverse(cp_key(ring, c)));
}

/// `_f5b(F, ring)`: the reduced, monic Groebner basis over a field.
pub fn f5b(f: &[SPoly], ring: &Arc<PolyRing>) -> PResult<Vec<SPoly>> {
    // reduce the polynomials ([BW] page 203)
    let mut b = f.to_vec();
    let f = loop {
        let f0 = std::mem::take(&mut b);
        for i in 0..f0.len() {
            let r = f0[i].rem_many(&f0[..i])?;
            if !r.is_zero() {
                b.push(r);
            }
        }
        if f0 == b {
            break f0;
        }
    };
    let mut b: Vec<Lbp> = f
        .into_iter()
        .enumerate()
        .map(|(i, p)| Lbp {
            sig: (ring.zero_monom(), i + 1),
            poly: p,
            num: i + 1,
        })
        .collect();
    b.sort_by_key(|x| std::cmp::Reverse(key(ring, &x.poly.lm())));
    let mut cp = vec![];
    for i in 0..b.len() {
        for j in i + 1..b.len() {
            cp.push(critical_pair(&b[i], &b[j], ring)?);
        }
    }
    sort_pairs(ring, &mut cp);
    let mut k = b.len();
    while let Some(c) = cp.pop() {
        if is_rewritable_or_comparable(&c.sig_f, c.f.num, &b)
            || is_rewritable_or_comparable(&c.sig_g, c.g.num, &b)
        {
            continue;
        }
        let s = s_poly(&c);
        let p = f5_reduce(&s, &b)?;
        let p = Lbp {
            sig: p.sig,
            poly: p.poly.monic()?,
            num: k + 1,
        };
        if p.poly.is_zero() {
            continue;
        }
        let one = std::slice::from_ref(&p);
        // drop the pairs p makes redundant
        cp.retain(|c| {
            !is_rewritable_or_comparable(&c.sig_f, c.f.num, one)
                && !is_rewritable_or_comparable(&c.sig_g, c.g.num, one)
        });
        // and add p's pairs that it doesn't
        for g in &b {
            if g.poly.is_zero() {
                continue;
            }
            let c = critical_pair(&p, g, ring)?;
            if is_rewritable_or_comparable(&c.sig_f, c.f.num, one)
                || is_rewritable_or_comparable(&c.sig_g, c.g.num, one)
            {
                continue;
            }
            cp.push(c);
        }
        sort_pairs(ring, &mut cp);
        // insert p into B, by decreasing leading monomial
        let m = key(ring, &p.poly.lm());
        let last = key(ring, &b[b.len() - 1].poly.lm());
        if m <= last {
            b.push(p);
        } else if let Some(i) = b
            .iter()
            .position(|q| m.cmp(&key(ring, &q.poly.lm())) == Ordering::Greater)
        {
            b.insert(i, p);
        }
        k += 1;
    }
    let h = b
        .iter()
        .map(|g| g.poly.monic())
        .collect::<PResult<Vec<_>>>()?;
    let mut h = red_groebner(&h)?;
    sort_desc(&mut h);
    Ok(h)
}

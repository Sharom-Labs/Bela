//! Sparse distributed modules (`sympy/polys/distributedmodules.py`):
//! elements of a free module `K[X]^n` as lists of terms `(monomial, c)`,
//! the monomial's first entry the index of the module generator, sorted by
//! decreasing monomial; Mora's and Buchberger's normal forms, and standard
//! bases with the sugar strategy and the chain criterion.

use crate::domain::{Coef, Dom, PResult};
use crate::orderings::MonomialKey;
use crate::rings::Monom;

/// A term `(monomial, coefficient)`, the monomial `(i, e_1, ..., e_n)`.
pub type Term = (Monom, Coef);
/// A module element: its terms by decreasing monomial.
pub type Sdm = Vec<Term>;

/// `sdm_monomial_mul(M, X)`: `M` times the ring monomial `X`.
pub fn sdm_monomial_mul(m: &[usize], x: &[usize]) -> Monom {
    let mut out = vec![m[0]];
    out.extend(m[1..].iter().zip(x).map(|(a, b)| a + b));
    out
}

/// `sdm_monomial_deg(M)`: the total degree of the ring part.
pub fn sdm_monomial_deg(m: &[usize]) -> usize {
    m[1..].iter().sum()
}

/// `sdm_monomial_lcm(A, B)`: the lcm of the ring parts, `A`'s index.
pub fn sdm_monomial_lcm(a: &[usize], b: &[usize]) -> Monom {
    let mut out = vec![a[0]];
    out.extend(a[1..].iter().zip(&b[1..]).map(|(x, y)| *x.max(y)));
    out
}

/// `sdm_monomial_divides(A, B)`: the same index, and `A`'s ring part
/// divides `B`'s.
pub fn sdm_monomial_divides(a: &[usize], b: &[usize]) -> bool {
    a[0] == b[0] && a[1..].iter().zip(&b[1..]).all(|(x, y)| x <= y)
}

/// `sdm_LC(f, K)`.
pub fn sdm_lc(f: &[Term], k: &Dom) -> Coef {
    f.first().map(|t| t.1.clone()).unwrap_or_else(|| k.zero())
}

/// `sdm_sort(f, O)`: by decreasing monomial.
pub fn sdm_sort<O: MonomialKey + ?Sized>(mut f: Sdm, o: &O) -> Sdm {
    f.sort_by_key(|t| std::cmp::Reverse(o.key(&t.0)));
    f
}

/// `sdm_strip(f)`: without the zero terms.
pub fn sdm_strip(f: Sdm) -> Sdm {
    f.into_iter().filter(|t| !t.1.is_zero()).collect()
}

/// `sdm_from_dict(d, O)`.
pub fn sdm_from_dict<O: MonomialKey + ?Sized>(d: Sdm, o: &O) -> Sdm {
    sdm_strip(sdm_sort(d, o))
}

/// `sdm_add(f, g, O, K)`.
pub fn sdm_add<O: MonomialKey + ?Sized>(f: &[Term], g: &[Term], o: &O, k: &Dom) -> Sdm {
    let mut h: Sdm = f.to_vec();
    for (m, c) in g {
        match h.iter().position(|t| t.0 == *m) {
            Some(i) => {
                let s = k.add(&h[i].1, c);
                if s.is_zero() {
                    h.remove(i);
                } else {
                    h[i].1 = s;
                }
            }
            None => h.push((m.clone(), c.clone())),
        }
    }
    sdm_from_dict(h, o)
}

/// `sdm_mul_term(f, (X, c), O, K)`: `f` times the term `c X`.
pub fn sdm_mul_term(f: &[Term], x: &[usize], c: &Coef, k: &Dom) -> Sdm {
    if f.is_empty() || c.is_zero() {
        return vec![];
    }
    f.iter()
        .map(|(m, fc)| {
            let fc = if k.is_one(c) {
                fc.clone()
            } else {
                k.mul(fc, c)
            };
            (sdm_monomial_mul(m, x), fc)
        })
        .collect()
}

/// `sdm_deg(f)`: the largest total degree of a term.
pub fn sdm_deg(f: &[Term]) -> usize {
    f.iter()
        .map(|t| sdm_monomial_deg(&t.0))
        .max()
        .expect("a nonzero element")
}

/// `sdm_ecart(f)`: `sdm_deg(f)` minus the leading monomial's degree.
pub fn sdm_ecart(f: &[Term]) -> usize {
    sdm_deg(f) - sdm_monomial_deg(&f[0].0)
}

/// `sdm_spoly(f, g, O, K, phantom)`: the S-polynomial (and, with
/// `phantom = (fp, gp)`, the same combination of `fp` and `gp`).
pub fn sdm_spoly<O: MonomialKey + ?Sized>(
    f: &[Term],
    g: &[Term],
    o: &O,
    k: &Dom,
    phantom: Option<(&[Term], &[Term])>,
) -> PResult<(Sdm, Option<Sdm>)> {
    let zero = || Ok((vec![], phantom.map(|_| vec![])));
    if f.is_empty() || g.is_empty() {
        return zero();
    }
    let (lm1, lm2) = (&f[0].0, &g[0].0);
    if lm1[0] != lm2[0] {
        return zero();
    }
    let lcm: Monom = lm1[1..]
        .iter()
        .zip(&lm2[1..])
        .map(|(a, b)| *a.max(b))
        .collect();
    let m1: Monom = lcm.iter().zip(&lm1[1..]).map(|(a, b)| a - b).collect();
    let m2: Monom = lcm.iter().zip(&lm2[1..]).map(|(a, b)| a - b).collect();
    let c = k.quo(&k.neg(&sdm_lc(f, k)), &sdm_lc(g, k))?;
    let comb = |a: &[Term], b: &[Term]| {
        sdm_add(
            &sdm_mul_term(a, &m1, &k.one(), k),
            &sdm_mul_term(b, &m2, &c, k),
            o,
            k,
        )
    };
    let r1 = comb(f, g);
    Ok((r1, phantom.map(|(fp, gp)| comb(fp, gp))))
}

/// A normal form algorithm of `sdm_groebner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormalForm {
    Mora,
    Buchberger,
}

/// `sdm_nf_mora(f, G, O, K, phantom)`: Mora's weak normal form (the
/// reducer of least ecart first; a reducer of larger ecart joins `G`).
pub fn sdm_nf_mora<O: MonomialKey + ?Sized>(
    f: &[Term],
    g: &[Sdm],
    o: &O,
    k: &Dom,
    phantom: Option<(Sdm, Vec<Sdm>)>,
) -> PResult<(Sdm, Option<Sdm>)> {
    let mut h = f.to_vec();
    let mut t: Vec<Sdm> = g.to_vec();
    let (mut hp, mut tp, ph) = match phantom {
        Some((hp, tp)) => (hp, tp, true),
        None => (vec![], vec![vec![]; g.len()], false),
    };
    while !h.is_empty() {
        let mut best: Option<(usize, usize)> = None;
        for (i, gi) in t.iter().enumerate() {
            if i < tp.len() && sdm_monomial_divides(&gi[0].0, &h[0].0) {
                let e = sdm_ecart(gi);
                if best.is_none_or(|(_, b)| e < b) {
                    best = Some((i, e));
                }
            }
        }
        let Some((i, e)) = best else { break };
        let (gi, gpi) = (t[i].clone(), tp[i].clone());
        if e > sdm_ecart(&h) {
            t.push(h.clone());
            if ph {
                tp.push(hp.clone());
            } else {
                tp.push(vec![]);
            }
        }
        let (h2, hp2) = sdm_spoly(&h, &gi, o, k, ph.then_some((&hp[..], &gpi[..])))?;
        h = h2;
        if let Some(hp2) = hp2 {
            hp = hp2;
        }
    }
    Ok((h, ph.then_some(hp)))
}

/// `sdm_nf_buchberger(f, G, O, K, phantom)`: reduce the leading term by
/// the first `g` whose leading monomial divides it.
pub fn sdm_nf_buchberger<O: MonomialKey + ?Sized>(
    f: &[Term],
    g: &[Sdm],
    o: &O,
    k: &Dom,
    phantom: Option<(Sdm, Vec<Sdm>)>,
) -> PResult<(Sdm, Option<Sdm>)> {
    let mut h = f.to_vec();
    let (mut hp, tp, ph) = match phantom {
        Some((hp, tp)) => (hp, tp, true),
        None => (vec![], vec![vec![]; g.len()], false),
    };
    while !h.is_empty() {
        let Some(i) =
            (0..g.len().min(tp.len())).find(|&i| sdm_monomial_divides(&g[i][0].0, &h[0].0))
        else {
            break;
        };
        let (h2, hp2) = sdm_spoly(&h, &g[i], o, k, ph.then_some((&hp[..], &tp[i][..])))?;
        h = h2;
        if let Some(hp2) = hp2 {
            hp = hp2;
        }
    }
    Ok((h, ph.then_some(hp)))
}

/// `sdm_nf_buchberger_reduced(f, G, O, K)`: the reduced normal form.
pub fn sdm_nf_buchberger_reduced<O: MonomialKey + ?Sized>(
    f: &[Term],
    g: &[Sdm],
    o: &O,
    k: &Dom,
) -> PResult<Sdm> {
    let mut h: Sdm = vec![];
    let mut r = f.to_vec();
    while !r.is_empty() {
        r = sdm_nf_buchberger(&r, g, o, k, None)?.0;
        if let Some(lt) = r.first().cloned() {
            h = sdm_add(&h, &[lt], o, k);
            r.remove(0);
        }
    }
    Ok(h)
}

fn nf<O: MonomialKey + ?Sized>(
    which: NormalForm,
    f: &[Term],
    g: &[Sdm],
    o: &O,
    k: &Dom,
    phantom: Option<(Sdm, Vec<Sdm>)>,
) -> PResult<(Sdm, Option<Sdm>)> {
    match which {
        NormalForm::Mora => sdm_nf_mora(f, g, o, k, phantom),
        NormalForm::Buchberger => sdm_nf_buchberger(f, g, o, k, phantom),
    }
}

/// A critical pair `(i, j, sugar, lcm of the leading monomials)`.
type Pair = (usize, usize, usize, Monom);

struct Standard<'a, O: MonomialKey + ?Sized> {
    o: &'a O,
    s: Vec<Sdm>,
    sugars: Vec<usize>,
    p: Vec<Pair>,
    _k: &'a Dom,
}

impl<O: MonomialKey + ?Sized> Standard<'_, O> {
    fn key(&self, p: &Pair) -> (usize, Vec<i64>, usize) {
        (p.2, self.o.key(&p.3), p.1)
    }

    fn ssugar(&self, i: usize, j: usize) -> usize {
        let (lmi, lmj) = (&self.s[i][0].0, &self.s[j][0].0);
        let a = self.sugars[i] as i64 - sdm_monomial_deg(lmi) as i64;
        let b = self.sugars[j] as i64 - sdm_monomial_deg(lmj) as i64;
        (a.max(b) + sdm_monomial_deg(&sdm_monomial_lcm(lmi, lmj)) as i64) as usize
    }

    /// `update(f, sugar, P)`: add `f` and its pairs.
    fn update(&mut self, f: Sdm, sugar: usize) {
        if f.is_empty() {
            return;
        }
        let k = self.s.len();
        let lmf = f[0].0.clone();
        self.s.push(f);
        self.sugars.push(sugar);
        // the chain criterion
        let s = &self.s;
        self.p.retain(|(i, j, _, t)| {
            if lmf[0] != t[0] {
                return true;
            }
            let tik = sdm_monomial_lcm(&lmf, &s[*i][0].0);
            let tjk = sdm_monomial_lcm(&lmf, &s[*j][0].0);
            !(tik != *t
                && tjk != *t
                && sdm_monomial_divides(&tik, t)
                && sdm_monomial_divides(&tjk, t))
        });
        let mut n: Vec<Pair> = (0..k)
            .filter(|&i| lmf[0] == self.s[i][0].0[0])
            .map(|i| {
                (
                    i,
                    k,
                    self.ssugar(i, k),
                    sdm_monomial_lcm(&lmf, &self.s[i][0].0),
                )
            })
            .collect();
        n.sort_by_key(|p| self.key(p));
        let mut remove = vec![false; n.len()];
        for i in 0..n.len() {
            for j in i + 1..n.len() {
                if sdm_monomial_divides(&n[i].3, &n[j].3) {
                    remove[j] = true;
                }
            }
        }
        let kept: Vec<Pair> = n
            .into_iter()
            .zip(remove)
            .filter(|(_, r)| !r)
            .map(|(p, _)| p)
            .collect();
        self.p.extend(kept.into_iter().rev());
        let o = self.o;
        self.p.sort_by(|a, b| {
            let ka = (a.2, o.key(&a.3), a.1);
            let kb = (b.2, o.key(&b.3), b.1);
            kb.cmp(&ka)
        });
    }
}

/// `sdm_groebner(G, NF, O, K, extended)`: a standard basis (and, with
/// `extended`, each element as a combination of `G`).
pub fn sdm_groebner<O: MonomialKey + ?Sized>(
    g: &[Sdm],
    which: NormalForm,
    o: &O,
    k: &Dom,
    extended: bool,
) -> PResult<(Vec<Sdm>, Vec<Sdm>)> {
    let Some(first) = g.iter().find(|f| !f.is_empty()) else {
        return Ok((vec![], vec![]));
    };
    let numgens = first[0].0.len() - 1;
    let mut st = Standard {
        o,
        s: vec![],
        sugars: vec![],
        p: vec![],
        _k: k,
    };
    let mut coefficients: Vec<Sdm> = vec![];
    for (i, f) in g.iter().enumerate() {
        let sugar = if f.is_empty() { 0 } else { sdm_deg(f) };
        st.update(f.clone(), sugar);
        if extended && !f.is_empty() {
            let mut m = vec![i];
            m.extend(vec![0; numgens]);
            coefficients.push(sdm_from_dict(vec![(m, k.one())], o));
        }
    }
    while let Some((i, j, _, _)) = st.p.pop() {
        let (f, gj) = (st.s[i].clone(), st.s[j].clone());
        let h = if extended {
            let (sp, coeff) = sdm_spoly(
                &f,
                &gj,
                o,
                k,
                Some((&coefficients[i][..], &coefficients[j][..])),
            )?;
            let (h, hcoeff) = nf(
                which,
                &sp,
                &st.s,
                o,
                k,
                Some((coeff.unwrap_or_default(), coefficients.clone())),
            )?;
            if !h.is_empty() {
                coefficients.push(hcoeff.unwrap_or_default());
            }
            h
        } else {
            let (sp, _) = sdm_spoly(&f, &gj, o, k, None)?;
            nf(which, &sp, &st.s, o, k, None)?.0
        };
        let sugar = st.ssugar(i, j);
        st.update(h, sugar);
    }
    // interreduce: drop each element whose leading monomial another's
    // divides (of two with the same leading monomial, the later)
    let s = st.s;
    let mut keep = vec![true; s.len()];
    for b in 0..s.len() {
        for a in 0..s.len() {
            if a != b && keep[a] && keep[b] && sdm_monomial_divides(&s[a][0].0, &s[b][0].0) {
                if s[a][0].0 == s[b][0].0 && a > b {
                    continue;
                }
                keep[b] = false;
            }
        }
    }
    let mut l: Vec<usize> = (0..s.len()).filter(|&i| keep[i]).collect();
    l.sort_by(|&a, &b| o.key(&s[b][0].0).cmp(&o.key(&s[a][0].0)));
    let res = l.iter().map(|&i| s[i].clone()).collect();
    let coeffs = if extended {
        l.iter().map(|&i| coefficients[i].clone()).collect()
    } else {
        vec![]
    };
    Ok((res, coeffs))
}

//! Real root isolation by the Vincent-Akritas-Strzebonski continued-fraction
//! method, and real root counting with Sturm sequences.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use super::bounds::{dup_sturm, lower_bound_int};
use super::disjoin::real_isolate_and_disjoin;
use super::interval::RealInterval;
use super::refine::{Refinement, inner_refine, mobius_to_interval, step_refine, to_zz};
use super::zpoly::{self, ZPoly};
use super::{Interval, Mobius, qcmp};
use bela_polys::densebasic::{dup_convert, dup_degree};
use bela_polys::densetools::{dup_eval, dup_sign_variations};
use bela_polys::domain::{Coef, Dom, PResult};
use bela_polys::sqfreetools::dup_sqf_list;

fn refine_to_eps(f: ZPoly, m: Mobius, eps: Option<&BigRational>, fast: bool) -> (ZPoly, Mobius) {
    let r = Refinement {
        eps,
        fast,
        ..Refinement::default()
    };
    inner_refine(f, m, r)
}

/// `dup_inner_isolate_real_roots(f, K, eps, fast)`: the positive roots of
/// `f`, each as a Möbius transform with its transformed polynomial.
pub fn inner_isolate_real_roots(
    f: ZPoly,
    eps: Option<&BigRational>,
    fast: bool,
) -> Vec<(ZPoly, Mobius)> {
    let one = BigInt::one;
    let identity: Mobius = [one(), BigInt::zero(), BigInt::zero(), one()];
    let k = zpoly::sign_variations(&f) as i64;
    if k == 0 {
        return vec![];
    }
    if k == 1 {
        return vec![refine_to_eps(f, identity, eps, fast)];
    }
    let (mut roots, mut stack) = (vec![], vec![(identity, f, k)]);
    // `x**n * f(1/x + 1)`, without a root at 0.
    let flip = |f: &ZPoly| {
        let g = zpoly::shift1(&zpoly::reverse(f));
        if zpoly::tc_is_zero(&g) {
            zpoly::rshift1(g)
        } else {
            g
        }
    };
    while let Some(([mut a, mut b, mut c, mut d], mut f, mut k)) = stack.pop() {
        let mut big_a = lower_bound_int(&f);
        if fast && big_a > BigInt::from(16) {
            f = zpoly::scale(&f, &big_a);
            a *= &big_a;
            c *= &big_a;
            big_a = one();
        }
        if big_a >= one() {
            f = zpoly::shift(&f, &big_a);
            b += &big_a * &a;
            d += &big_a * &c;
            if zpoly::tc_is_zero(&f) {
                roots.push((f.clone(), [b.clone(), b.clone(), d.clone(), d.clone()]));
                f = zpoly::rshift1(f);
            }
            k = zpoly::sign_variations(&f) as i64;
            if k == 0 {
                continue;
            }
            if k == 1 {
                roots.push(refine_to_eps(f, [a, b, c, d], eps, fast));
                continue;
            }
        }
        let mut f1 = Some(zpoly::shift1(&f));
        let mut m1: Mobius = [a.clone(), &a + &b, c.clone(), &c + &d];
        let mut r = 0;
        if zpoly::tc_is_zero(f1.as_ref().unwrap()) {
            let g = f1.take().unwrap();
            roots.push((
                g.clone(),
                [m1[1].clone(), m1[1].clone(), m1[3].clone(), m1[3].clone()],
            ));
            f1 = Some(zpoly::rshift1(g));
            r = 1;
        }
        let mut k1 = zpoly::sign_variations(f1.as_ref().unwrap()) as i64;
        let mut k2 = k - k1 - r;
        let mut m2: Mobius = [b.clone(), &a + &b, d.clone(), &c + &d];
        let mut f2 = None;
        if k2 > 1 {
            let g = flip(&f);
            k2 = zpoly::sign_variations(&g) as i64;
            f2 = Some(g);
        }
        if k1 < k2 {
            std::mem::swap(&mut m1, &mut m2);
            std::mem::swap(&mut f1, &mut f2);
            std::mem::swap(&mut k1, &mut k2);
        }
        if k1 == 0 {
            continue;
        }
        let f1 = f1.unwrap_or_else(|| flip(&f));
        if k1 == 1 {
            roots.push(refine_to_eps(f1, m1, eps, fast));
        } else {
            stack.push((m1, f1, k1));
        }
        if k2 == 0 {
            continue;
        }
        let f2 = f2.unwrap_or_else(|| flip(&f));
        if k2 == 1 {
            roots.push(refine_to_eps(f2, m2, eps, fast));
        } else {
            stack.push((m2, f2, k2));
        }
    }
    roots
}

/// The bounds `(inf, sup)` the isolation is restricted to.
#[derive(Clone, Copy, Default)]
pub struct Bounds<'a> {
    pub inf: Option<&'a BigRational>,
    pub sup: Option<&'a BigRational>,
}

impl Bounds<'_> {
    fn any(&self) -> bool {
        self.inf.is_some() || self.sup.is_some()
    }

    /// Whether `0` lies in `[inf, sup]`.
    pub fn contains_zero(&self) -> bool {
        self.inf.is_none_or(|x| !x.is_positive()) && self.sup.is_none_or(|x| !x.is_negative())
    }
}

/// `_discard_if_outside_interval(f, M, inf, sup, K, negative, fast, True)`.
fn discard_if_outside(
    mut f: ZPoly,
    mut m: Mobius,
    bounds: Bounds<'_>,
    negative: bool,
    fast: bool,
) -> Option<(ZPoly, Mobius)> {
    loop {
        let (mut u, mut v) = mobius_to_interval(&m);
        if negative {
            (u, v) = (-v, -u);
        }
        let above_inf = bounds.inf.is_none_or(|x| qcmp(&u, x).is_ge());
        let below_sup = bounds.sup.is_none_or(|x| qcmp(&v, x).is_le());
        if above_inf && below_sup {
            return Some((f, m));
        }
        if bounds.sup.is_some_and(|x| qcmp(&u, x).is_gt())
            || bounds.inf.is_some_and(|x| qcmp(&v, x).is_lt())
        {
            return None;
        }
        (f, m) = step_refine(f, m, fast);
    }
}

/// `dup_inner_isolate_positive_roots(f, K, eps, inf, sup, fast, mobius=True)`.
pub fn inner_isolate_positive_roots(
    f: &[BigInt],
    eps: Option<&BigRational>,
    bounds: Bounds<'_>,
    fast: bool,
) -> Vec<(ZPoly, Mobius)> {
    if bounds.sup.is_some_and(Signed::is_negative) {
        return vec![];
    }
    let roots = inner_isolate_real_roots(f.to_vec(), eps, fast);
    if !bounds.any() {
        return roots;
    }
    roots
        .into_iter()
        .filter_map(|(f, m)| discard_if_outside(f, m, bounds, false, fast))
        .collect()
}

/// `dup_inner_isolate_negative_roots(f, K, inf, sup, eps, fast, mobius=True)`:
/// the roots of `f(-x)`.
pub fn inner_isolate_negative_roots(
    f: &[BigInt],
    eps: Option<&BigRational>,
    bounds: Bounds<'_>,
    fast: bool,
) -> Vec<(ZPoly, Mobius)> {
    if bounds.inf.is_some_and(|x| !x.is_negative()) {
        return vec![];
    }
    let roots = inner_isolate_real_roots(zpoly::mirror(f), eps, fast);
    if !bounds.any() {
        return roots;
    }
    roots
        .into_iter()
        .filter_map(|(f, m)| discard_if_outside(f, m, bounds, true, fast))
        .collect()
}

/// The interval of a negative root isolated through `f(-x)`.
pub(crate) fn negated_interval(m: &Mobius) -> Interval {
    let (u, v) = mobius_to_interval(m);
    (-v, -u)
}

/// `_isolate_zero(f, K, inf, sup)`: the multiplicity of the root at zero when
/// it lies in the bounds, and `f` without it.
pub(crate) fn isolate_zero(f: &[BigInt], bounds: Bounds<'_>) -> (Option<usize>, ZPoly) {
    let (j, f) = zpoly::terms_gcd(f);
    let zero = (j > 0 && bounds.contains_zero()).then_some(j);
    (zero, f)
}

fn zero_interval() -> Interval {
    (BigRational::zero(), BigRational::zero())
}

/// The square-free isolation over `ZZ`, with the polynomial the intervals
/// belong to (`f` without its root at zero).
fn isolate_real_roots_sqf_zz(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    bounds: Bounds<'_>,
    fast: bool,
) -> PResult<(Vec<Interval>, ZPoly)> {
    let f = to_zz(f, k, "isolation of real roots")?;
    if dup_degree_z(&f) <= 0 {
        return Ok((vec![], f));
    }
    let (zero, f) = isolate_zero(&f, bounds);
    let mut roots: Vec<Interval> = inner_isolate_negative_roots(&f, eps, bounds, fast)
        .iter()
        .map(|(_, m)| negated_interval(m))
        .collect();
    roots.extend(zero.map(|_| zero_interval()));
    roots.extend(
        inner_isolate_positive_roots(&f, eps, bounds, fast)
            .iter()
            .map(|(_, m)| mobius_to_interval(m)),
    );
    roots.sort();
    Ok((roots, f))
}

fn dup_degree_z(f: &[BigInt]) -> i64 {
    f.len() as i64 - 1
}

/// `dup_isolate_real_roots_sqf(f, K, eps, inf, sup, fast)`: isolating
/// intervals of the real roots of a square-free `f` over `ZZ` or `QQ`.
pub fn dup_isolate_real_roots_sqf(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    fast: bool,
) -> PResult<Vec<Interval>> {
    Ok(isolate_real_roots_sqf_zz(f, k, eps, Bounds { inf, sup }, fast)?.0)
}

/// `dup_isolate_real_roots_sqf(..., blackbox=True)`.
pub fn dup_isolate_real_roots_sqf_blackbox(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    fast: bool,
) -> PResult<Vec<RealInterval>> {
    let (roots, f) = isolate_real_roots_sqf_zz(f, k, eps, Bounds { inf, sup }, fast)?;
    roots
        .iter()
        .map(|(s, t)| RealInterval::new(s, t, &f))
        .collect()
}

type Multiplicities = Vec<(Interval, usize)>;

/// `dup_isolate_real_roots(f, K, eps, inf, sup, fast)`: isolating intervals
/// of the distinct real roots of `f`, with their multiplicities.
pub fn dup_isolate_real_roots(
    f: &[Coef],
    k: &Dom,
    eps: Option<&BigRational>,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
    fast: bool,
) -> PResult<Vec<(Interval, usize)>> {
    let bounds = Bounds { inf, sup };
    let f = to_zz(f, k, "isolation of real roots")?;
    if dup_degree_z(&f) <= 0 {
        return Ok(vec![]);
    }
    let (zero, f) = isolate_zero(&f, bounds);
    let (_, factors) = dup_sqf_list(&zpoly::to_coefs(&f), &Dom::ZZ, false)?;
    let factors: Vec<(ZPoly, usize)> = factors
        .iter()
        .map(|(g, m)| (zpoly::from_coefs(g), *m))
        .collect();
    let (neg, pos): (Multiplicities, Multiplicities) = if factors.len() == 1 {
        let (g, m) = &factors[0];
        let neg = inner_isolate_negative_roots(g, eps, bounds, fast)
            .iter()
            .map(|(_, n)| (negated_interval(n), *m))
            .collect();
        let pos = inner_isolate_positive_roots(g, eps, bounds, fast)
            .iter()
            .map(|(_, n)| (mobius_to_interval(n), *m))
            .collect();
        (neg, pos)
    } else {
        let (neg, pos) = real_isolate_and_disjoin(&factors, eps, bounds, false, fast);
        let strip = |v: Vec<(Interval, usize, _)>| v.into_iter().map(|(i, m, _)| (i, m)).collect();
        (strip(neg), strip(pos))
    };
    let mut roots = neg;
    roots.extend(zero.map(|j| (zero_interval(), j)));
    roots.extend(pos);
    // Ties on the interval compare the multiplicities.
    roots.sort();
    Ok(roots)
}

/// `dup_count_real_roots(f, K, inf, sup)`: the number of distinct real roots
/// of `f` in `[inf, sup]`.
pub fn dup_count_real_roots(
    f: &[Coef],
    k: &Dom,
    inf: Option<&BigRational>,
    sup: Option<&BigRational>,
) -> PResult<usize> {
    if dup_degree(f) <= 0 {
        return Ok(0);
    }
    if let Some(n) = super::sturm_zz::count_real_roots(f, k, inf, sup) {
        return n;
    }
    let (f, k) = if k.is_field() {
        (f.to_vec(), k.clone())
    } else {
        let kf = k.get_field();
        (dup_convert(f, k, &kf), kf)
    };
    // SymPy builds the whole Sturm sequence and only then rejects the domain
    // in `dup_sign_variations`, whose support depends on the domain alone.
    // The sequence itself cannot fail over a field, so reject the domain
    // first: over EX every coefficient zero test may need a minimal
    // polynomial, and over a rational function field such as ZZ(a, b) the
    // subresultant coefficients swell (seconds for the degree-16 resultant
    // of `log_to_real` in Wester's W23).
    dup_sign_variations(&[], &k)?;
    let sturm = dup_sturm(&f, &k)?;
    let at = |x: Option<&BigRational>, mirror: bool| {
        let values: Vec<Coef> = sturm
            .iter()
            .map(|s| match x {
                Some(x) => dup_eval(
                    s,
                    &k.convert_from(&Coef::Rat(x.clone()), &Dom::QQ).expect("QQ"),
                    &k,
                ),
                None => {
                    let lc = bela_polys::densebasic::dup_lc(s, &k);
                    if mirror && dup_degree(s) % 2 != 0 {
                        k.neg(&lc)
                    } else {
                        lc
                    }
                }
            })
            .collect();
        dup_sign_variations(&values, &k).map(|n| n as i64)
    };
    let mut count = (at(inf, true)? - at(sup, false)?).unsigned_abs() as usize;
    if let Some(x) = inf {
        let x = k.convert_from(&Coef::Rat(x.clone()), &Dom::QQ)?;
        if dup_eval(&f, &x, &k).is_zero() {
            count += 1;
        }
    }
    Ok(count)
}

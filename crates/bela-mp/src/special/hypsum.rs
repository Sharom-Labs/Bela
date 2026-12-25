//! Generic hypergeometric series: `make_hyp_summator` of mpmath's
//! `libmp/libhyper.py` (the code it generates, run as an interpreter over
//! the parameter types) and `ctx.hypsum` of `ctx_mp.py`, which picks the
//! working precision and retries while the sum cancels.

use std::collections::BTreeMap;

use num_integer::Integer;
use num_traits::{One, Signed, Zero};

use super::ctx::{Er, Kw, R, go_on, prec, value_err};
use super::value::V;
use crate::int::{Int, bitcount, shl, shr};
use crate::mpc::Mpc;
use crate::mpf::*;

/// A parameter type of `ctx._convert_param`: `'Z'`, `'Q'`, `'R'`, `'C'`
/// or `'U'` (inf/nan).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    Z,
    Q,
    R,
    C,
    U,
}

/// A parameter and its type, as `ctx._convert_param` returns them.
pub(crate) type Param = (V, Ty);

/// `ctx._convert_param(x)`.
pub(crate) fn convert_param(x: &V) -> Param {
    let v = match x {
        V::Z(n) => return (V::Z(n.clone()), Ty::Z),
        V::Q(p, q) => {
            if p.mod_floor(q).is_zero() {
                return (V::Z(p.div_floor(q)), Ty::Z);
            }
            return (x.clone(), Ty::Q);
        }
        V::C((re, im)) => {
            if !im.is_zero() {
                return (x.clone(), Ty::C);
            }
            re.clone()
        }
        V::R(r) => r.clone(),
    };
    if !v.man.is_zero() {
        if v.exp.clone() >= -4 {
            let man = if v.sign == 1 {
                -v.man.clone()
            } else {
                v.man.clone()
            };
            if v.exp.clone() >= 0 {
                return (V::Z(shl(&man, v.exp.clone())), Ty::Z);
            }
            return (
                super::value::mpq(man, shl(&Int::one(), -v.exp.clone())),
                Ty::Q,
            );
        }
        return (V::R(v), Ty::R);
    }
    if v.exp.clone() == 0 {
        return (V::int(0), Ty::Z);
    }
    (x.clone(), Ty::U)
}

/// `fixed(x, wp)`: an mpf as a fixed-point integer (the summator's
/// `xm << offset` / `xm >> -offset`).
fn fixed(x: &Mpf, wp: i64) -> Int {
    let m = if x.sign == 1 {
        -x.man.clone()
    } else {
        x.man.clone()
    };
    let off = x.exp.clone() + wp;
    if off >= 0 {
        shl(&m, off)
    } else {
        shr(&m, -off)
    }
}

fn fdiv(a: &Int, b: &Int) -> Int {
    a.div_floor(b)
}

/// The summator's result: the sum (rounded to `prec`), whether it is
/// complex, and its magnitude.
#[derive(Clone)]
pub(super) struct Sum {
    pub(super) re: Mpf,
    pub(super) im: Option<Mpf>,
    pub(super) magn: i64,
}

/// A value as a hashable key.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum VKey {
    Z(Int),
    Q(Int, Int),
    R(Mpf),
    C(Mpc),
}

pub(super) fn vkey(v: &V) -> VKey {
    match v {
        V::Z(n) => VKey::Z(n.clone()),
        V::Q(n, d) => VKey::Q(n.clone(), d.clone()),
        V::R(x) => VKey::R(x.clone()),
        V::C(z) => VKey::C(z.clone()),
    }
}

type SumKey = (
    usize,
    Vec<VKey>,
    Vec<Ty>,
    VKey,
    i64,
    i64,
    i64,
    Vec<i64>,
    Option<i64>,
);

/// [`summator`], with its results kept for a while (per thread, a few
/// hundred): hypergeometric combinations evaluate the same series again.
#[allow(clippy::too_many_arguments)]
fn summator_cached(
    p: usize,
    coeffs: &[V],
    types: &[Ty],
    z: &V,
    prec: i64,
    wp: i64,
    epsshift: i64,
    mag_check: &mut BTreeMap<i64, Option<i64>>,
    maxterms: Option<i64>,
) -> R<Sum> {
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};
    type Cache = (HashMap<SumKey, (Sum, Vec<Option<i64>>)>, VecDeque<SumKey>);
    thread_local! {
        static SUMS: RefCell<Cache> = RefCell::new(Default::default());
    }
    if wp > 4096 {
        return summator(p, coeffs, types, z, prec, wp, epsshift, mag_check, maxterms);
    }
    let key: SumKey = (
        p,
        coeffs.iter().map(vkey).collect(),
        types.to_vec(),
        vkey(z),
        prec,
        wp,
        epsshift,
        mag_check.keys().copied().collect(),
        maxterms,
    );
    if let Some((s, mags)) = SUMS.with(|c| c.borrow().0.get(&key).cloned()) {
        for (slot, m) in mag_check.values_mut().zip(mags) {
            *slot = m;
        }
        return Ok(s);
    }
    let s = summator(p, coeffs, types, z, prec, wp, epsshift, mag_check, maxterms)?;
    SUMS.with(|c| {
        let (map, order) = &mut *c.borrow_mut();
        if order.len() == 512 {
            let old = order.pop_front().expect("full");
            map.remove(&old);
        }
        order.push_back(key.clone());
        map.insert(key, (s.clone(), mag_check.values().copied().collect()));
    });
    Ok(s)
}

/// `hypsum_<p>_<q>_<types>(coeffs, z, prec, wp, epsshift,
/// magnitude_check, **kwargs)`.
#[allow(clippy::too_many_arguments)]
fn summator(
    p: usize,
    coeffs: &[V],
    types: &[Ty],
    z: &V,
    prec: i64,
    wp: i64,
    epsshift: i64,
    mag_check: &mut BTreeMap<i64, Option<i64>>,
    maxterms: Option<i64>,
) -> R<Sum> {
    summator_with(
        p, coeffs, types, z, prec, wp, epsshift, mag_check, maxterms, true,
    )
}

/// [`summator`], running the loop on stack integers while they fit when
/// `fixed` is set (T0727); the bigint loop alone otherwise.
#[allow(clippy::too_many_arguments)]
pub(super) fn summator_with(
    p: usize,
    coeffs: &[V],
    types: &[Ty],
    z: &V,
    prec: i64,
    wp: i64,
    epsshift: i64,
    mag_check: &mut BTreeMap<i64, Option<i64>>,
    maxterms: Option<i64>,
    fixed_loop: bool,
) -> R<Sum> {
    go_on()?;
    let have_complex_param = types.contains(&Ty::C);
    let have_complex_arg = z.is_complex();
    let have_complex = have_complex_param || have_complex_arg;
    let max = maxterms.unwrap_or(wp * 100);
    let high = Int::one() << epsshift as usize;
    let low = -&high;
    let one = Int::one() << wp as usize;
    let (mut sre, mut pre) = (one.clone(), one.clone());
    let (mut sim, mut pim) = (Int::zero(), Int::zero());
    let (zre, zim) = match z {
        V::C((a, b)) => (fixed(a, wp), fixed(b, wp)),
        V::R(a) => (fixed(a, wp), Int::zero()),
        _ => unreachable!(),
    };
    // Parameter state, by kind, in index order.
    let (mut aint, mut bint) = (Vec::new(), Vec::new());
    let (mut arat, mut brat) = (Vec::new(), Vec::new());
    let (mut areal, mut breal) = (Vec::new(), Vec::new());
    let (mut acomplex, mut bcomplex) = (Vec::new(), Vec::new());
    for (i, (c, t)) in coeffs.iter().zip(types).enumerate() {
        let a = i < p;
        match t {
            Ty::Z => {
                let V::Z(n) = c else { unreachable!() };
                if a { &mut aint } else { &mut bint }.push(n.clone());
            }
            Ty::Q => {
                let V::Q(n, d) = c else { unreachable!() };
                if a { &mut arat } else { &mut brat }.push((n.clone(), d.clone()));
            }
            Ty::R => {
                let x = c.mpf().expect("real");
                if a { &mut areal } else { &mut breal }.push(fixed(&x, wp));
            }
            Ty::C => {
                let (re, im): Mpc = c.mpc();
                if a { &mut acomplex } else { &mut bcomplex }
                    .push((fixed(&re, wp), fixed(&im, wp)));
            }
            Ty::U => return value_err(""),
        }
    }
    let cancellable = areal.len().min(breal.len());
    let has_multiplier = !(aint.is_empty() && arat.is_empty() && brat.is_empty());
    let mut n: i64 = 1;
    let mut converged = false;
    if fixed_loop {
        let setup = super::hypsum_fixed::Setup {
            wp,
            epsshift,
            max,
            have_complex,
            have_complex_arg,
            zre: &zre,
            zim: &zim,
        };
        let mut series = super::hypsum_fixed::Series {
            n: &mut n,
            pre: &mut pre,
            pim: &mut pim,
            sre: &mut sre,
            sim: &mut sim,
            aint: &mut aint,
            bint: &mut bint,
            arat: &mut arat,
            brat: &mut brat,
            areal: &mut areal,
            breal: &mut breal,
            acomplex: &mut acomplex,
            bcomplex: &mut bcomplex,
        };
        converged = super::hypsum_fixed::run(&setup, &mut series, mag_check)?
            == super::hypsum_fixed::Outcome::Converged;
    }
    // The terms, longer ones for more, and what comes before the first.
    bela_par::work::charge_with(|| 32 + (n * (1 + wp / 512)).unsigned_abs() as usize);
    if !converged {
        // This loop isn't in the count above.
        let term = 2 * (1 + (wp / 256).unsigned_abs() as usize);
        bela_par::work::charge(256 * term);
        loop {
            if n % 256 == 0 {
                bela_par::work::charge(256 * term);
                go_on()?;
            }
            if let Some(slot) = mag_check.get_mut(&n) {
                let mut p_mag = bitcount(&pre);
                if have_complex {
                    p_mag = p_mag.max(bitcount(&pim));
                }
                *slot = Some(wp - p_mag);
            }
            let mut mul = Int::one();
            for a in &aint {
                mul *= a;
            }
            for (ap, _) in &arat {
                mul *= ap;
            }
            for (_, bq) in &brat {
                mul *= bq;
            }
            let mut div = Int::one();
            for b in &bint {
                div *= b;
            }
            for (bp, _) in &brat {
                div *= bp;
            }
            for (_, aq) in &arat {
                div *= aq;
            }
            div *= n;
            if div.is_zero() {
                if has_multiplier && mul.is_zero() {
                    break;
                }
                return Err(Er::Mp(MpError::ZeroDivision));
            }
            let real_ops = |x: &mut Int| {
                for k in 0..cancellable {
                    *x = fdiv(&(&*x * &areal[k]), &breal[k]);
                }
                for a in &areal[cancellable..] {
                    *x = shr(&(&*x * a), wp);
                }
                for b in &breal[cancellable..] {
                    *x = fdiv(&shl(x, wp), b);
                }
            };
            if have_complex {
                real_ops(&mut pre);
                real_ops(&mut pim);
                if has_multiplier {
                    if have_complex_arg {
                        let r = fdiv(&(&mul * (&pre * &zre - &pim * &zim)), &div);
                        let i = fdiv(&(&mul * (&pim * &zre + &pre * &zim)), &div);
                        pre = shr(&r, wp);
                        pim = shr(&i, wp);
                    } else {
                        pre = fdiv(&shr(&(&mul * &pre * &zre), wp), &div);
                        pim = fdiv(&shr(&(&mul * &pim * &zre), wp), &div);
                    }
                } else if have_complex_arg {
                    let r = fdiv(&(&pre * &zre - &pim * &zim), &div);
                    let i = fdiv(&(&pim * &zre + &pre * &zim), &div);
                    pre = shr(&r, wp);
                    pim = shr(&i, wp);
                } else {
                    pre = fdiv(&shr(&(&pre * &zre), wp), &div);
                    pim = fdiv(&shr(&(&pim * &zre), wp), &div);
                }
                for (cre, cim) in &acomplex {
                    let r = &pre * cre - &pim * cim;
                    let i = &pim * cre + &pre * cim;
                    pre = shr(&r, wp);
                    pim = shr(&i, wp);
                }
                for (cre, cim) in &bcomplex {
                    let mag = cre * cre + cim * cim;
                    let re = &pre * cre + &pim * cim;
                    let im = &pim * cre - &pre * cim;
                    pre = fdiv(&shl(&re, wp), &mag);
                    pim = fdiv(&shl(&im, wp), &mag);
                }
            } else {
                real_ops(&mut pre);
                if has_multiplier {
                    pre = fdiv(&shr(&(&pre * &mul * &zre), wp), &div);
                } else {
                    pre = fdiv(&shr(&(&pre * &zre), wp), &div);
                }
            }
            sre += &pre;
            if have_complex {
                sim += &pim;
                if high > pre && pre > low && high > pim && pim > low {
                    break;
                }
            } else if high > pre && pre > low {
                break;
            }
            if n > max {
                return Err(Er::NoConv(
                    "Hypergeometric series converges too slowly. Try increasing maxterms.",
                ));
            }
            for a in &mut aint {
                *a += 1;
            }
            for b in &mut bint {
                *b += 1;
            }
            for (ap, aq) in &mut arat {
                *ap += &*aq;
            }
            for (bp, bq) in &mut brat {
                *bp += &*bq;
            }
            for a in &mut areal {
                *a += &one;
            }
            for b in &mut breal {
                *b += &one;
            }
            for (cre, _) in &mut acomplex {
                *cre += &one;
            }
            for (cre, _) in &mut bcomplex {
                *cre += &one;
            }
            n += 1;
        }
    }
    let a = from_man_exp(sre.clone(), -wp, prec, Rnd::Nearest);
    if have_complex {
        let b = from_man_exp(sim.clone(), -wp, prec, Rnd::Nearest);
        let magn = if !sre.is_zero() {
            if !sim.is_zero() {
                (a.exp.clone() + a.bc).max(b.exp.clone() + b.bc)
            } else {
                a.exp.clone() + a.bc
            }
        } else if !sim.is_zero() {
            b.exp.clone() + b.bc
        } else {
            crate::exponent::Exponent::from(-wp + 1)
        };
        Ok(Sum {
            re: a,
            im: Some(b),
            magn: magn.to_i64().expect("fixed-point sum magnitude"),
        })
    } else {
        let magn = if !sre.is_zero() {
            a.exp.clone() + a.bc
        } else {
            crate::exponent::Exponent::from(-wp + 1)
        };
        Ok(Sum {
            re: a,
            im: None,
            magn: magn.to_i64().expect("fixed-point sum magnitude"),
        })
    }
}

/// `ctx._default_hyper_maxprec(p)`.
pub(crate) fn default_maxprec(p: i64) -> i64 {
    (1000.0 * (p as f64).powf(0.25) + 4.0 * p as f64) as i64
}

/// `ctx.hypsum(p, q, flags, coeffs, z, **kwargs)`.
pub(crate) fn hypsum(p: usize, types: &[Ty], coeffs: &[V], z: &V, kw: &Kw) -> R<V> {
    let z = z.cv();
    let prec = prec();
    let maxprec = kw.maxprec.unwrap_or_else(|| default_maxprec(prec));
    let mut extraprec: f64 = 50.0;
    let mut epsshift: i64 = 25;
    let mut magnitude_check: BTreeMap<i64, f64> = BTreeMap::new();
    let mut max_total_jump: f64 = 0.0;
    for (i, c) in coeffs.iter().enumerate() {
        if types[i] == Ty::Z {
            let V::Z(cz) = c else { unreachable!() };
            if i >= p && !cz.is_positive() {
                let mut ok = false;
                for (ii, cc) in coeffs[..p].iter().enumerate() {
                    if types[ii] == Ty::Z {
                        let V::Z(ccz) = cc else { unreachable!() };
                        if !ccz.is_positive() && cz <= ccz {
                            ok = true;
                        }
                    }
                }
                if !ok {
                    return Err(Er::Mp(MpError::ZeroDivision));
                }
            }
            continue;
        }
        let (n, d) = c.nint_distance()?;
        let n = -n;
        let d = d.map_or(f64::INFINITY, |d| -d.to_f64());
        if i >= p && !n.is_negative() && d > 4.0 {
            let key = i64::try_from(&n).unwrap_or(i64::MAX);
            *magnitude_check.entry(key).or_insert(0.0) += d;
            extraprec = extraprec.max(d - prec as f64 + 60.0);
        }
        max_total_jump += d.abs();
    }
    loop {
        if extraprec > maxprec as f64 {
            return value_err("hypsum() failed to converge to the requested accuracy");
        }
        let ep = extraprec as i64;
        let wp = prec + ep;
        let mut mag_dict: BTreeMap<i64, Option<i64>> =
            magnitude_check.keys().map(|&n| (n, None)).collect();
        let s = summator_cached(
            p,
            coeffs,
            types,
            &z,
            prec,
            wp,
            epsshift,
            &mut mag_dict,
            kw.maxterms,
        )?;
        let cancel = -s.magn;
        let mut jumps_resolved = true;
        if extraprec < max_total_jump {
            for v in mag_dict.values() {
                if v.is_none_or(|n| n < prec) {
                    jumps_resolved = false;
                    break;
                }
            }
        }
        let accurate = cancel < ep - 25 - 5;
        if jumps_resolved {
            if accurate {
                return Ok(match s.im {
                    Some(im) => V::C((s.re, im)),
                    None => V::R(s.re),
                });
            }
            if let Some(zp) = kw.zeroprec
                && cancel > zp
            {
                return Ok(if s.im.is_some() {
                    V::C((Mpf::zero(), Mpf::zero()))
                } else {
                    V::zero()
                });
            }
        }
        extraprec *= 2.0;
        epsshift += 5;
        extraprec += 5.0;
    }
}

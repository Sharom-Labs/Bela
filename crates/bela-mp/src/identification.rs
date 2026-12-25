//! Integer relations and constant recognition: mpmath's
//! `identification.py` (`pslq`, `findpoly` and `identify`), ported so that
//! results, tolerances and search order are mpmath's.
//!
//! Every function takes the working precision `prec` (mpmath's
//! `ctx.prec`) and rounds to nearest, as the default mpmath context does.

use num_integer::Integer;
use num_traits::{One, Signed, Zero};

use crate::elefun::{mpf_exp, mpf_log, mpf_pow};
use crate::int::{Int, shl, shr, sqrt_fixed};
use crate::mpf::{
    self as mp, MpError, MpResult, Mpf, Rnd, from_float, from_int, mpf_abs, mpf_add, mpf_cmp,
    mpf_div, mpf_mul, mpf_pos, mpf_pow_int, mpf_sqrt, mpf_sub, to_fixed,
};

const RND: Rnd = Rnd::Nearest;

/// Python's `a // b`.
fn fdiv(a: &Int, b: &Int) -> MpResult<Int> {
    if b.is_zero() {
        return Err(MpError::ZeroDivision);
    }
    Ok(a.div_floor(b))
}

/// The integer `q` with `round_fixed(((hij << prec) // hjj), prec) == q << prec`.
/// With `r = hij/hjj`, that is `floor((floor(r*2**p) + 2**(p-1)) / 2**p)`;
/// nested floors of integer divisions collapse, leaving `floor(r + 1/2)`,
/// i.e. `(2*hij + hjj) // (2*hjj)`, which is zero when `|r| < 1/2`.
fn reduction_multiplier(hij: &Int, hjj: &Int) -> MpResult<Int> {
    if hjj.is_zero() {
        return Err(MpError::ZeroDivision);
    }
    // `2|hij| < 2**(bits(hij) + 1) <= 2**(bits(hjj) - 1) <= |hjj|`: the
    // usual case, decided without arithmetic.
    if hij.bits() + 1 < hjj.bits() {
        return Ok(Int::zero());
    }
    let twice = shl(hij, 1);
    if twice.magnitude() < hjj.magnitude() {
        return Ok(Int::zero());
    }
    Ok((twice + hjj).div_floor(&shl(hjj, 1)))
}

/// mpmath's reduction of row `i` by row `j` with `t = q << prec`: every
/// `(t * v) >> prec` is exactly `q * v`, and `q == 0` changes nothing.
fn reduce(
    q: &Int,
    i: usize,
    j: usize,
    n: usize,
    y: &mut [Int],
    h: &mut [Vec<Int>],
    b: &mut [Vec<Int>],
) {
    if q.is_zero() {
        return;
    }
    let v = q * &y[i];
    y[j] += v;
    // Callers reduce by an earlier row: j < i.
    let (before, rest) = h.split_at_mut(i);
    for (hik, hjk) in rest[0][1..=j].iter_mut().zip(&before[j][1..=j]) {
        *hik -= q * hjk;
    }
    for row in b.iter_mut().take(n + 1).skip(1) {
        let v = q * &row[i];
        row[j] += v;
    }
}

/// `pslq(x, tol, maxcoeff, maxsteps)` at working precision `prec`: an
/// integer relation `c` with `|c . x| < tol` and `max |c_k| < maxcoeff`,
/// or `None`.
// Indexed loops keep the port line-by-line comparable with mpmath.
#[allow(clippy::needless_range_loop)]
pub fn pslq(
    x: &[Mpf],
    prec: i64,
    tol: Option<&Mpf>,
    maxcoeff: &Int,
    maxsteps: usize,
) -> MpResult<Option<Vec<Int>>> {
    let n = x.len();
    if n < 2 {
        return Err(MpError::Value("n cannot be less than 2"));
    }
    if prec < 53 {
        return Err(MpError::Value("prec cannot be less than 53"));
    }
    let target = (prec as f64 * 0.75) as i64;
    let tol = match tol {
        None => mpf_pow_int(&Mpf::two(), &Int::from(-target), prec, RND)?,
        Some(t) => t.clone(),
    };
    let extra = 60;
    let prec = prec + extra;
    let tol = to_fixed(&tol, prec);
    assert!(!tol.is_zero(), "pslq: zero tolerance");
    // 1-based, as in Bailey's pseudocode
    let mut xs = vec![Int::zero()];
    for xk in x {
        xs.push(to_fixed(&mpf_pos(xk, prec - extra, RND), prec));
    }
    let x = xs;
    let minx = x[1..].iter().map(Int::abs).min().unwrap();
    if minx.is_zero() {
        return Err(MpError::Value("PSLQ requires a vector of nonzero numbers"));
    }
    if minx < tol.div_floor(&Int::from(100)) {
        return Ok(None);
    }
    let g = sqrt_fixed(&(shl(&Int::from(4), prec) / Int::from(3)), prec);
    // mpmath's A is never read, so it is not kept. B starts as the
    // fixed-point identity and every reduction adds an integer multiple
    // (`round_fixed` makes t = q * 2**prec, so (t*v) >> prec == q*v
    // exactly): its entries stay multiples of 2**prec. Keep B unscaled; the
    // relation it yields, round_fixed(B) >> prec, is that unscaled entry.
    let mut b = vec![vec![Int::zero(); n + 1]; n + 1];
    let mut h = vec![vec![Int::zero(); n + 1]; n + 1];
    for (i, row) in b.iter_mut().enumerate().skip(1) {
        row[i] = Int::one();
    }
    let mut s = vec![Int::zero(); n + 1];
    // The squares are truncated before summing. Reuse the exact suffix
    // sum of those same integers, not a square root or a rounded sum.
    let mut squares = Int::zero();
    for k in (1..=n).rev() {
        squares += shr(&(&x[k] * &x[k]), prec);
        s[k] = sqrt_fixed(&squares, prec);
    }
    let t = s[1].clone();
    let mut y = x.clone();
    for k in 1..=n {
        y[k] = fdiv(&shl(&x[k], prec), &t)?;
        s[k] = fdiv(&shl(&s[k], prec), &t)?;
    }
    for i in 1..=n {
        if i < n {
            h[i][i] = if s[i].is_zero() {
                Int::zero()
            } else {
                fdiv(&shl(&s[i + 1], prec), &s[i])?
            };
        }
        for j in 1..i {
            let sjj1 = &s[j] * &s[j + 1];
            h[i][j] = if sjj1.is_zero() {
                Int::zero()
            } else {
                fdiv(&shl(&(-&y[i] * &y[j]), prec), &sjj1)?
            };
        }
    }
    for i in 2..=n {
        for j in (1..i).rev() {
            if h[j][j].is_zero() {
                continue;
            }
            let q = reduction_multiplier(&h[i][j], &h[j][j])?;
            reduce(&q, i, j, n, &mut y, &mut h, &mut b);
        }
    }
    // g**i for Step 1, the same integers every iteration.
    let g_powers: Vec<Int> = if n == 2 {
        Vec::new()
    } else {
        (0..n).map(|i| num_traits::pow(g.clone(), i)).collect()
    };
    // The norm test is floor(floor(2^(2*prec) / recnorm) /
    // (100*2^prec)) >= maxcoeff. For a positive maxcoeff it is exactly
    // recnorm <= floor(2^prec / (100*maxcoeff)); divide once, not per step.
    let norm_limit = maxcoeff
        .is_positive()
        .then(|| shl(&Int::one(), prec) / (maxcoeff * 100u32));
    for _rep in 0..maxsteps {
        // Step 1. With two entries there is only one possible pivot.
        let mut m = 1usize;
        if n > 2 {
            let mut szmax = g.magnitude() * h[1][1].magnitude();
            for i in 2..n {
                let sz = (g_powers[i].magnitude() * h[i][i].magnitude()) >> (prec * (i as i64 - 1));
                if sz > szmax {
                    m = i;
                    szmax = sz;
                }
            }
        }
        // Step 2
        y.swap(m, m + 1);
        h.swap(m, m + 1);
        for row in b.iter_mut().skip(1) {
            row.swap(m, m + 1);
        }
        // Step 3
        if m + 2 <= n {
            let t0 = sqrt_fixed(
                &shr(&(&h[m][m] * &h[m][m] + &h[m][m + 1] * &h[m][m + 1]), prec),
                prec,
            );
            if t0.is_zero() {
                break;
            }
            let t1 = fdiv(&shl(&h[m][m], prec), &t0)?;
            let t2 = fdiv(&shl(&h[m][m + 1], prec), &t0)?;
            for row in h.iter_mut().take(n + 1).skip(m) {
                let t3 = row[m].clone();
                let t4 = row[m + 1].clone();
                row[m] = shr(&(&t1 * &t3 + &t2 * &t4), prec);
                row[m + 1] = shr(&(-&t2 * &t3 + &t1 * &t4), prec);
            }
        }
        // Step 4
        for i in m + 1..=n {
            for j in (1..=(i - 1).min(m + 1)).rev() {
                if h[j][j].is_zero() {
                    break;
                }
                let q = reduction_multiplier(&h[i][j], &h[j][j])?;
                reduce(&q, i, j, n, &mut y, &mut h, &mut b);
            }
        }
        for i in 1..=n {
            // `abs(y[i]) < tol`
            if !tol.is_negative() && y[i].magnitude() < tol.magnitude() {
                let vec: Vec<Int> = (1..=n).map(|j| b[j][i].clone()).collect();
                if vec.iter().map(Int::abs).max().unwrap() < *maxcoeff {
                    return Ok(Some(vec));
                }
            }
        }
        let recnorm = h[1..]
            .iter()
            .flat_map(|row| row[1..].iter())
            .map(Int::magnitude)
            .max()
            .unwrap();
        if recnorm.is_zero()
            || norm_limit
                .as_ref()
                .is_none_or(|bound| recnorm <= bound.magnitude())
        {
            break;
        }
    }
    Ok(None)
}

/// `pslq(x)` with mpmath's defaults (`maxcoeff=1000`, `maxsteps=100`).
pub fn pslq_default(x: &[Mpf], prec: i64, tol: Option<&Mpf>) -> MpResult<Option<Vec<Int>>> {
    pslq(x, prec, tol, &Int::from(1000), 100)
}

/// `findpoly(x, n)` with the default `pslq` options: the coefficients of
/// an integer polynomial of degree at most `n` with root `x`, highest
/// degree first.
pub fn findpoly(x: &Mpf, n: usize, prec: i64) -> MpResult<Option<Vec<Int>>> {
    let x = mpf_pos(x, prec, RND);
    if n < 1 {
        return Err(MpError::Value("n cannot be less than 1"));
    }
    if x.is_zero() {
        return Ok(Some(vec![Int::one(), Int::zero()]));
    }
    let mut xs = vec![Mpf::one()];
    for i in 1..=n {
        xs.push(mpf_pow_int(&x, &Int::from(i), prec, RND)?);
        if let Some(mut a) = pslq_default(&xs, prec, None)? {
            a.reverse();
            return Ok(Some(a));
        }
    }
    Ok(None)
}

/// `fracgcd(p, q)`: `p/q` in lowest terms, as an integer when `q` divides
/// out, with Python's floor semantics for negative numbers.
enum Frac {
    Int(Int),
    Ratio(Int, Int),
}

fn fracgcd(p: &Int, q: &Int) -> Frac {
    let (mut x, mut y) = (p.clone(), q.clone());
    while !y.is_zero() {
        let r = x.mod_floor(&y);
        x = y;
        y = r;
    }
    let (mut p, mut q) = (p.clone(), q.clone());
    if !x.is_one() {
        p = p.div_floor(&x);
        q = q.div_floor(&x);
    }
    if q.is_one() {
        Frac::Int(p)
    } else {
        Frac::Ratio(p, q)
    }
}

fn pslqstring(r: &[Int], constants: &[(Mpf, String)]) -> String {
    let q = &r[0];
    let mut s = vec![];
    for (i, p) in r[1..].iter().enumerate() {
        if p.is_zero() {
            continue;
        }
        let z = fracgcd(&-p, q);
        let cs = &constants[i].1;
        let cs = if cs == "1" {
            String::new()
        } else {
            format!("*{cs}")
        };
        let term = match z {
            Frac::Int(z) if z.is_positive() => format!("{z}{cs}"),
            Frac::Int(z) => format!("({z}){cs}"),
            Frac::Ratio(a, b) => format!("({a}/{b}){cs}"),
        };
        s.push(term);
    }
    let mut s = s.join(" + ");
    if s.contains('+') || s.contains('*') {
        s = format!("({s})");
    }
    if s.is_empty() { "0".into() } else { s }
}

fn prodstring(r: &[Int], constants: &[(Mpf, String)]) -> Option<String> {
    let q = &r[0];
    let (mut num, mut den) = (vec![], vec![]);
    for (i, p) in r[1..].iter().enumerate() {
        if p.is_zero() {
            continue;
        }
        let cs = &constants[i].1;
        match fracgcd(&-p, q) {
            Frac::Int(z) => {
                let t = if z.abs().is_one() {
                    cs.clone()
                } else {
                    format!("{cs}**{}", z.abs())
                };
                if z.is_negative() { &mut den } else { &mut num }.push(t);
            }
            Frac::Ratio(a, b) => {
                let t = format!("{cs}**({}/{b})", a.abs());
                if a.is_negative() { &mut den } else { &mut num }.push(t);
            }
        }
    }
    let (num, den) = (num.join("*"), den.join("*"));
    match (num.is_empty(), den.is_empty()) {
        (false, false) => Some(format!("({num})/({den})")),
        (false, true) => Some(num),
        (true, false) => Some(format!("1/({den})")),
        (true, true) => None,
    }
}

fn quadraticstring(t: &Mpf, a: &Int, b: &Int, c: &Int, prec: i64) -> MpResult<String> {
    let (a, b, c) = if c.is_negative() {
        (-a, -b, -c)
    } else {
        (a.clone(), b.clone(), c.clone())
    };
    let disc = &b * &b - Int::from(4) * &a * &c;
    // A negative discriminant makes mpmath's sqrt complex.
    let sq = mpf_sqrt(&from_int(disc.clone(), 0, RND), prec, RND)?;
    let two_c = from_int(Int::from(2) * &c, 0, RND);
    let mb = from_int(-&b, 0, RND);
    let u1 = mpf_div(&mpf_add(&sq, &mb, prec, RND), &two_c, prec, RND)?;
    let u2 = mpf_div(&mpf_sub(&mb, &sq, prec, RND), &two_c, prec, RND)?;
    let d1 = mpf_abs(&mpf_sub(&u1, t, prec, RND), prec, RND);
    let d2 = mpf_abs(&mpf_sub(&u2, t, prec, RND), prec, RND);
    let two_c = Int::from(2) * &c;
    Ok(if mpf_cmp(&d1, &d2) < 0 {
        if !b.is_zero() {
            format!("(({}+sqrt({disc}))/{two_c})", -&b)
        } else {
            format!("(sqrt({})/{two_c})", Int::from(-4) * &a * &c)
        }
    } else if !b.is_zero() {
        format!("(({}-sqrt({disc}))/{two_c})", -&b)
    } else {
        format!("(-sqrt({})/{two_c})", Int::from(-4) * &a * &c)
    })
}

/// mpmath's `transforms`: `y = f(x, c)`, the inverse formula, and whether
/// it is redundant for `c = 1`.
const TRANSFORMS: [(&str, bool); 27] = [
    ("$y/$c", false),
    ("$c*$y", true),
    ("$c/$y", false),
    ("sqrt($y)/$c", false),
    ("$c*sqrt($y)", true),
    ("$c/sqrt($y)", false),
    ("sqrt($y)/sqrt($c)", true),
    ("sqrt($c)*sqrt($y)", true),
    ("sqrt($c)/sqrt($y)", true),
    ("$y**2/$c", false),
    ("$c*$y**2", true),
    ("$c/$y**2", false),
    ("$y**2/$c**2", true),
    ("$c**2*$y**2", true),
    ("$c**2/$y**2", true),
    ("log($y)/$c", false),
    ("$c*log($y)", true),
    ("$c/log($y)", false),
    ("log($y/$c)", true),
    ("log($c*$y)", true),
    ("log($c/$y)", false),
    ("exp($y)/$c", false),
    ("$c*exp($y)", true),
    ("$c/exp($y)", false),
    ("exp($y/$c)", true),
    ("exp($c*$y)", true),
    ("exp($c/$y)", false),
];

fn transform(k: usize, x: &Mpf, c: &Mpf, prec: i64) -> MpResult<Mpf> {
    let mul = |a: &Mpf, b: &Mpf| mpf_mul(a, b, prec, RND);
    let div = |a: &Mpf, b: &Mpf| mpf_div(a, b, prec, RND);
    let sq = |a: &Mpf| mpf_pow_int(a, &Int::from(2), prec, RND);
    let sqrt = |a: &Mpf| mpf_sqrt(a, prec, RND);
    let exp = |a: &Mpf| mpf_exp(a, prec, RND);
    let ln = |a: &Mpf| mpf_log(a, prec, RND);
    Ok(match k {
        0 => mul(x, c),
        1 => div(x, c)?,
        2 => div(c, x)?,
        3 => sq(&mul(x, c))?,
        4 => sq(&div(x, c)?)?,
        5 => sq(&div(c, x)?)?,
        6 => mul(c, &sq(x)?),
        7 => div(&sq(x)?, c)?,
        8 => div(c, &sq(x)?)?,
        9 => sqrt(&mul(x, c))?,
        10 => sqrt(&div(x, c)?)?,
        11 => sqrt(&div(c, x)?)?,
        12 => mul(c, &sqrt(x)?),
        13 => div(&sqrt(x)?, c)?,
        14 => div(c, &sqrt(x)?)?,
        15 => exp(&mul(x, c)),
        16 => exp(&div(x, c)?),
        17 => exp(&div(c, x)?),
        18 => mul(c, &exp(x)),
        19 => div(&exp(x), c)?,
        20 => div(c, &exp(x))?,
        21 => ln(&mul(x, c))?,
        22 => ln(&div(x, c)?)?,
        23 => ln(&div(c, x)?)?,
        24 => mul(c, &ln(x)?),
        25 => div(&ln(x)?, c)?,
        _ => div(c, &ln(x)?)?,
    })
}

fn max_abs(r: &[Int]) -> Int {
    r.iter().map(Int::abs).max().unwrap_or_default()
}

/// `identify(x, constants, tol, maxcoeff, full)` at working precision
/// `prec`, with `constants` given as mpmath's dict `{name: value}`. The
/// formulas found, in mpmath's order: without `full`, at most the first.
pub fn identify(
    x: &Mpf,
    constants: &[(String, Mpf)],
    tol: Option<&Mpf>,
    maxcoeff: i64,
    full: bool,
    prec: i64,
) -> MpResult<Vec<String>> {
    let x = mpf_pos(x, prec, RND);
    if x.is_zero() {
        return Ok(vec!["0".into()]);
    }
    if mp::mpf_sign(&x) < 0 {
        let neg = mp::mpf_neg(&x, prec, RND);
        let sol = identify(&neg, constants, tol, maxcoeff, full, prec)?;
        return Ok(sol.into_iter().map(|s| format!("-({s})")).collect());
    }
    let tol = match tol {
        Some(t) if !t.is_zero() => mpf_pos(t, prec, RND),
        _ => {
            let eps = Mpf::new(0, Int::one(), 1 - prec, 1);
            mpf_pow(&eps, &from_float(0.7, 53, Rnd::Down), prec, RND)?
        }
    };
    let m = Int::from(maxcoeff);
    let m2 = from_int(&m * &m, 0, RND);
    let mut sorted: Vec<&(String, Mpf)> = constants.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut consts: Vec<(Mpf, String)> = vec![(Mpf::one(), "1".into())];
    consts.extend(
        sorted
            .iter()
            .map(|(n, v)| (mpf_pos(v, prec, RND), n.clone())),
    );
    let mut solutions: Vec<String> = vec![];
    for (k, (ftn, red)) in TRANSFORMS.iter().enumerate() {
        for (c, cn) in &consts {
            if *red && cn == "1" {
                continue;
            }
            let t = transform(k, &x, c, prec)?;
            let at = mpf_abs(&t, prec, RND);
            if mpf_cmp(&at, &m2) > 0 || mpf_cmp(&at, &tol) < 0 {
                continue;
            }
            let mut v = vec![t.clone()];
            v.extend(consts.iter().map(|a| a.0.clone()));
            let r = pslq(&v, prec, Some(&tol), &m, 100)?;
            let mut s = None;
            match r {
                Some(r) if max_abs(&r) <= m && !r[0].is_zero() => {
                    s = Some(pslqstring(&r, &consts));
                }
                _ => {
                    let t2 = mpf_pow_int(&t, &Int::from(2), prec, RND)?;
                    let q = pslq(&[Mpf::one(), t.clone(), t2], prec, Some(&tol), &m, 100)?;
                    if let Some(q) = q {
                        if q.len() == 3 && !q[2].is_zero() && max_abs(&q) <= m {
                            s = Some(quadraticstring(&t, &q[0], &q[1], &q[2], prec)?);
                        }
                    }
                }
            }
            if let Some(s) = s.filter(|s| !s.is_empty()) {
                let s = if cn == "1" && ftn.contains("/$c") {
                    ftn.replace("$y", &s).replace("/$c", "")
                } else {
                    ftn.replace("$y", &s).replace("$c", cn)
                };
                solutions.push(s);
                if !full {
                    return Ok(solutions);
                }
            }
        }
    }
    if x != Mpf::one() {
        let ilogs = [2i64, 3, 5, 7];
        let mut logs: Vec<(Mpf, String)> = vec![];
        for (a, s) in &consts {
            let la = mpf_log(a, prec, RND)?;
            let mut count = 0;
            for i in ilogs {
                let li = mpf_log(&from_int(Int::from(i), 0, RND), prec, RND)?;
                if findpoly(&mpf_div(&la, &li, prec, RND)?, 1, prec)?.is_some() {
                    count += 1;
                }
            }
            if count == 0 {
                logs.push((la, s.clone()));
            }
        }
        let mut all: Vec<(Mpf, String)> = vec![];
        for i in ilogs {
            all.push((
                mpf_log(&from_int(Int::from(i), 0, RND), prec, RND)?,
                i.to_string(),
            ));
        }
        all.extend(logs);
        let mut v = vec![mpf_log(&x, prec, RND)?];
        v.extend(all.iter().map(|a| a.0.clone()));
        let r = pslq(&v, prec, Some(&tol), &m, 100)?;
        if let Some(r) = r {
            if max_abs(&r) <= m && !r[0].is_zero() {
                // prodstring returns None when all exponents vanish; mpmath
                // would then append None, which can't happen here since
                // r[0] alone can't be a relation.
                if let Some(s) = prodstring(&r, &all) {
                    solutions.push(s);
                    if !full {
                        return Ok(solutions);
                    }
                }
            }
        }
    }
    if full {
        solutions.sort_by_key(String::len);
        Ok(solutions)
    } else {
        Ok(vec![])
    }
}

#[cfg(test)]
mod pslq_reference;

use super::*;

type Stirling = (Int, Int, i64, i64);
static GAMMA_STIRLING_CACHE: OnceLock<Mutex<HashMap<i64, Stirling>>> = OnceLock::new();

/// `stirling_coefficient(n)`: `B_n / (n*(n-1))` as `(p, q, bits p, bits q)`.
fn stirling_coefficient(n: i64) -> Stirling {
    if let Some(v) = lock(&GAMMA_STIRLING_CACHE, HashMap::new).get(&n) {
        return v.clone();
    }
    let (p, q) = bernfrac(n);
    let q = q * int(n * (n - 1));
    let v = (p.clone(), q.clone(), bitcount(&p), bitcount(&q));
    lock(&GAMMA_STIRLING_CACHE, HashMap::new).insert(n, v.clone());
    v
}

/// `real_stirling_series(x, prec)`: the rational part of Stirling's
/// expansion, `log(sqrt(2*pi)) - z + 1/(12*z) - 1/(360*z^3) + ...`.
pub(super) fn real_stirling_series(x: &Int, prec: i64) -> Int {
    let mut t = fdiv(&shl(&Int::one(), prec + prec), x);
    let u = shr(&(&t * &t), prec);
    let mut s = ln_sqrt2pi_fixed(prec) - x;
    let step = |t: &Int| shr(&(t * &u), prec);
    let terms: [(i64, i64, bool); 10] = [
        (1, 12, true),
        (1, 360, false),
        (1, 1260, true),
        (1, 1680, false),
        (1, 1188, true),
        (691, 360360, false),
        (1, 156, true),
        (3617, 122400, false),
        (43867, 244188, true),
        (174611, 125400, false),
    ];
    for (i, (a, b, plus)) in terms.iter().enumerate() {
        let v = fdiv(&(int(*a) * &t), &int(*b));
        if *plus {
            s += v;
        } else {
            s -= v;
        }
        t = step(&t);
        if (i == 3 || i == 6 || i == 9) && t.is_zero() {
            return s;
        }
    }
    let mut k = 22;
    // From here on, the coefficients are growing, so we
    // have to keep t at a roughly constant size
    let usize_ = bitcount(&u);
    let tsize = bitcount(&t);
    let mut texp = 0i64;
    loop {
        let (mut p, q, pb, _qb) = stirling_coefficient(k);
        let term_mag = tsize + pb + texp;
        let mut shift = -texp;
        let m = pb - term_mag;
        if m > 0 && shift < m {
            p = shr(&p, m);
            shift -= m;
        }
        let m = tsize - term_mag;
        if m > 0 && shift < m {
            shift -= m;
        }
        let term = rshift(&fdiv(&(&t * &p), &q), shift);
        if term.is_zero() {
            break;
        }
        s += term;
        t = shr(&(&t * &u), usize_);
        texp -= prec - usize_;
        k += 2;
    }
    s
}

/// `complex_stirling_series(x, y, prec)`.
pub(super) fn complex_stirling_series(x: &Int, y: &Int, prec: i64) -> (Int, Int) {
    // t = 1/z
    let m_ = shr(&(x * x + y * y), prec);
    let mut tre = fdiv(&shl(x, prec), &m_);
    let mut tim = fdiv(&shl(&-y, prec), &m_);
    // u = 1/z**2
    let ure = shr(&(&tre * &tre - &tim * &tim), prec);
    let uim = shr(&(&tim * &tre), prec - 1);
    // s = log(sqrt(2*pi)) - z
    let mut sre = ln_sqrt2pi_fixed(prec) - x;
    let mut sim = -y.clone();
    let terms: [(i64, i64, bool); 10] = [
        (1, 12, true),
        (1, 360, false),
        (1, 1260, true),
        (1, 1680, false),
        (1, 1188, true),
        (691, 360360, false),
        (1, 156, true),
        (3617, 122400, false),
        (43867, 244188, true),
        (174611, 125400, false),
    ];
    for (i, (a, b, plus)) in terms.iter().enumerate() {
        let vr = fdiv(&(int(*a) * &tre), &int(*b));
        let vi = fdiv(&(int(*a) * &tim), &int(*b));
        if *plus {
            sre += vr;
            sim += vi;
        } else {
            sre -= vr;
            sim -= vi;
        }
        let nre = shr(&(&tre * &ure - &tim * &uim), prec);
        let nim = shr(&(&tre * &uim + &tim * &ure), prec);
        tre = nre;
        tim = nim;
        if (i == 3 || i == 6 || i == 9) && tre.abs() + tim.abs() < int(5) {
            return (sre, sim);
        }
    }
    let mut k = 22;
    let usize_ = bitcount(&ure.abs().max(uim.abs()));
    let tsize = bitcount(&tre.abs().max(tim.abs()));
    let mut texp = 0i64;
    loop {
        let (mut p, q, pb, _qb) = stirling_coefficient(k);
        let term_mag = tsize + pb + texp;
        let mut shift = -texp;
        let m = pb - term_mag;
        if m > 0 && shift < m {
            p = shr(&p, m);
            shift -= m;
        }
        let m = tsize - term_mag;
        if m > 0 && shift < m {
            shift -= m;
        }
        let termre = rshift(&fdiv(&(&tre * &p), &q), shift);
        let termim = rshift(&fdiv(&(&tim * &p), &q), shift);
        if termre.abs() + termim.abs() < int(5) {
            break;
        }
        sre += termre;
        sim += termim;
        let nre = shr(&(&tre * &ure - &tim * &uim), usize_);
        let nim = shr(&(&tre * &uim + &tim * &ure), usize_);
        tre = nre;
        tim = nim;
        texp -= prec - usize_;
        k += 2;
    }
    (sre, sim)
}

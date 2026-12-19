use super::*;

// Bernoulli numbers

/// `bernoulli_size(n)`: an accurate estimate of the size of `B_n`.
fn bernoulli_size(n: i64) -> i64 {
    let lgn = log2_py(&int(n));
    (2.326 + 0.5 * lgn + n as f64 * (lgn - 4.094)) as i64
}

fn bernoulli_prec_cutoff() -> i64 {
    bernoulli_size(MAX_BERNOULLI_CACHE)
}

/// One working precision's entry of `bernoulli_cache`: the numbers and
/// the recursion state `[m, bin, bin1]`.
struct BernEntry {
    numbers: HashMap<i64, Mpf>,
    m: i64,
    bin: Int,
    bin1: Int,
}

type BernCache = HashMap<i64, BernEntry>;
static BERNOULLI_CACHE: OnceLock<Mutex<BernCache>> = OnceLock::new();

/// `mpf_bernoulli(n, prec, rnd)`: the Bernoulli number `B_n`; with
/// `rnd = None` the cached working-precision value is returned unrounded.
pub fn mpf_bernoulli(n: i64, prec: i64, rnd: Option<Rnd>) -> MpResult<Mpf> {
    if n < 2 {
        if n < 0 {
            return Err(MpError::Value("Bernoulli numbers only defined for n >= 0"));
        }
        if n == 0 {
            return Ok(Mpf::one());
        }
        if n == 1 {
            return Ok(mpf_neg(&Mpf::half(), 0, ROUND_FAST));
        }
    }
    if n & 1 == 1 {
        return Ok(Mpf::zero());
    }
    if prec > bernoulli_prec_cutoff() && (prec as f64) > bernoulli_size(n) as f64 * 1.1 + 1000.0 {
        let (p, q) = bernfrac(n);
        return from_rational(&p, &q, prec, rnd.unwrap_or(Rnd::Floor));
    }
    if n > MAX_BERNOULLI_CACHE {
        return mpf_bernoulli_huge(n, prec, rnd);
    }
    let mut wp = prec + 30;
    wp += 32 - (prec & 31);
    let mut cache = lock(&BERNOULLI_CACHE, HashMap::new);
    let huge = match cache.get(&wp) {
        Some(e) => {
            if let Some(v) = e.numbers.get(&n) {
                return Ok(match rnd {
                    None => v.clone(),
                    Some(r) => mpf_pos(v, prec, r),
                });
            }
            n - e.m > 10
        }
        None => n > 10,
    };
    if huge {
        drop(cache);
        return mpf_bernoulli_huge(n, prec, rnd);
    }
    let e = cache.entry(wp).or_insert_with(|| BernEntry {
        numbers: HashMap::from([(0, Mpf::one())]),
        m: 2,
        bin: int(10),
        bin1: Int::one(),
    });
    let f3 = from_int(3, 0, ROUND_FAST);
    let f6 = from_int(6, 0, ROUND_FAST);
    while e.m <= n {
        let m = e.m;
        let case = m % 6;
        let szbm = bernoulli_size(m);
        let mut s = Int::zero();
        let sexp = szbm.max(0) - wp;
        let mut a = if m < 6 { Int::zero() } else { e.bin1.clone() };
        for j in 1..=m / 6 {
            let u = &e.numbers[&(m - 6 * j)];
            s += lshift(&(&a * sman(u)), u.exp.clone() - sexp);
            let j6 = 6 * j;
            a *= int((m - 5 - j6) * (m - 4 - j6) * (m - 3 - j6))
                * int((m - 2 - j6) * (m - 1 - j6) * (m - j6));
            a = fdiv(
                &a,
                &(int((4 + j6) * (5 + j6) * (6 + j6)) * int((7 + j6) * (8 + j6) * (9 + j6))),
            );
        }
        let b = match case {
            4 => mpf_rdiv_int(&int(-m - 3), &f6, wp, ROUND_FAST)?,
            _ => mpf_rdiv_int(&int(m + 3), &f3, wp, ROUND_FAST)?,
        };
        let s = from_man_exp(s, sexp, wp, ROUND_FAST);
        let b = mpf_div(
            &mpf_sub(&b, &s, wp, ROUND_FAST),
            &from_int(e.bin.clone(), 0, ROUND_FAST),
            wp,
            ROUND_FAST,
        )?;
        e.numbers.insert(m, b);
        let m = m + 2;
        e.m = m;
        e.bin = fdiv(&(&e.bin * int((m + 2) * (m + 3))), &int(m * (m - 1)));
        if m > 6 {
            e.bin1 = fdiv(&(&e.bin1 * int((2 + m) * (3 + m))), &int((m - 7) * (m - 6)));
        }
    }
    Ok(e.numbers[&n].clone())
}

/// `mpf_bernoulli_huge(n, prec, rnd)`: `B_n` from `zeta(n)`.
fn mpf_bernoulli_huge(n: i64, prec: i64, rnd: Option<Rnd>) -> MpResult<Mpf> {
    let wp = prec + 10;
    let piprec = wp + log2_py(&int(n)) as i64;
    let v = mpf_gamma_int(n + 1, wp, ROUND_FAST)?;
    let v = mpf_mul(&v, &mpf_zeta_int(n, wp, ROUND_FAST)?, wp, ROUND_FAST);
    let v = mpf_mul(
        &v,
        &mpf_pow_int(&mpf_pi(piprec, ROUND_FAST), &int(-n), wp, ROUND_FAST)?,
        0,
        ROUND_FAST,
    );
    let mut v = mpf_shift(&v, 1 - n);
    if n & 3 == 0 {
        v = mpf_neg(&v, 0, ROUND_FAST);
    }
    Ok(mpf_pos(&v, prec, rnd.unwrap_or(ROUND_FAST)))
}

/// `bernfrac(n)`: `B_n = p/q` exactly, in lowest terms.
pub fn bernfrac(n: i64) -> (Int, Int) {
    if n < 3 {
        let t = [(1, 1), (-1, 2), (1, 6)][n.max(0) as usize];
        return (int(t.0), int(t.1));
    }
    if n & 1 == 1 {
        return (Int::zero(), Int::one());
    }
    let mut q = Int::one();
    for k in list_primes(n as u64 + 1) {
        if n % (k as i64 - 1) == 0 {
            q *= k;
        }
    }
    let prec = bernoulli_size(n) + log2_py(&q) as i64 + 20;
    let b = mpf_bernoulli(n, prec, None).expect("bernoulli");
    let p = mpf_mul(&b, &from_int(q.clone(), 0, ROUND_FAST), 0, ROUND_FAST);
    let pint = to_int(&p, Some(Rnd::Nearest)).expect("finite");
    (pint, q)
}

// ---------------------------------------------------------------------------

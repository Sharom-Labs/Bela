use super::*;

/// `mpf_factorial(x, prec, rnd)`: `x!`.
pub fn mpf_factorial(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_gamma_type(x, prec, rnd, 1)
}

/// `mpc_factorial(z, prec, rnd)`.
pub fn mpc_factorial(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    mpc_gamma_type(z, prec, rnd, 1)
}

/// `mpf_rgamma(x, prec, rnd)`: `1/gamma(x)`.
pub fn mpf_rgamma(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    mpf_gamma_type(x, prec, rnd, 2)
}

/// `mpc_rgamma(z, prec, rnd)`.
pub fn mpc_rgamma(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    mpc_gamma_type(z, prec, rnd, 2)
}

/// `mpf_loggamma(x, prec, rnd)`: `log(gamma(x))`; negative `x` is a
/// `ComplexResult`.
pub fn mpf_loggamma(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.sign == 1 {
        return Err(MpError::ComplexResult);
    }
    mpf_gamma_type(x, prec, rnd, 3)
}

/// `mpc_loggamma(z, prec, rnd)`: the principal branch of log-gamma.
pub fn mpc_loggamma(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (a, b) = z;
    if b.is_zero() && a.sign == 1 {
        let re = mpf_gamma_type(a, prec, rnd, 3)?;
        if a.exp.clone() >= 0 {
            return Err(MpError::Value("negative shift count"));
        }
        let n = shr(&-a.man.clone(), -a.exp.clone());
        let im = mpf_mul_int(&mpf_pi(prec + 10, ROUND_FAST), &n, prec, rnd);
        return Ok((re, im));
    }
    mpc_gamma_type(z, prec, rnd, 3)
}

/// `mpf_gamma_int(n, prec, rnd)`: `gamma(n)` for an integer `n`.
pub fn mpf_gamma_int(n: i64, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if n < SMALL_FACTORIAL_CACHE_SIZE {
        return Ok(mpf_pos(&small_factorial(n - 1), prec, rnd));
    }
    mpf_gamma(&from_int(n, 0, ROUND_FAST), prec, rnd)
}

// ---------------------------------------------------------------------------

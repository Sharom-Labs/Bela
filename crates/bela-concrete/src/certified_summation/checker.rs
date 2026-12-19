//! Certificate replay: polynomial coefficient identities and exact finite
//! boundary/initial checks only. No search, resultant or linear solver.

use super::{
    Context, Expr, Failure, MAX_ORDER, Ratio, Telescoper,
    algebra::{Answer, P, Ring},
    certificate_ratio, rational, shift_quotient, start, symbols,
    term::Term,
};

fn read(r: &Ring<'_>, cx: &Context, expr: &Expr) -> Answer<P> {
    cx.check_owned(expr)
        .map_err(|_| Failure::Invalid("foreign context"))?;
    r.parse(expr).map_err(|e| {
        if e == Failure::Domain {
            Failure::Invalid("expected exact polynomial")
        } else {
            e
        }
    })
}

fn ratio(r: &Ring<'_>, cx: &Context, w: &Ratio) -> Answer<(P, P)> {
    let p = read(r, cx, &w.numerator)?;
    let q = read(r, cx, &w.denominator)?;
    if q.is_zero() {
        return Err(Failure::Invalid("zero certificate denominator"));
    }
    Ok((p, q))
}

/// Verify the Gosper identity by cross multiplication over Q[k].
pub fn check_gosper(cx: &Context, term: &Expr, k: &Expr, cert: &Ratio) -> Answer<()> {
    symbols(cx, term, &[k])?;
    let vars = [k];
    let r = Ring::new(&vars);
    let t = Term::parse(&r, term, 0)?;
    let (u, v) = shift_quotient(&r, &t)?;
    let (p, q) = ratio(&r, cx, cert)?;
    // u/v R(k+1) = 1 + R(k)
    let left = r.product(&r.product(&u, &r.shift(&p, 0, 1))?, &q)?;
    let right = r.product(&r.product(&v, &r.shift(&q, 0, 1))?, &p.add(&q))?;
    if left == right {
        Ok(())
    } else {
        Err(Failure::Invalid("antidifference identity"))
    }
}

/// Independently verify a recurrence, the regular certificate at each
/// boundary, the link to the rational multiplier, and exact initial values.
pub fn check_zeilberger(
    cx: &Context,
    term: &Expr,
    n: &Expr,
    k: &Expr,
    cert: &Telescoper,
) -> Answer<()> {
    symbols(cx, term, &[n, k])?;
    let vars = [n, k];
    let r = Ring::new(&vars);
    let t = Term::parse(&r, term, 1)?;
    t.kernel.finite_domain()?;
    let order = cert
        .coefficients
        .len()
        .checked_sub(1)
        .filter(|&j| j <= MAX_ORDER)
        .ok_or(Failure::Invalid("recurrence order"))?;
    let coefficients = cert
        .coefficients
        .iter()
        .map(|p| {
            let p = read(&r, cx, p)?;
            if p.degree(1) > 0 {
                return Err(Failure::Invalid("recurrence depends on k"));
            }
            Ok(p)
        })
        .collect::<Answer<Vec<_>>>()?;
    let start = start(&r, &coefficients[order]).ok_or(Failure::Invalid(
        "unproved nonvanishing leading coefficient",
    ))?;
    if cert.initial.len() != start + order {
        return Err(Failure::Invalid("initial value count"));
    }
    let w = read(&r, cx, &cert.witness)?;
    let (p, q) = ratio(&r, cx, &cert.ratio)?;
    let (u, v) = certificate_ratio(&r, &t, order, &w)?;
    if r.product(&p, &v)? != r.product(&q, &u)? {
        return Err(Failure::Invalid("rational/regular certificate mismatch"));
    }
    let (base, h) = t.kernel.bases(order as i64);
    // As proved by the construction, H has support [L+1,U], where T has
    // [L,U]. Both certificate endpoints are consequently ZERO, not 0*∞.
    base.finite_domain()?;
    h.finite_domain()?;
    let one = r.one();
    let polynomial = |(p, q): (P, P)| {
        if q == one {
            Ok(p)
        } else {
            Err(Failure::Invalid("boundary regularity"))
        }
    };
    let a = polynomial(h.ratio(&base, &r, 1, 0, 1)?)?;
    let b = polynomial(h.ratio(&base, &r, 1, 0, 0)?)?;
    let mut residual = r.product(&a, &r.shift(&w, 1, 1))?.sub(&r.product(&b, &w)?);
    for (j, c) in coefficients.iter().enumerate() {
        let ratio = polynomial(t.kernel.ratio(&base, &r, 1, j as i64, 0)?)?;
        let summand = r.product(&ratio, &r.shift(&t.weight, 0, j as i64))?;
        residual = residual.sub(&r.product(&summand, c)?);
    }
    if !residual.is_zero() {
        return Err(Failure::Invalid("telescoping identity"));
    }
    for (j, value) in cert.initial.iter().enumerate() {
        cx.check_owned(value)
            .map_err(|_| Failure::Invalid("foreign context"))?;
        let expected = t.kernel.sum(&t.weight, j as i64)?;
        if rational(value).as_ref() != Some(&expected) {
            return Err(Failure::Invalid("initial value"));
        }
    }
    Ok(())
}

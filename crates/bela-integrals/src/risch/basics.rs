//! The small tools of `risch.py`: `integer_powers`, `gcdex_diophantine`,
//! `frac_in`, `as_poly_1t` and `derivation`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyMoreContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use num_bigint::BigInt;
use num_integer::Integer as _;

use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::number::{Integer, Number};
use bela_polytools::poly::Poly;

use super::extension::DiffExt;
use super::poly as P;

/// The denominator of a rational number, as a big integer.
pub(crate) fn rat_denom(c: &Context, e: &Expr) -> BigInt {
    let (_, d) = c.as_numer_denom(e);
    match d.as_number() {
        Some(Number::Integer(i)) => i.to_big(),
        _ => BigInt::from(1),
    }
}

/// `reduce(ilcm, xs, 1)`.
pub(crate) fn ilcm_all(xs: impl IntoIterator<Item = BigInt>) -> BigInt {
    xs.into_iter().fold(BigInt::from(1), |a, b| a.lcm(&b))
}

pub(crate) fn big_expr(c: &Context, b: BigInt) -> Expr {
    c.integer(Integer::from_big(b))
}

/// `integer_powers(exprs)`: the expressions grouped by rational multiples
/// of a base term, each an integer multiple of it with content 1, sorted
/// by the base terms' `sort_key`.
#[allow(clippy::type_complexity)]
pub fn integer_powers(c: &Context, exprs: &[Expr]) -> Result<Vec<(Expr, Vec<(Expr, Expr)>)>> {
    integer_powers_typed(c, exprs, &[])
}

/// Preserve Python-number division: a quotient of two Python numbers is
/// a float, so it is not a rational multiplier. Symbolic operands retain
/// the usual exact quotient. The original items are retained by the caller.
#[allow(clippy::type_complexity)]
pub fn integer_powers_typed(
    c: &Context,
    exprs: &[Expr],
    python_numbers: &[bool],
) -> Result<Vec<(Expr, Vec<(Expr, Expr)>)>> {
    if !python_numbers.is_empty() && exprs.len() != python_numbers.len() {
        return Err(Error::InvalidArgument(
            "numeric provenance length mismatch".into(),
        ));
    }
    let mut terms: Vec<(Expr, Vec<(Expr, Expr)>)> = vec![];
    let mut origins = vec![];
    'outer: for (index, term) in exprs.iter().enumerate() {
        for (group, (trm, list)) in terms.iter_mut().enumerate() {
            if python_numbers.get(index).copied().unwrap_or(false) && python_numbers[origins[group]]
            {
                if trm.is_zero() {
                    let float = matches!(term.as_number(), Some(Number::Float(_)))
                        || matches!(trm.as_number(), Some(Number::Float(_)));
                    return Err(Error::ZeroDivision(
                        if float {
                            "float division by zero"
                        } else {
                            "division by zero"
                        }
                        .into(),
                    ));
                }
                continue;
            }
            let a = c.cancel(&c.div_(term, trm), &[])?;
            if matches!(
                a.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) {
                list.push((term.clone(), a));
                continue 'outer;
            }
        }
        // Python's dict assignment replaces an equal key's list rather
        // than adding another group (notably for repeated Python ints).
        if let Some((_, list)) = terms.iter_mut().find(|(key, _)| key == term) {
            *list = vec![(term.clone(), c.one())];
        } else {
            terms.push((term.clone(), vec![(term.clone(), c.one())]));
            if !python_numbers.is_empty() {
                origins.push(index);
            }
        }
    }
    let mut out: Vec<(Expr, Vec<(Expr, Expr)>)> = vec![];
    for (group, (term, list)) in terms.into_iter().enumerate() {
        // reduce(ilcm, ...) returns a Python int for two or more entries,
        // but the sole denominator remains a symbolic Integer. Consequently
        // a literal base divided by that int is a float; SymPy subsequently
        // asks it for sort_key and raises AttributeError.
        if !python_numbers.is_empty() && python_numbers[origins[group]] && list.len() > 1 {
            return Err(Error::Attribute(
                "'float' object has no attribute 'sort_key'".into(),
            ));
        }
        let cd = ilcm_all(list.iter().map(|(_, i)| rat_denom(c, i)));
        let cde = big_expr(c, cd);
        let newterm = c.div_(&term, &cde);
        let mults = list
            .into_iter()
            .map(|(i, j)| (i, c.mul_(vec![j, cde.clone()])))
            .collect();
        if let Some(slot) = out.iter_mut().find(|(k, _)| *k == newterm) {
            slot.1 = mults;
        } else {
            out.push((newterm, mults));
        }
    }
    out.sort_by_cached_key(|(k, _)| crate::order::sort_key(k));
    Ok(out)
}

/// `gcdex_diophantine(a, b, c)`: `(s, t)` with `s*a + t*b == c` and
/// `s == 0` or `deg(s) < deg(b)`.
pub fn gcdex_diophantine(c: &Context, a: &Poly, b: &Poly, cc: &Poly) -> Result<(Poly, Poly)> {
    let (s, g) = c.poly_half_gcdex(a, b)?;
    let mut s = P::mul(c, &s, &P::exquo(c, cc, &g)?)?;
    if !P::is_zero(c, &s) && P::deg(&s) >= P::deg(b) {
        s = P::div(c, &s, b)?.1;
    }
    let t = P::exquo(c, &P::sub(c, cc, &P::mul(c, &s, a)?)?, b)?;
    Ok((s, t))
}

/// `frac_in(f, t, cancel=..., field=...)` of an expression (pass
/// `fa.as_expr()/fd.as_expr()` for a pair, `p.as_expr()` for a poly).
pub fn frac_in(c: &Context, f: &Expr, t: &Expr, cancel: bool, field: bool) -> Result<(Poly, Poly)> {
    let (n, d) = c.as_numer_denom(f);
    let gens = std::slice::from_ref(t);
    let conv = |e: &Expr| -> Result<Option<Poly>> {
        if field {
            match P::poly_field(c, e, gens) {
                Ok(p) => Ok(Some(p)),
                Err(Error::Polynomial(_)) => Ok(None),
                Err(e) => Err(e),
            }
        } else {
            P::as_poly(c, e, gens)
        }
    };
    let (Some(fa), Some(fd)) = (conv(&n)?, conv(&d)?) else {
        return Err(Error::InvalidArgument(format!(
            "Could not turn {} into a fraction in {}.",
            crate::display::to_str(f),
            crate::display::to_str(t)
        )));
    };
    if cancel {
        return P::cancel(c, &fa, &fd);
    }
    Ok((fa, fd))
}

/// `frac_in((fa, fd), t)`.
pub fn frac_in_pair(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    t: &Expr,
    cancel: bool,
) -> Result<(Poly, Poly)> {
    let f = c.div_(&P::ex(c, fa), &P::ex(c, fd));
    frac_in(c, &f, t, cancel, false)
}

/// `as_poly_1t(p, t, z)`: an element of `K[t, 1/t]` as a poly in `t` and
/// `z = 1/t`.
pub fn as_poly_1t(c: &Context, p: &Expr, t: &Expr, z: &Expr) -> Result<Poly> {
    let (pa, pd) = frac_in(c, p, t, true, false)?;
    if !P::is_monomial(c, &pd) {
        return Err(Error::Polynomial(format!(
            "{} is not an element of K[{t}, 1/{t}].",
            crate::display::to_str(p),
            t = crate::display::to_str(t)
        )));
    }
    let (t_part, remainder) = P::div(c, &pa, &pd)?;
    let tz = [t.clone(), z.clone()];
    let mut ans = P::repoly(c, &t_part, &tz)?;
    if !P::is_zero(c, &remainder) {
        let k = &remainder.dom;
        let tp = P::poly_dom(c, t, &remainder.gens, k)?;
        let r = P::deg(&pd) - P::deg(&remainder);
        // `remainder.transform(one, tp)`: t**n * remainder(1/t).
        let tr = bela_polys::densetools::dup_transform(
            remainder.rep.leaf(),
            &[k.one()],
            &[k.one(), k.zero()],
            k,
        );
        let tr = c.poly_per(&remainder, bela_polys::densebasic::Dmp::L(tr));
        let z_part = P::mul(c, &tr, &P::pow(c, &tp, r.max(0) as usize))?;
        let z_part = P::replace_gen(c, &z_part, t, z);
        let z_part = P::to_field(c, &z_part)?;
        let z_part = P::ground(c, &z_part, "quo", &P::lc(c, &pd))?;
        ans = P::add(c, &ans, &P::repoly(c, &z_part, &tz)?)?;
    }
    Ok(ans)
}

/// The argument of `derivation`: a poly or an expression.
#[derive(Clone, Debug)]
pub enum PolyOrExpr {
    Poly(Poly),
    Expr(Expr),
}

impl PolyOrExpr {
    pub fn as_expr(&self, c: &Context) -> Expr {
        match self {
            PolyOrExpr::Poly(p) => P::ex(c, p),
            PolyOrExpr::Expr(e) => e.clone(),
        }
    }
}

/// `e.subs([(old, new), ...])`: the pairs in order.
pub fn subs_seq(c: &Context, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    let mut r = e.clone();
    for (o, n) in pairs {
        if o != n {
            r = c.subs(&r, o, n)?;
        }
    }
    Ok(r)
}

/// `e.diff(v)`.
pub(crate) fn diff(c: &Context, e: &Expr, v: &Expr) -> Result<Expr> {
    c.derivative(e, &[(v.clone(), c.one())], true)
}

/// `derivation(p, DE, coefficientD, basic=False)`: `Dp`, a poly in `DE.t`.
pub fn derivation(c: &Context, p: &Poly, de: &mut DiffExt, coefficient_d: bool) -> Result<Poly> {
    derivation_of(c, &PolyOrExpr::Poly(p.clone()), de, coefficient_d)
}

/// `derivation(p, DE, coefficientD)` of a poly or an expression.
pub fn derivation_of(
    c: &Context,
    p: &PolyOrExpr,
    de: &mut DiffExt,
    coefficient_d: bool,
) -> Result<Poly> {
    let t = de.t.clone();
    let mut r = P::poly_int(c, 0, &t)?;
    if coefficient_d {
        if de.level <= -(de.t_list.len() as i64) {
            return Ok(r);
        }
        de.decrement_level()?;
    }
    let res = (|| -> Result<Poly> {
        let (ds, ts) = de.up_to_level();
        for (d, v) in ds.iter().zip(&ts) {
            let vs = std::slice::from_ref(v);
            let pv = match p {
                PolyOrExpr::Poly(q) => P::repoly_opt(c, q, vs)?,
                PolyOrExpr::Expr(e) => P::as_poly(c, e, vs)?,
            };
            let dpv = match pv {
                Some(q) => P::ex(c, &P::diff_in(c, &q, v)?),
                None => diff(c, &p.as_expr(c), v)?,
            };
            let term = c.mul_(vec![P::ex(c, d), dpv]);
            let tp = P::as_poly(c, &term, std::slice::from_ref(&t))?.ok_or_else(|| {
                Error::Type("unsupported operand type(s) for +: 'Poly' and 'NoneType'".into())
            })?;
            r = P::add(c, &r, &tp)?;
        }
        Ok(r)
    })();
    if coefficient_d {
        de.increment_level()?;
    }
    res
}

/// `derivation(p, DE, coefficientD, basic=True)`: `Dp` as a cancelled
/// expression.
pub fn derivation_basic(
    c: &Context,
    p: &PolyOrExpr,
    de: &mut DiffExt,
    coefficient_d: bool,
) -> Result<Expr> {
    if coefficient_d {
        if de.level <= -(de.t_list.len() as i64) {
            return Ok(c.zero());
        }
        de.decrement_level()?;
    }
    let res = (|| -> Result<Expr> {
        let (ds, ts) = de.up_to_level();
        let pe = p.as_expr(c);
        let mut r = vec![];
        for (d, v) in ds.iter().zip(&ts) {
            r.push(c.mul_(vec![P::ex(c, d), diff(c, &pe, v)?]));
        }
        // `r = 0; r += ...`: summed one term at a time.
        let mut acc = c.zero();
        for term in r {
            acc = c.add_(vec![acc, term]);
        }
        c.cancel(&acc, &[])
    })();
    if coefficient_d {
        de.increment_level()?;
    }
    res
}

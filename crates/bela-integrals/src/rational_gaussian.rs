//! Exact, bounded recognition of Gaussian differentials over Q(x).
use bela_core::{Context, Expr, Func, Node, Number, Result, Special};
use bela_polys::domain::{Coef, Dom, PolyError};
use bela_polys::fields::{FractionPolynomial, SFrac};
use bela_polys::rings::{PolyRing, SPoly};
use bela_polytools::bridge::{expr_gen, field_from_expr, poly_as_expr, to_sympy};

#[cfg(test)]
mod tests;

pub(crate) enum Attempt {
    Primitive(Expr),
    Hold,
    Miss,
}

const DEGREE: usize = 24;

/// A bound on the larger of the numerator and denominator degrees,
/// without actually expanding or cancelling the expression.
fn rational_size(e: &Expr, x: &Expr, depth: usize, fuel: &mut usize) -> Option<usize> {
    if depth == 0 || *fuel == 0 {
        return None;
    }
    *fuel -= 1;
    if e == x {
        return Some(1);
    }
    let degree = match e.node() {
        Node::Number(Number::Integer(n)) if n.to_i64().is_some() => 0,
        Node::Number(Number::Rational(q))
            if q.numer().to_i64().is_some() && q.denom().to_i64().is_some() =>
        {
            0
        }
        Node::Add(items) | Node::Mul(items) => {
            let mut degree = 0;
            for item in items {
                degree += rational_size(item, x, depth - 1, fuel)?;
            }
            degree
        }
        Node::Pow([base, power]) => {
            let n = crate::rde::special::as_i64(power)?.unsigned_abs();
            if n > DEGREE as u64 {
                return None;
            }
            rational_size(base, x, depth - 1, fuel)? * n as usize
        }
        _ => return None,
    };
    (degree <= DEGREE).then_some(degree)
}

/// A nonzero polynomial is a scalar times a square exactly when its
/// monic normalization is a square. Recover the root from high to low.
fn square_part(p: &SPoly) -> Option<(Coef, SPoly, SPoly)> {
    let (m, scale) = p.leading_term()?;
    if m[0] % 2 != 0 {
        return None;
    }
    let k = p.k();
    let degree = m[0] / 2;
    let p = p.quo_ground(scale).ok()?;
    let term = |n, a| SPoly::from_terms(&p.ring, [(vec![n], a)]);
    let mut q = term(degree, k.one());
    for j in (0..degree).rev() {
        let a = k.sub(
            &p.coeff_of(&[degree + j]),
            &q.pow(2).coeff_of(&[degree + j]),
        );
        let a = k.exquo(&a, &k.from_int(2)).ok()?;
        q = q.add(&term(j, a));
    }
    let residual = p.sub(&q.pow(2));
    Some((scale.clone(), q, residual))
}

fn square_shape(p: &SPoly) -> Option<(Coef, SPoly)> {
    let (scale, q, residual) = square_part(p)?;
    residual.is_zero().then_some((scale, q))
}

struct Candidate {
    offset: Coef,
    scale: Coef,
    numer: SPoly,
}

/// Find offsets k for H = a(P/S)^2 + k, with S the monic square root
/// of the reduced denominator. If P is nonconstant, any irreducible
/// factor F of P divides N'S - 2NS', and N == k*S^2 modulo F. The
/// constant-numerator case is covered by the value at infinity.
fn candidates(n: &SPoly, d: &SPoly, s: &SPoly) -> Result<Vec<Candidate>> {
    let k = n.k();
    let mut out = Vec::new();
    let mut tried = Vec::new();
    let mut add = |offset: Coef| {
        if tried.contains(&offset) {
            return;
        }
        let shifted = n.sub(&d.mul_ground(&offset));
        tried.push(offset.clone());
        if let Some((scale, numer)) = square_shape(&shifted)
            && !(numer.is_ground() && s.is_ground())
        {
            out.push(Candidate {
                offset,
                scale,
                numer,
            });
        }
    };
    add(k.zero());
    if n.degree(0) == d.degree(0) {
        add(n.leading_term().expect("nonzero exponent").1.clone());
    }
    if s.is_ground() {
        // A polynomial can have at most one offset: compute the
        // constant left over after the high coefficients fix the root.
        if let Some((scale, _, residual)) = square_part(n)
            && residual.is_ground()
        {
            add(k.mul(&scale, &residual.constant()));
        }
        return Ok(out);
    }
    let critical = n
        .diff_in(0)
        .mul(s)
        .sub(&n.mul(&s.diff_in(0)).mul_ground(&k.from_int(2)));
    let Ok((_, critical, _)) = critical.cofactors(s) else {
        return Ok(out);
    };
    // Limit both the input to the factorer and the speculative work.
    if critical.is_ground()
        || critical.degree(0) > 12
        || critical
            .coefficients()
            .any(|a| !matches!(a, Coef::Rat(q) if q.numer().bits() <= 64 && q.denom().bits() <= 64))
    {
        return Ok(out);
    }
    let factors = bela_polys::factorization::dmp_factor_list_polling(
        &critical.to_dense(),
        0,
        k,
        &mut || {
            if bela_core::interrupt::check().is_err() {
                Err(PolyError::Other(
                    "rational Gaussian recognition interrupted".into(),
                ))
            } else {
                Ok(())
            }
        },
    );
    bela_core::interrupt::check()?;
    if let Ok((_, factors)) = factors {
        for (f, _) in factors {
            let f = SPoly::from_dense(&n.ring, &f);
            let (Ok(a), Ok(b)) = (n.rem(&f), d.rem(&f)) else {
                continue;
            };
            if let Some((m, lc)) = b.leading_term()
                && let Ok(offset) = k.exquo(&a.coeff_of(m), lc)
                && b.mul_ground(&offset) == a
            {
                add(offset);
            }
        }
    }
    Ok(out)
}

/// Column elimination: each polynomial is one column, with rows indexed
/// by powers of x. Keep the change of basis to recover the coefficients
/// of the original derivatives, not just a span-membership decision.
fn split(columns: impl ExactSizeIterator<Item = SPoly>, mut target: SPoly) -> Option<Vec<Coef>> {
    let k = target.ring.dom.clone();
    let mut result = vec![k.zero(); columns.len()];
    let mut basis: Vec<(SPoly, Vec<Coef>)> = Vec::new();
    let reduce = |p: &mut SPoly, v: &mut [Coef], basis: &[(SPoly, Vec<Coef>)]| -> Option<()> {
        for (q, w) in basis {
            let (m, lc) = q.leading_term()?;
            let a = k.exquo(&p.coeff_of(m), lc).ok()?;
            *p = p.sub(&q.mul_ground(&a));
            for (v, w) in v.iter_mut().zip(w) {
                *v = k.sub(v, &k.mul(&a, w));
            }
        }
        Some(())
    };
    for (i, mut p) in columns.enumerate() {
        let mut v = vec![k.zero(); result.len()];
        v[i] = k.one();
        reduce(&mut p, &mut v, &basis)?;
        if !p.is_zero() {
            basis.push((p, v));
        }
    }
    reduce(&mut target, &mut result, &basis)?;
    target
        .is_zero()
        .then(|| result.iter().map(|a| k.neg(a)).collect())
}

/// If c's denominator divides D, a rational R solving R' + H'R = c
/// cannot have any finite poles. At a pole of H of order m, with c's
/// pole order p <= m, R needs a zero of order at least m+1-p. Thus a
/// nonzero R is a polynomial of degree at least deg(D)-deg(den(c))+1.
/// At infinity compare the degree of H'R with the degree of c.
fn no_elementary_primitive(c: &SFrac, n: &SPoly, d: &SPoly) -> bool {
    let growth = n.degree(0) - d.degree(0);
    !d.is_ground()
        && growth >= 2
        && c.numer.degree(0) < n.degree(0)
        && d.rem(&c.denom).is_ok_and(|r| r.is_zero())
}

pub(crate) fn integrate(c: &Context, f: &Expr, x: &Expr) -> Result<Attempt> {
    use Attempt::{Hold, Miss, Primitive};
    if !matches!(x.node(), Node::Symbol(_)) {
        return Ok(Miss);
    }
    let factors = match f.node() {
        Node::Mul(factors) => factors.as_ref(),
        _ => std::slice::from_ref(f),
    };
    let mut exponentials = factors
        .iter()
        .enumerate()
        .filter_map(|(i, f)| match f.node() {
            Node::Func(Func::Exp, args) if let [arg] = args.as_ref() => Some((i, arg)),
            Node::Pow([base, power]) if matches!(base.node(), Node::Special(Special::E)) => {
                Some((i, power))
            }
            _ => None,
        });
    let Some((index, h)) = exponentials.next() else {
        return Ok(Miss);
    };
    if exponentials.next().is_some() || !bela_core::assume::commutes(x) {
        return Ok(Miss);
    }
    let cofactor = c.mul(
        factors[..index]
            .iter()
            .chain(&factors[index + 1..])
            .cloned()
            .collect::<Vec<_>>(),
    )?;
    if rational_size(h, x, 16, &mut 96).is_none()
        || rational_size(&cofactor, x, 16, &mut 96).is_none()
    {
        return Ok(Miss);
    }
    let ring = PolyRing::new(vec![expr_gen(x)], Dom::QQ);
    let (Ok(h), Ok(cofactor)) = (field_from_expr(h, &ring), field_from_expr(&cofactor, &ring))
    else {
        return Ok(Miss);
    };
    // Keep ordinary quadratic Gaussians on their established path.
    if h.denom.is_ground() && h.numer.degree(0) <= 2 {
        return Ok(Miss);
    }
    let Some((lc, s)) = square_shape(&h.denom) else {
        return Ok(Miss);
    };
    let Ok(n) = h.numer.quo_ground(&lc) else {
        return Ok(Miss);
    };
    let d = s.pow(2);
    let choices = candidates(&n, &d, &s)?;
    if choices.is_empty() {
        return Ok(Miss);
    }
    let columns = choices.iter().map(|choice| {
        choice
            .numer
            .diff_in(0)
            .mul(&s)
            .sub(&choice.numer.mul(&s.diff_in(0)))
            .mul(&cofactor.denom)
    });
    let Some(weights) = split(columns, cofactor.numer.mul(&d)) else {
        return Ok(if no_elementary_primitive(&cofactor, &n, &d) {
            Hold
        } else {
            Miss
        });
    };
    let x = std::slice::from_ref(x);
    let denom = poly_as_expr(&s, x);
    let half_sqrt_pi = c.half() * c.pi().pow(&c.half());
    let mut terms = Vec::new();
    for (choice, weight) in choices.into_iter().zip(weights) {
        if weight.is_zero() {
            continue;
        }
        let a = to_sympy(c, &choice.scale);
        let (head, abs) = if ring.dom.is_positive(&choice.scale) {
            (Func::Erfi, a)
        } else {
            (Func::Erf, -a)
        };
        let root = abs.pow(&c.half());
        // d(erf(√|a| r))/dx = 2√|a|/√π exp(a r²) r' when a < 0;
        // erfi gives the same formula for a > 0. No square root of r²
        // (which would introduce an absolute value) is taken here.
        let argument = &root * poly_as_expr(&choice.numer, x) / &denom;
        terms.push(
            to_sympy(c, &weight)
                * to_sympy(c, &choice.offset).exp()
                * &half_sqrt_pi
                * c.func(head, &[argument])?
                / root,
        );
    }
    Ok(Primitive(c.add(terms)?))
}

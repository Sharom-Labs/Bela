//! Numbers that rule a symmetry out before the algebra that would show it.
//!
//! The heuristics build long expressions and ask in the end whether they are
//! zero, or free of a variable. For most equations they are not, and a value at
//! one point says so at once. Only what is certainly not zero is refuted here;
//! everything else goes on to the algebra.
//!
//! A mistake here can lose a method and can't give a wrong answer: the only
//! outcome is that a heuristic returns no symmetry, as it does for most
//! equations, and `dsolve` goes on with the next one. No symmetry and no
//! solution is ever made from these values.
use super::*;
use num_complex::Complex64;

/// Values of `x` and `y`, in hundredths.
const POINTS: [(i64, i64); 2] = [(137, 83), (59, 211)];

/// Whether `e` is not zero for some values of `x`, `y`, and the parameters.
pub(super) fn is_not_zero(c: &Context, e: &Expr, x: &Expr, y: &Expr) -> bool {
    if e.is_zero() || !applied_undefs(e).is_empty() {
        return false;
    }
    let mut parameters: Vec<Expr> = free(c, e)
        .into_iter()
        .filter(|s| s != x && s != y)
        .collect();
    crate::order::ordered(&mut parameters);
    // Values that contradict what is known of a parameter say nothing.
    if parameters.iter().any(|s| {
        let known = crate::assume::facts(s);
        known.positive() == Some(false) || known.integer().is_some()
    }) {
        return false;
    }
    let mut at: Vec<(Expr, Expr)> = parameters
        .iter()
        .enumerate()
        .map(|(i, s)| (s.clone(), rat(c, 113 + 37 * i as i64, 100)))
        .collect();
    let base = at.len();
    let refuted = POINTS.iter().all(|&(of_x, of_y)| {
        at.truncate(base);
        at.push((x.clone(), rat(c, of_x, 100)));
        at.push((y.clone(), rat(c, of_y, 100)));
        let value = |e: &Expr| -> Option<Complex64> {
            let e = xreplace(e, &at).ok()?;
            crate::numeric::complex_value_evalf_bounded(c, &e, 64)
                .filter(|z| z.re.is_finite() && z.im.is_finite())
        };
        let terms = c.make_add_args(e);
        let Some(parts) = terms.iter().map(value).collect::<Option<Vec<_>>>() else {
            return false;
        };
        let size: f64 = parts.iter().map(|z| z.norm()).sum();
        // The rounding of a product that is zero is far below the floor.
        parts.iter().sum::<Complex64>().norm() > (1e-6 * size).max(1e-20)
    });
    refuted && crate::build::take_pending_error().is_none()
}

/// Whether `a/b` depends on `y`.
pub(super) fn quotient_depends_on(
    c: &Context,
    a: &Expr,
    b: &Expr,
    x: &Expr,
    y: &Expr,
) -> Result<bool> {
    let change = sub(c, &m2(c, &diff(c, a, y)?, b), &m2(c, a, &diff(c, b, y)?));
    Ok(is_not_zero(c, &change, x, y))
}

/// The prime 2^61 - 1.
const PRIME: u64 = (1 << 61) - 1;

fn times(a: u64, b: u64) -> u64 {
    (u128::from(a) * u128::from(b) % u128::from(PRIME)) as u64
}

fn plus(a: u64, b: u64) -> u64 {
    (a + b) % PRIME
}

fn minus(a: u64, b: u64) -> u64 {
    plus(a, PRIME - b)
}

fn power(mut a: u64, mut n: u64) -> u64 {
    let mut out = 1;
    while n > 0 {
        if n & 1 == 1 {
            out = times(out, a);
        }
        a = times(a, a);
        n >>= 1;
    }
    out
}

/// The value of a rational function modulo [`PRIME`].
fn residue(e: &Expr, at: &crate::hash::ExprMap<u64>) -> Option<u64> {
    use crate::number::Number;
    let integer = |i: &bela_core::number::Integer| -> Option<u64> {
        let i = i.to_i64()?;
        let size = i.unsigned_abs() % PRIME;
        Some(if i < 0 { minus(0, size) } else { size })
    };
    match e.node() {
        Node::Symbol(_) => at.get(e).copied(),
        Node::Number(Number::Integer(i)) => integer(i),
        Node::Number(Number::Rational(r)) => {
            let below = integer(r.denom())?;
            Some(times(integer(r.numer())?, power(below, PRIME - 2)))
        }
        Node::Add(a) => a
            .iter()
            .try_fold(0, |sum, t| Some(plus(sum, residue(t, at)?))),
        Node::Mul(a) => a
            .iter()
            .try_fold(1, |product, t| Some(times(product, residue(t, at)?))),
        Node::Pow([base, n]) => {
            let n = n.as_number().and_then(num_to_i64)?;
            let base = residue(base, at)?;
            let value = power(base, n.unsigned_abs());
            match n {
                0.. => Some(value),
                _ if value == 0 => None,
                _ => Some(power(value, PRIME - 2)),
            }
        }
        _ => None,
    }
}

/// A linear condition on polynomials in `x` and `y`: for each of them the
/// factors of the polynomial and of its derivatives by `x` and by `y`.
pub(super) type Condition = Vec<[Expr; 3]>;

/// The most unknown coefficients to look at.
const UNKNOWNS: usize = 400;

/// Whether only zero satisfies `condition` among the polynomials up to a total
/// degree. There are as many equations as coefficients and a few more, at
/// points modulo a prime: when these have full rank, so have those for all
/// `x`, `y`, and parameters.
pub(super) fn only_zero_solves(
    c: &Context,
    condition: &Condition,
    degree: usize,
    x: &Expr,
    y: &Expr,
) -> bool {
    let unknowns = condition.len() * (degree + 1) * (degree + 2) / 2;
    if unknowns > UNKNOWNS {
        return false;
    }
    let mut parameters = crate::hash::ExprSet::default();
    for e in condition.iter().flatten() {
        parameters.extend(free(c, e));
    }
    let mut parameters: Vec<Expr> = parameters
        .into_iter()
        .filter(|s| s != x && s != y)
        .collect();
    crate::order::ordered(&mut parameters);
    // A fixed sequence of values without a pattern (the generator splitmix64).
    // With a linear one all points would be on one line.
    let mut state = 0_u64;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % PRIME
    };
    let mut at: crate::hash::ExprMap<u64> = parameters.into_iter().map(|s| (s, next())).collect();
    // The rows that are independent, each with its first nonzero place, where
    // it is one.
    let mut rows: Vec<(usize, Vec<u64>)> = Vec::with_capacity(unknowns);
    let mut missing = 5;
    while rows.len() < unknowns {
        let (of_x, of_y) = (next(), next());
        at.insert(x.clone(), of_x);
        at.insert(y.clone(), of_y);
        let powers = |v: u64| -> Vec<u64> {
            std::iter::successors(Some(1), |p| Some(times(*p, v)))
                .take(degree + 1)
                .collect()
        };
        let (xs, ys) = (powers(of_x), powers(of_y));
        let mut row = Vec::with_capacity(unknowns);
        for factors in condition {
            let mut values = [0; 3];
            for (value, e) in values.iter_mut().zip(factors) {
                let Some(found) = residue(e, &at) else {
                    return false;
                };
                *value = found;
            }
            for i in 0..=degree {
                for j in 0..=degree - i {
                    let mut entry = times(values[0], times(xs[i], ys[j]));
                    if i > 0 {
                        let slope = times(i as u64, times(xs[i - 1], ys[j]));
                        entry = plus(entry, times(values[1], slope));
                    }
                    if j > 0 {
                        let slope = times(j as u64, times(xs[i], ys[j - 1]));
                        entry = plus(entry, times(values[2], slope));
                    }
                    row.push(entry);
                }
            }
        }
        for (place, known) in &rows {
            let factor = row[*place];
            if factor != 0 {
                for (entry, k) in row.iter_mut().zip(known).skip(*place) {
                    *entry = minus(*entry, times(factor, *k));
                }
            }
        }
        match row.iter().position(|e| *e != 0) {
            Some(place) => {
                let inverse = power(row[place], PRIME - 2);
                for entry in &mut row {
                    *entry = times(*entry, inverse);
                }
                rows.push((place, row));
            }
            None if missing == 0 => return false,
            None => missing -= 1,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Context, Expr, Expr) {
        crate::test_support::install_subsystems();
        bela_evalf::install();
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        (c, x, y)
    }

    #[test]
    fn a_hidden_zero_is_not_refuted() {
        let (c, x, y) = setup();
        let a = c.symbol("a");
        let root = sqrt(&c, &a2(&c, &x, &a));
        let square = powi(&c, &a2(&c, &root, &y), 2);
        let written_out = add(
            &c,
            vec![
                x.clone(),
                a.clone(),
                powi(&c, &y, 2),
                mul(&c, vec![c.integer(2), y.clone(), root.clone()]),
            ],
        );
        let zero = sub(&c, &square, &written_out);
        assert!(!is_not_zero(&c, &zero, &x, &y));
        assert!(!is_not_zero(&c, &m2(&c, &root, &zero), &x, &y));
        assert!(is_not_zero(&c, &a2(&c, &zero, &a), &x, &y));
        // a/b = y*(x + 1)/y
        let b = a2(&c, &y, &c.one());
        let a = m2(&c, &x, &b);
        assert!(!quotient_depends_on(&c, &a, &b, &x, &y).unwrap());
        assert!(quotient_depends_on(&c, &a, &y, &x, &y).unwrap());
    }

    /// The condition of `bivariate` for `y' = h`.
    fn symmetry(c: &Context, h: &Expr, x: &Expr, y: &Expr) -> Condition {
        let (hx, hy) = (diff(c, h, x).unwrap(), diff(c, h, y).unwrap());
        vec![
            [neg(c, &hx), neg(c, h), neg(c, &powi(c, h, 2))],
            [neg(c, &hy), c.one(), h.clone()],
        ]
    }

    #[test]
    fn a_polynomial_symmetry_is_not_refuted() {
        let (c, x, y) = setup();
        let k = c.symbol("k");
        // k*(x^2 + y^2)/(x*y) doesn't change with (x, y) -> (t*x, t*y).
        let squares = a2(&c, &powi(&c, &x, 2), &powi(&c, &y, 2));
        let h = m2(&c, &k, &div(&c, &squares, &m2(&c, &x, &y)));
        let condition = symmetry(&c, &h, &x, &y);
        assert!(only_zero_solves(&c, &condition, 0, &x, &y));
        assert!(!only_zero_solves(&c, &condition, 1, &x, &y));
        // The trivial one of y' = x*y + k: xi = 1, eta = x*y + k.
        let h = a2(&c, &m2(&c, &x, &y), &k);
        let condition = symmetry(&c, &h, &x, &y);
        assert!(only_zero_solves(&c, &condition, 1, &x, &y));
        assert!(!only_zero_solves(&c, &condition, 2, &x, &y));
    }
}

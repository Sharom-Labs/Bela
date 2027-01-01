//! `3F2`, `4F3`, ... beside the circle of convergence, by the transformation of
//! Euler, as DLMF 15.8.1 has it for `2F1`.
//!
//! With the differences `c(n) = sum((-1)**k*binomial(n, k)*u(k), (k, 0, n))` of
//! the coefficients `u` without the first parameter `a`, the function is
//! `(1 - z)**(-a)*sum(rf(a, n)/n!*c(n)*(z/(z - 1))**n, (n, 0, oo))`. This
//! converges for `re(z) < 1/2`, at `z = -1` with a digit for 3.3 terms.

use super::ctx::{Er, PrecGuard, R, add_prec, go_on};
use super::elem::{ldexp, power};
use super::value::V;

/// Upper bounds of the size of `z/(z - 1)`. Nearer to 1 there are too many terms.
const RATIOS: [f64; 4] = [0.51, 0.6, 0.7, 0.85];

/// So many bits may cancel in the sum.
const CANCELLED: i64 = 20;

/// The function for the parameters `a_s`, one more than the `b_s`.
pub(crate) fn by_euler_transform(a_s: &[V], b_s: &[V], z: &V) -> R<V> {
    let size = z.div(&(z - 1))?.abs();
    let bound = RATIOS.into_iter().find(|r| size.lt(&V::f(*r)));
    let (Some(bound), Some((first, others))) = (bound, a_s.split_first()) else {
        return Err(Er::NotImpl);
    };
    let guard = PrecGuard::new();
    let wanted = guard.orig() + CANCELLED + 5;
    let terms = (1.1 * wanted as f64 / -bound.log2()) as i64 + 40;
    // The differences lose a bit in each step.
    add_prec(terms + CANCELLED + 20);
    let (first, ratio) = (first.cv(), z.div(&(z - 1))?);
    let convert = |list: &[V]| -> Vec<V> { list.iter().map(V::cv).collect() };
    let (others, b_s) = (convert(others), convert(b_s));
    let mut row: Vec<V> = vec![];
    let (mut u, mut factor, mut sum) = (V::int(1).cv(), V::int(1).cv(), V::int(0).cv());
    let mut largest = V::int(0).cv();
    let mut small = 0;
    for n in 0..terms {
        go_on()?;
        let mut next = Vec::with_capacity(row.len() + 1);
        next.push(u.clone());
        for (j, old) in row.iter().enumerate() {
            next.push(old - &next[j]);
        }
        row = next;
        let term = &factor * &row[row.len() - 1];
        sum = &sum + &term;
        let size = term.abs();
        if size.gt(&largest) {
            largest = size.clone();
        }
        if size.le(&ldexp(&largest, -wanted)) {
            small += 1;
        } else {
            small = 0;
        }
        if small == 4 {
            if sum.abs().lt(&ldexp(&largest, -CANCELLED)) {
                break;
            }
            let value = &sum * &power(&(1 - z), &(0 - &first))?;
            drop(guard);
            return Ok(value.pos());
        }
        for a in &others {
            u = &u * &(a + n);
        }
        for b in &b_s {
            u = u.div(&(b + n))?;
        }
        let next = &(&factor * &(&first + n)) * &ratio;
        factor = next.div(&V::int(n + 1))?;
    }
    Err(Er::NoConv("the sum of differences has too few digits"))
}

//! Exact rational approximation shared below expression algorithms.
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Zero as _};

pub fn limit_denominator(n: &BigInt, d: &BigInt, max_den: &BigInt) -> (BigInt, BigInt) {
    if d <= max_den {
        return (n.clone(), d.clone());
    }
    let (mut p0, mut q0, mut p1, mut q1) =
        (BigInt::zero(), BigInt::one(), BigInt::one(), BigInt::zero());
    let (mut nn, mut dd) = (n.clone(), d.clone());
    loop {
        let a = nn.div_floor(&dd);
        let q2 = &q0 + &a * &q1;
        if &q2 > max_den {
            break;
        }
        let p2 = &p0 + &a * &p1;
        (p0, q0, p1, q1) = (p1, q1, p2, q2);
        let r = &nn - &a * &dd;
        (nn, dd) = (dd, r);
    }
    let k = (max_den - &q0).div_floor(&q1);
    if BigInt::from(2) * &dd * (&q0 + &k * &q1) <= *d {
        (p1, q1)
    } else {
        (&p0 + &k * &p1, &q0 + &k * &q1)
    }
}

#[cfg(test)]
#[path = "rational/tests.rs"]
mod tests;

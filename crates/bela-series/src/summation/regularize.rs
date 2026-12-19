//! Exact Abel, first-order Cesàro and Euler summation on fully known
//! rational generating functions. A finite prefix alone is not a model.
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Error, Result};

use super::pade::{reduce, squared_distance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Ordinary,
    Abel,
    Cesaro,
    Euler,
}

/// Sum the Taylor coefficients at `at`, after scaling the complete
/// rational generating function to a series in the unit-disk variable.
/// Return the ordinary sum whenever it converges; never return the analytic
/// continuation through poles that obstruct the chosen summation method.
pub fn rational_sum(numerator: &[Q], denominator: &[Q], at: &Q, method: Method) -> Result<Q> {
    let scale = |a: &[Q]| {
        let mut p = Q::one();
        a.iter()
            .map(|x| {
                let v = x * &p;
                p *= at;
                v
            })
            .collect()
    };
    let rational = reduce(scale(numerator), scale(denominator))?;
    let den: Q = rational.denominator.iter().sum();
    let undecided = || {
        Error::Unsupported(format!(
            "cannot establish {method:?} summability of this rational series"
        ))
    };
    if den.is_zero() {
        return Err(undecided());
    }
    let zero = (Q::zero(), Q::zero());
    let minus_one = (-Q::one(), -Q::one());
    let one = Q::one();
    let four = Q::from_integer(4.into());
    for p in rational.poles(&Q::new(1.into(), (1i64 << 30).into()))? {
        let (a, _) = squared_distance(&p.real, &zero);
        let (c, d) = squared_distance(&p.imag, &zero);
        let lo = a + c;
        if lo > one {
            continue;
        } // ordinary convergence at z=1
        let allowed = match method {
            Method::Ordinary => false,
            Method::Abel => lo >= one,
            Method::Cesaro => lo >= one && p.multiplicity == 1,
            Method::Euler => {
                // Binomial means of the partial sums have generating
                // function A(z/(2-z))/(1-z). A pole rho of A maps to
                // 2*rho/(1+rho), or infinity for rho=-1. Require all
                // transformed poles strictly outside the closed disk.
                let (_, re) = squared_distance(&p.real, &minus_one);
                &four * lo > re + d
            }
        };
        if !allowed {
            return Err(undecided());
        }
    }
    Ok(rational.numerator.iter().sum::<Q>() / den)
}

#[cfg(test)]
mod tests;

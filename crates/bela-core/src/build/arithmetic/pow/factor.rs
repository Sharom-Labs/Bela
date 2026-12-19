//! Integer power factorization uses FactorCache's validation even when the
//! symbolic engine does not need to retain its factorization cache entries.

use num_bigint::BigInt;
use num_traits::One;
use bela_ntheory::factor::{Hooks, Opts, factorint_with};

use crate::number::Integer;

#[derive(Default)]
struct CacheValidation(Option<crate::Error>);

impl Hooks for CacheValidation {
    fn cache_add(&mut self, n: &BigInt, factors: &[BigInt]) {
        if self.0.is_some() {
            return;
        }
        // FactorCache.add validates factors in descending order. Callers
        // must supply certified primes: limited Fermat residuals are not
        // cacheable (#28624), even though the partial factorization is valid.
        let mut factors = factors.to_vec();
        factors.sort_by(|a, b| b.cmp(a));
        for factor in factors {
            if factor <= BigInt::one()
                || factor > *n
                || n % &factor != BigInt::from(0)
                || !bela_ntheory::isprime(&factor)
            {
                self.0 = Some(crate::Error::InvalidArgument(format!(
                    "{factor} is not a prime factor of {n}"
                )));
                return;
            }
        }
    }
}

pub(super) fn trial_factors(n: &Integer) -> Option<Vec<(Integer, u64)>> {
    let opts = Opts {
        limit: Some(BigInt::from(1u32 << 15)),
        use_rho: false,
        use_pm1: false,
        ..Default::default()
    };
    let mut hooks = CacheValidation::default();
    let factors = factorint_with(&n.to_big(), &opts, &mut hooks).0;
    if let Some(error) = hooks.0 {
        crate::build::defer_error(error);
        return None;
    }
    Some(
        factors
            .into_iter()
            .map(|(p, e)| (Integer::from_big(p), e))
            .collect(),
    )
}

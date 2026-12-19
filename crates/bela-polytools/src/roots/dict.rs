//! `roots(f, filter=...)` as an ordered `{root: multiplicity}`, the form
//! the integration algorithms and `DiracDelta` expansion use.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsDictContext {
    /// `roots(f, filter=...)` as an ordered `{root: multiplicity}`.
    fn roots_dict(&self, f: &crate::poly::Poly, real: bool) -> Result<Vec<(Expr, usize)>>;
}

impl RootsDictContext for crate::Context {
    fn roots_dict(&self, f: &crate::poly::Poly, real: bool) -> Result<Vec<(Expr, usize)>> {
        let raw = if real {
            self.roots_poly_real(f, Default::default())?
        } else {
            self.roots_poly(f, Default::default(), true)?
        };
        let mut result: Vec<(Expr, usize)> = vec![];
        let insert = |v: &mut Vec<(Expr, usize)>, k: Expr, m: usize| {
            if let Some(e) = v.iter_mut().find(|(r, _)| *r == k) {
                e.1 = m;
            } else {
                v.push((k, m));
            }
        };
        for (k, m) in raw.result {
            insert(&mut result, k, m);
        }
        if real {
            result.retain(|(r, _)| {
                let (n, d) = self.as_numer_denom(r);
                crate::assume::facts(&n).real() == Some(true)
                    && crate::assume::facts(&d).real() == Some(true)
            });
        }
        if let Some(s) = &raw.rescale {
            result = result
                .into_iter()
                .map(|(k, v)| (self.mul_(vec![k, s.clone()]), v))
                .collect();
        }
        if let Some(s) = &raw.translate {
            result = result
                .into_iter()
                .map(|(k, v)| (self.add_(vec![k, s.clone()]), v))
                .collect();
        }
        for (k, m) in raw.zeros {
            insert(&mut result, k, m);
        }
        Ok(result)
    }
}

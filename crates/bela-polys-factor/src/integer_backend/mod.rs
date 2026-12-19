//! Static choice of exact shortcut, FLINT, or Rust integer factoring.

use crate::densebasic::{Dmp, dmp_degree_list};
use crate::domain::{Coef, PResult};
use crate::factortools::{self, Factors, sort_dmp_factors};
pub(crate) use bela_polys::integer_backend::IntegerPoly;
use bela_polys::integer_backend::{external_backend_selected, try_flint_factor};

mod cyclotomic;
#[cfg(test)]
mod cyclotomic_tests;
#[cfg(test)]
mod factor_properties;
#[cfg(test)]
mod head_precision_tests;
#[cfg(test)]
mod norm_product_tests;
#[cfg(test)]
mod short_precision_tests;
#[cfg(all(
    test,
    feature = "flint",
    not(any(target_family = "wasm", target_os = "none", target_os = "uefi"))
))]
mod tests;
#[cfg(test)]
mod wide_norm_tests;
#[cfg(test)]
mod word_remainder_tests;

fn rust_factor(f: IntegerPoly<'_>, roots_first: bool) -> PResult<(Coef, Factors<Dmp>)> {
    match f {
        IntegerPoly::Uni(f) => {
            let (c, factors) = factortools::dup_zz_factor_rust(f, roots_first)?;
            Ok((
                c,
                factors.into_iter().map(|(p, m)| (Dmp::L(p), m)).collect(),
            ))
        }
        IntegerPoly::Multi(f, level) => factortools::dmp_zz_factor_rust(f, level),
    }
}

// The legacy sparse linear split (three or more variables) publishes the
// primitive part with the sign from its coefficient gcd, not necessarily a
// positive leading coefficient. Use that path when it may apply, including
// to the coefficient content recursively factored in a suffix of variables.
fn needs_legacy_linear_split(f: IntegerPoly<'_>, factors: &Factors<Dmp>) -> bool {
    let u = f.level();
    if u < 2 {
        return false;
    }
    let degrees: Vec<_> = factors
        .iter()
        .map(|(p, m)| (dmp_degree_list(p, u), *m))
        .collect();
    let mut suffix = vec![0usize; u + 1];
    for start in 0..=u - 2 {
        suffix.fill(0);
        for (d, m) in &degrees {
            if d[..start].iter().all(|&e| e == 0) {
                for (sum, &e) in suffix[start..].iter_mut().zip(&d[start..]) {
                    *sum = sum.saturating_add((e as usize).saturating_mul(*m));
                }
            }
        }
        if suffix[start..].contains(&1) {
            return true;
        }
    }
    false
}

pub(crate) fn factor(f: IntegerPoly<'_>, roots_first: bool) -> PResult<(Coef, Factors<Dmp>)> {
    let exact = match f {
        IntegerPoly::Uni(p) => cyclotomic::univariate(p)?,
        IntegerPoly::Multi(p, 1) => cyclotomic::homogeneous(p)?,
        _ => None,
    };
    if let Some(factors) = exact {
        return Ok(factors);
    }
    if external_backend_selected()
        && (f.level() == 0 || factortools::hensel_lifting_override().is_none())
        && let Some((content, mut factors)) = try_flint_factor(f)
        && !needs_legacy_linear_split(f, &factors)
    {
        sort_dmp_factors(&mut factors);
        return Ok((content, factors));
    }
    rust_factor(f, roots_first)
}

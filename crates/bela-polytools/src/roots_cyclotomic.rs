//! `roots_cyclotomic(f, factor)`: the roots of a cyclotomic polynomial as
//! exponentials (or as the roots of its factors over `QQ<root(-1, n)>`).
#[allow(unused_imports)]
use crate::prelude::*;

use num_integer::Integer as _;

use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Special};
use crate::poly::Poly;

use super::roots::inv_totient_estimate;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootsCyclotomicContextInternal {
    /// `roots_cyclotomic(f)`.
    fn roots_cyclotomic(&self, f: &Poly) -> Result<Vec<Expr>>;
    /// `roots_cyclotomic(f, factor=True)`: `-h.TC()` of the linear
    /// factors `h` of `f` over `QQ<root(-1, n)>`, in `ordered` order.
    fn roots_cyclotomic_factor(&self, f: &Poly) -> Result<Vec<Expr>>;
    /// The `n` of a cyclotomic polynomial `f`.
    fn cyclotomic_index(&self, f: &Poly) -> Result<i64>;
}

impl RootsCyclotomicContextInternal for crate::Context {
    fn roots_cyclotomic(&self, f: &Poly) -> Result<Vec<Expr>> {
        let n = self.cyclotomic_index(f)?;
        let h = n / 2;
        let mut ks: Vec<i64> = (1..=n).filter(|i| i.gcd(&n) == 1).collect();
        ks.sort_by_key(|&x| if x <= h { (x, -1) } else { ((x - n).abs(), 1) });
        let d = self.div_(
            &self.mul_(vec![
                self.int(2),
                self.imaginary_unit(),
                self.special(Special::Pi),
            ]),
            &self.int(n),
        );
        Ok(ks
            .iter()
            .rev()
            .map(|&k| {
                self.expand_complex_(&self.func_(Func::Exp, vec![self.r_mul(&self.int(k), &d)]))
            })
            .collect())
    }
    fn roots_cyclotomic_factor(&self, f: &Poly) -> Result<Vec<Expr>> {
        let n = self.cyclotomic_index(f)?;
        let q = self.number(crate::Number::from_big_rational(
            num_rational::BigRational::new(1.into(), n.into()),
        ));
        let ext = self.pow_(&self.int(-1), &q);
        // `Poly(f, extension=root(-1, n))`: over `QQ.algebraic_field(ext)`.
        let k = self.nf_algebraic_field(&[ext], None)?;
        let opts = crate::options::PolyOpts {
            gens: f.gens.clone(),
            domain: Some(bela_polys::domain::Dom::Alg(k)),
            ..Default::default()
        };
        let g = self.poly_new_opts(&self.poly_as_expr(f), &opts)?;
        let (_, factors) = self.poly_factor_list_pub(&g)?;
        let hs: Vec<(Expr, Poly)> = factors
            .into_iter()
            .map(|(h, _)| (self.poly_as_expr(&h), h))
            .collect();
        // `ordered`: by `_nodes`, then `default_sort_key` (of the Polys,
        // the same as their expressions' here).
        let mut keyed: Vec<(f64, crate::order::Key, Poly)> = hs
            .into_iter()
            .map(|(e, h)| (crate::order::node_count(&e), crate::order::sort_key(&e), h))
            .collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let hs: Vec<((), Poly)> = keyed.into_iter().map(|(_, _, h)| ((), h)).collect();
        hs.iter()
            .map(|(_, h)| {
                let tc = self.poly_tc(h);
                Ok(self.neg_(&tc))
            })
            .collect()
    }
    fn cyclotomic_index(&self, f: &Poly) -> Result<i64> {
        let m = self.deg(f) as u64;
        let (l, u) = inv_totient_estimate(m);
        let fe = self.poly_as_expr(f);
        let mut found = None;
        for n in l..=u {
            let g = self.cyclotomic_poly_expr(n, &f.gens[0])?;
            if fe == g {
                found = Some(n);
                break;
            }
        }
        Ok(found.ok_or_else(|| {
            Error::InvalidArgument("failed to find index of a cyclotomic polynomial".into())
        })? as i64)
    }
}

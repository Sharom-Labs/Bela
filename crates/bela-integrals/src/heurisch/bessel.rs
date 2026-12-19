//! `BesselTable`: the derivatives of the Bessel functions of orders `n`
//! and `n - 1` in terms of each other, so that the parallel Risch
//! algorithm sees algebraically independent transcendentals.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Expr, Func, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischBesselContextInternal {
    /// `_bessel_table.diffs(f.func, n, z)` and `f.func(n - 1, z)`, for a
    /// Bessel function `f` in the table.
    fn bessel_table_diffs(&self, f: &Expr) -> Option<(Expr, Expr, Expr)>;
}

impl HeurischBesselContextInternal for crate::Context {
    fn bessel_table_diffs(&self, f: &Expr) -> Option<(Expr, Expr, Expr)> {
        use Func as F;
        let Node::Func(g, a) = f.node() else {
            return None;
        };
        let g = *g;
        if !matches!(
            g,
            F::Besselj
                | F::Bessely
                | F::Hankel1
                | F::Hankel2
                | F::Besseli
                | F::Besselk
                | F::Jn
                | F::Yn
        ) {
            return None;
        }
        let (n, z) = (&a[0], &a[1]);
        let one = self.one();
        let nm1 = self.sub_(n, &one);
        let fm1 = self.sf2(g, &nm1, z);
        let f0 = self.sf2(g, n, z);
        // n*f(n, z)/z, or (n + 1)*f(n, z)/z for the spherical ones
        let c = if matches!(g, F::Jn | F::Yn) {
            self.a2(n, &one)
        } else {
            n.clone()
        };
        let nf = self.div_(&self.m2(&c, &f0), z);
        let lead = if g == F::Besselk {
            self.neg_(&fm1)
        } else {
            fm1.clone()
        };
        let d0 = self.sub_(&lead, &nf);
        let t = self.div_(&self.m2(&nm1, &fm1), z);
        let d1 = if g == F::Besseli {
            self.a2(&t, &f0)
        } else {
            self.sub_(&t, &f0)
        };
        Some((d0, d1, fm1))
    }
}

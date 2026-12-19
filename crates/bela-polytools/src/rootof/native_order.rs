//! The native root order of `Polynomial.roots()` and `PolynomialRoot`
//! (docs/design/native-api-and-dialects.md, "Polynomials"): the real roots
//! in ascending order, then the complex roots by real part, then by
//! imaginary part. SymPy's `CRootOf` order agrees on the real roots but
//! orders complex roots factor by factor by their isolating rectangles, so
//! the native index of a complex `CRootOf` is computed here.
//!
//! Roots are compared from 50-digit approximations. Two parts closer than
//! about 40 digits are treated as equal; distinct algebraic numbers that
//! close are not separated.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::poly::Poly;

const DIGITS: i64 = 50;
/// Relative size below which a difference of two 50-digit parts is zero.
const TIE: f64 = 1e-40;

/// One root, approximated: real and imaginary parts as 50-digit numbers.
struct Approx {
    real: bool,
    re: Expr,
    im: Expr,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NativeRootOrderContext {
    /// The positions of `roots` (distinct algebraic numbers) in native
    /// order: `roots[order[0]]` comes first.
    fn native_root_order(&self, roots: &[Expr]) -> Result<Vec<usize>>;
    /// The native index of a `CRootOf` node among the roots of its
    /// (irreducible) polynomial.
    fn rootof_native_index(&self, root: &Expr) -> Result<usize>;
    /// The roots of an irreducible univariate polynomial over `ZZ` or `QQ`
    /// as `CRootOf` nodes (rational ones as numbers), in native order;
    /// only the real ones when `real` is set.
    fn rootof_native_roots(&self, f: &Poly, real: bool) -> Result<Vec<Expr>>;
}

fn number(e: &Expr) -> Option<f64> {
    e.as_number().map(|n| n.to_f64())
}

/// The number of real roots of the irreducible `f` (Sturm). `CRootOf`
/// lists them first, so index `i` is real exactly when `i` is below it.
fn real_count(c: &crate::Context, f: &Poly) -> Result<usize> {
    Ok(c.poly_count_roots(f, None, None)?.max(0) as usize)
}

fn approximate(c: &crate::Context, root: &Expr) -> Result<Approx> {
    let exact_real = match root.node() {
        Node::Number(_) => Some(true),
        Node::Compound(Compound::CRootOf, _) => {
            let (f, i) = c.rootof_parts(root)?;
            Some(i < real_count(c, &f)?)
        }
        _ => None,
    };
    let value = c
        .evalf(root, DIGITS, &crate::build::evalf::EvalfOptions::default())
        .map_err(|e| Error::NotImplemented(format!("cannot evaluate a root numerically: {e:?}")))?;
    let (re, im) = c.as_real_imag_full(&value, false);
    let (Some(r), Some(i)) = (number(&re), number(&im)) else {
        return Err(Error::NotImplemented(format!(
            "cannot order the root {} numerically",
            crate::display::to_str(root)
        )));
    };
    let real = exact_real.unwrap_or_else(|| i.abs() <= TIE * r.abs().max(1.0));
    Ok(Approx { real, re, im })
}

/// `a` against `b`, a difference within the tie tolerance being equal.
fn compare_parts(c: &crate::Context, a: &Expr, b: &Expr) -> Ordering {
    let (x, y) = (number(a).unwrap_or(0.0), number(b).unwrap_or(0.0));
    let scale = x.abs().max(y.abs()).max(1.0);
    let d = c.sub(a, b).ok().and_then(|d| number(&d)).unwrap_or(x - y);
    if d.abs() <= TIE * scale {
        Ordering::Equal
    } else if d < 0.0 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

fn compare_roots(c: &crate::Context, a: &Approx, b: &Approx) -> Ordering {
    b.real
        .cmp(&a.real)
        .then_with(|| compare_parts(c, &a.re, &b.re))
        .then_with(|| {
            if a.real {
                Ordering::Equal
            } else {
                compare_parts(c, &a.im, &b.im)
            }
        })
}

impl NativeRootOrderContext for crate::Context {
    fn native_root_order(&self, roots: &[Expr]) -> Result<Vec<usize>> {
        // For real roots of a single polynomial the stored global indices
        // already encode exact order. In particular, don't numerically
        // refine two nearly touching isolating intervals to sort them.
        if let Some(first) = roots.first()
            && matches!(first.node(), Node::Compound(Compound::CRootOf, _))
        {
            let defining = &first.args()[0];
            let indices = roots
                .iter()
                .map(|r| match r.node() {
                    Node::Compound(Compound::CRootOf, args) if &args[0] == defining => {
                        args[1].as_number()?.as_integer()?.to_i64()
                    }
                    _ => None,
                })
                .collect::<Option<Vec<_>>>();
            if let Some(indices) = indices {
                let (f, _) = self.rootof_parts(first)?;
                let count = real_count(self, &f)?;
                if indices.iter().all(|&i| (i as usize) < count) {
                    let mut order: Vec<_> = (0..roots.len()).collect();
                    order.sort_by_key(|&i| indices[i]);
                    return Ok(order);
                }
            }
        }
        let approx = roots
            .iter()
            .map(|r| approximate(self, r))
            .collect::<Result<Vec<_>>>()?;
        let mut order: Vec<usize> = (0..roots.len()).collect();
        order.sort_by(|&i, &j| compare_roots(self, &approx[i], &approx[j]));
        Ok(order)
    }

    fn rootof_native_index(&self, root: &Expr) -> Result<usize> {
        let (f, i) = self.rootof_parts(root)?;
        let d = self.poly_degree(&f, 0).unwrap_or(0).max(0) as usize;
        let reals = real_count(self, &f)?;
        if i < reals {
            // Both orders list the real roots first, ascending.
            return Ok(i);
        }
        let complex: Vec<Expr> = (reals..d).map(|j| self.crootof_raw(&f, j)).collect();
        let order = self.native_root_order(&complex)?;
        let position = order
            .iter()
            .position(|&k| k + reals == i)
            .expect("the root is one of its polynomial's roots");
        Ok(reals + position)
    }

    fn rootof_native_roots(&self, f: &Poly, real: bool) -> Result<Vec<Expr>> {
        if real {
            return self.rootof_real_roots(f, false);
        }
        let roots = self.rootof_all_roots(f, false)?;
        let order = self.native_root_order(&roots)?;
        Ok(order.into_iter().map(|i| roots[i].clone()).collect())
    }
}

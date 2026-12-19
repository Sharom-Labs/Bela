//! The special functions of the Octave and Julia printers.

use super::super::{CodePrinter, R};
use crate::expr::{Expr, Func, Special};

/// The special functions: Octave's incomplete gamma, Hankel, Airy and
/// exponential integral forms; the normalized `sinc` and the spherical
/// Bessel functions in terms of `besselj`/`bessely` of both.
pub(super) fn special_function(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    let a = e.args();
    let c = e.context();
    match name {
        // Octave implements the regularized incomplete gamma function.
        "lowergamma" => Ok(format!(
            "(gammainc({1}, {0}).*gamma({0}))",
            p.print(&a[0])?,
            p.print(&a[1])?
        )),
        "uppergamma" => Ok(format!(
            "(gammainc({1}, {0}, 'upper').*gamma({0}))",
            p.print(&a[0])?,
            p.print(&a[1])?
        )),
        // Octave's and Julia's sinc are normalized: divide by pi.
        "sinc" => {
            let pi = c.special(Special::Pi);
            let x = c.mul([a[0].clone(), c.pow(&pi, &c.int(-1))?])?;
            Ok(format!("sinc({})", p.print(&x)?))
        }
        "hankel1" | "hankel2" => Ok(format!(
            "besselh({}, {}, {})",
            p.print(&a[0])?,
            if name == "hankel1" { 1 } else { 2 },
            p.print(&a[1])?
        )),
        // sqrt(pi/(2*x))*besselj(n + 1/2, x), as no spherical Bessel
        // functions exist.
        "jn" | "yn" => {
            let (n, x) = (&a[0], &a[1]);
            let pi = c.special(Special::Pi);
            let half = c.rational(1, 2)?;
            let ratio = c.mul([pi, c.pow(&c.mul([c.int(2), x.clone()])?, &c.int(-1))?])?;
            let root = c.pow(&ratio, &half)?;
            let f = if name == "jn" {
                Func::Besselj
            } else {
                Func::Bessely
            };
            let bessel = c.func(f, &[c.add([n.clone(), half])?, x.clone()])?;
            p.print(&c.mul([root, bessel])?)
        }
        "airyai" | "airyaiprime" | "airybi" | "airybiprime" => {
            let k = match name {
                "airyai" => 0,
                "airyaiprime" => 1,
                "airybi" => 2,
                _ => 3,
            };
            Ok(format!("airy({k}, {})", p.print(&a[0])?))
        }
        "expint" => {
            if !a[0].is_one() {
                return p.not_supported(e);
            }
            Ok(format!("expint({})", p.print(&a[1])?))
        }
        _ => p.not_supported(e),
    }
}

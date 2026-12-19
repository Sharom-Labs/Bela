//! Orthogonal generator metadata and expression-only polynomial services.
//! Kept below both polynomial tools and special-function evaluation.
use num_bigint::BigInt;

use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Node, Special};

/// A sequence of `orthopolys.py`, as `named_poly` takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrthoKind {
    Jacobi,
    Gegenbauer,
    ChebyshevT,
    ChebyshevU,
    Hermite,
    HermiteProb,
    Legendre,
    Laguerre,
    /// `spherical_bessel_fn`, in `1/x`.
    SphericalBesselFn,
    /// The Appell sequences of `appellseqs.py`.
    Bernoulli,
    BernoulliC,
    Genocchi,
    Euler,
    Andre,
}

impl OrthoKind {
    pub fn from_name(name: &str) -> Option<OrthoKind> {
        use OrthoKind::*;
        Some(match name {
            "jacobi" => Jacobi,
            "gegenbauer" => Gegenbauer,
            "chebyshevt" => ChebyshevT,
            "chebyshevu" => ChebyshevU,
            "hermite" => Hermite,
            "hermite_prob" => HermiteProb,
            "legendre" => Legendre,
            "laguerre" => Laguerre,
            "spherical_bessel_fn" => SphericalBesselFn,
            "bernoulli" => Bernoulli,
            "bernoulli_c" => BernoulliC,
            "genocchi" => Genocchi,
            "euler" => Euler,
            "andre" => Andre,
            _ => return None,
        })
    }

    /// The name in `named_poly`'s error message.
    pub fn title(self) -> &'static str {
        use OrthoKind::*;
        match self {
            Jacobi => "Jacobi polynomial",
            Gegenbauer => "Gegenbauer polynomial",
            ChebyshevT => "Chebyshev polynomial of the first kind",
            ChebyshevU => "Chebyshev polynomial of the second kind",
            Hermite => "Hermite polynomial",
            HermiteProb => "probabilist's Hermite polynomial",
            Legendre => "Legendre polynomial",
            Laguerre => "Laguerre polynomial",
            SphericalBesselFn => "",
            Bernoulli => "Bernoulli polynomial",
            BernoulliC => "central Bernoulli polynomial",
            Genocchi => "Genocchi polynomial",
            Euler => "Euler polynomial",
            Andre => "Andre polynomial",
        }
    }

    /// The number of extra parameters.
    pub fn params(self) -> usize {
        match self {
            OrthoKind::Jacobi => 2,
            OrthoKind::Gegenbauer | OrthoKind::Laguerre => 1,
            _ => 0,
        }
    }
}

impl Context {
    /// `int(n)` of a number.
    pub fn o_int(&self, n: &Expr) -> Result<BigInt> {
        match n.node() {
            Node::Number(x) => Ok(x.exact_value().trunc().to_integer()),
            Node::Special(Special::Infinity) => Err(Error::Type("Cannot convert oo to int".into())),
            Node::Special(Special::NegativeInfinity) => {
                Err(Error::Type("Cannot convert -oo to int".into()))
            }
            Node::Special(Special::NaN) => Err(Error::Type("Cannot convert nan to int".into())),
            _ => Err(Error::Unsupported(format!(
                "int() of {} in an orthogonal polynomial",
                crate::display::to_str(n)
            ))),
        }
    }

    // -- named_poly -------------------------------------------------------------

    /// `named_poly(..., polys=False)`, supplied by the polynomial subsystem.
    pub fn named_poly_expr(
        &self,
        kind: OrthoKind,
        n: &Expr,
        x: Option<&Expr>,
        params: &[Expr],
    ) -> Result<Expr> {
        crate::ext::polys::polys().named_poly_expr(self, kind, n, x, params)
    }

    /// `bool(Lt(lhs, rhs))` and so on, with SymPy's `TypeError` for an
    /// undecided relational.
    pub fn relational_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool> {
        let r = self.relational(k, lhs, rhs)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::Type(format!(
                "cannot determine truth value of Relational: {}",
                crate::display::to_str(&r)
            ))),
        }
    }
}

//! The option handling of SymPy's `roots` over the raw roots: `filter`,
//! `predicate`, the rescaling and translation back, the zero roots,
//! `strict` and `multiple`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::RootsRaw;
use crate::Result;
use crate::assume::{Fact, ask};
use crate::error::Error;
use crate::expr::{Context, Expr};
use crate::number::Number;

/// `UnsolvableFactorError`'s message in `roots(..., strict=True)`.
pub const UNSOLVABLE_FACTOR: &str = "UnsolvableFactorError: \nStrict mode: some factors \
     cannot be solved in radicals, so a complete\nlist of solutions cannot be returned. Call \
     roots with strict=False to\nget solutions expressible in radicals (if there are any).";

/// The finished roots: `{root: multiplicity}` in SymPy's insertion order,
/// and the roots that SymPy holds as Python integer literals (the +/-1
/// heuristic, when no rescaling or translation applies).
#[derive(Clone, Debug, Default)]
pub struct Roots {
    pub roots: Vec<(Expr, usize)>,
    pub literal_integers: Vec<Expr>,
}

impl Roots {
    /// Whether SymPy holds the root `r` as a Python integer literal.
    pub fn is_literal(&self, r: &Expr) -> bool {
        self.literal_integers.contains(r)
    }
}

/// A `roots(..., predicate=p)` callback: called with each root and whether
/// SymPy holds it as a Python integer literal.
pub type RootPredicate<'a> = dyn FnMut(&Expr, bool) -> Result<bool> + 'a;

/// A `filter` query on a root.
type Query = fn(&Context, &Expr) -> bool;

/// SymPy's `filter` handlers: the attribute each reads (for the error a
/// Python integer literal raises) and the query.
fn filter_query(filter: &str) -> Option<(&'static str, Query)> {
    fn integer(_: &Context, r: &Expr) -> bool {
        matches!(r.as_number(), Some(Number::Integer(_)))
    }
    fn rational(_: &Context, r: &Expr) -> bool {
        matches!(
            r.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    }
    fn real(c: &Context, r: &Expr) -> bool {
        let (n, d) = c.as_numer_denom(r);
        ask(&n, Fact::Real) == Some(true) && ask(&d, Fact::Real) == Some(true)
    }
    fn imaginary(_: &Context, r: &Expr) -> bool {
        ask(r, Fact::Imaginary) == Some(true)
    }
    Some(match filter {
        "Z" => ("is_Integer", integer),
        "Q" => ("is_Rational", rational),
        "R" => ("as_numer_denom", real),
        "I" => ("is_imaginary", imaginary),
        _ => return None,
    })
}

/// A pending callback error raised while asking a fact.
fn pending() -> Result<()> {
    match crate::take_pending_error() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsOptionsContext {
    /// `roots(e, *gens, filter=filter, strict=strict)` with the default
    /// flags: `{root: multiplicity}` in SymPy's insertion order (empty
    /// when `e` is not a polynomial in `gens`).
    fn roots(
        &self,
        e: &Expr,
        gens: &[Expr],
        filter: Option<&str>,
        strict: bool,
    ) -> Result<Vec<(Expr, usize)>>;
    /// The rest of SymPy's `roots` after the raw roots: the `filter`
    /// (`None`, `"C"`, `"Z"`, `"Q"`, `"R"` or `"I"`), then `predicate`,
    /// the rescaling and translation back, the zero roots and the
    /// `strict` check.
    fn roots_finish(
        &self,
        raw: RootsRaw,
        filter: Option<&str>,
        predicate: Option<&mut RootPredicate<'_>>,
        strict: bool,
    ) -> Result<Roots>;
}

impl RootsOptionsContext for crate::Context {
    fn roots(
        &self,
        e: &Expr,
        gens: &[Expr],
        filter: Option<&str>,
        strict: bool,
    ) -> Result<Vec<(Expr, usize)>> {
        match self.roots_expr(e, gens, super::RootsOpts::default())? {
            Some(raw) => Ok(self.roots_finish(raw, filter, None, strict)?.roots),
            None => Ok(vec![]),
        }
    }
    fn roots_finish(
        &self,
        raw: RootsRaw,
        filter: Option<&str>,
        predicate: Option<&mut RootPredicate<'_>>,
        strict: bool,
    ) -> Result<Roots> {
        let RootsRaw {
            mut result,
            literal_integers,
            zeros,
            rescale,
            translate,
            degree,
        } = raw;
        let literal = |r: &Expr| literal_integers.contains(r);
        if let Some(f) = filter.filter(|f| *f != "C") {
            let Some((attr, query)) = filter_query(f) else {
                return Err(Error::InvalidArgument(format!("Invalid filter: {f}")));
            };
            let mut kept = Vec::with_capacity(result.len());
            for (r, k) in result {
                if literal(&r) {
                    return Err(Error::Attribute(format!(
                        "'int' object has no attribute '{attr}'"
                    )));
                }
                let keep = query(self, &r);
                pending()?;
                if keep {
                    kept.push((r, k));
                }
            }
            result = kept;
        }
        if let Some(p) = predicate {
            let mut kept = Vec::with_capacity(result.len());
            for (r, k) in result {
                if p(&r, literal(&r))? {
                    kept.push((r, k));
                }
            }
            result = kept;
        }
        let raw = RootsRaw {
            result,
            literal_integers,
            zeros,
            rescale,
            translate,
            degree,
        };
        let (roots, literal_integers) = self.roots_merge_tagged(raw);
        if strict && roots.iter().map(|(_, k)| *k).sum::<usize>() < degree.max(0) as usize {
            return Err(Error::Polynomial(UNSOLVABLE_FACTOR.into()));
        }
        Ok(Roots {
            roots,
            literal_integers,
        })
    }
}

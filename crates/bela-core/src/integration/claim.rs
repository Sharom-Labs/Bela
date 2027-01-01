//! `NonElementaryIntegral(f, x)`: the `Integral` with the claim that `f` has no
//! elementary antiderivative.
//!
//! The claim is about one integrand. Only [`Context::non_elementary_integral`]
//! makes it, and a change of the integral loses it: what `limits_new` builds is
//! an `Integral`. A new name for a symbol is no change.

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;

impl Context {
    /// `NonElementaryIntegral(function, *limits)`. Without a proof this is the
    /// claim of the caller.
    pub fn non_elementary_integral(&self, function: &Expr, limits: Vec<Expr>) -> Result<Expr> {
        let integral = self.limits_new_(Compound::Integral, function, limits, 1)?;
        Ok(self.with_claim(&integral))
    }

    /// The `Integral` `e` with the claim. Any other expression stays as it is.
    pub fn with_claim(&self, e: &Expr) -> Expr {
        match e.node() {
            Node::Compound(Compound::Integral, args) => self.intern(Node::Compound(
                Compound::NonElementaryIntegral,
                args.clone(),
            )),
            _ => e.clone(),
        }
    }

    /// `e` with the claim at each indefinite integral among its terms and their
    /// factors for which `holds(f, x)`. Nothing else in `e` is looked at: an
    /// integral in a case of a `Piecewise` is for special values, and a claim is
    /// for general ones.
    pub fn with_claims(&self, e: &Expr, holds: &mut impl FnMut(&Expr, &Expr) -> bool) -> Expr {
        match e.node() {
            Node::Compound(Compound::Integral, args) => match args.as_ref() {
                [f, limit]
                    if let [x] = limit.args()
                        && holds(f, x) =>
                {
                    self.with_claim(e)
                }
                _ => e.clone(),
            },
            // The same terms in the same order: the hashes stay.
            Node::Add(args) | Node::Mul(args) if !e.is_ordered() && !e.maybe_nc() => {
                let new: Vec<Expr> = args.iter().map(|a| self.with_claims(a, holds)).collect();
                if new.iter().zip(args).all(|(a, b)| a.ptr_eq(b)) {
                    return e.clone();
                }
                let args = new.into();
                self.intern(match e.node() {
                    Node::Add(_) => Node::Add(args),
                    _ => Node::Mul(args),
                })
            }
            _ => e.clone(),
        }
    }

    /// `kind(*args)` for a `kind` with limits that had the arguments `old`.
    pub(crate) fn limits_rebuild(
        &self,
        kind: Compound,
        old: &[Expr],
        args: Vec<Expr>,
    ) -> Result<Expr> {
        let holds = kind == Compound::NonElementaryIntegral && claim_holds(old, &args);
        let mut args = args.into_iter();
        let function = args.next().expect("the function of a node with limits");
        let e = self.limits_new_(kind, &function, args.collect(), 1)?;
        Ok(if holds { self.with_claim(&e) } else { e })
    }
}

/// Whether what is claimed of an integral with the arguments `old` holds for
/// one with the arguments `new`: they are the same, or differ in the name of
/// one symbol.
pub(crate) fn claim_holds(old: &[Expr], new: &[Expr]) -> bool {
    if old == new {
        return true;
    }
    let Some(c) = old.first().map(Expr::context) else {
        return false;
    };
    let symbols = |args: &[Expr]| {
        let mut all = crate::hash::ExprSet::default();
        for a in args {
            all.extend(c.free_symbols(a));
        }
        all
    };
    let (before, after) = (symbols(old), symbols(new));
    let mut gone = before.difference(&after);
    let mut added = after.difference(&before);
    let (Some(from), Some(to), None, None) = (gone.next(), added.next(), gone.next(), added.next())
    else {
        return false;
    };
    let same_facts = match (from.node(), to.node()) {
        (Node::Symbol(a), Node::Symbol(b)) => a.assumptions() == b.assumptions(),
        _ => false,
    };
    let map: ExprMap<Expr> = [(from.clone(), to.clone())].into_iter().collect();
    same_facts && matches!(crate::subs::xreplace(old, &map), Ok(renamed) if renamed == new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assume::Fact;

    fn is_claim(e: &Expr) -> bool {
        matches!(e.node(), Node::Compound(Compound::NonElementaryIntegral, _))
    }

    #[test]
    fn a_claim_survives_only_a_new_name() {
        let c = Context::new();
        let [x, a, b] = ["x", "a", "b"].map(|s| c.symbol(s));
        let f = (&a * &x.powi(2)).exp();
        let claim = c
            .non_elementary_integral(&f, vec![c.tuple_(vec![x.clone()])])
            .unwrap();
        assert!(is_claim(&claim));
        assert!(is_claim(&c.subs(&claim, &a, &b).unwrap()));
        assert!(is_claim(&c.subs(&claim, &x, &b).unwrap()));
        let positive = c.symbol_with("p", &[(Fact::Positive, true)]).unwrap();
        for value in [c.zero(), c.int(2), x.clone(), b.powi(2), positive] {
            let changed = c.subs(&claim, &a, &value).unwrap();
            assert!(!is_claim(&changed), "{changed}");
        }
        let replaced = c.xreplace_one(&claim, &[(a.clone(), c.zero())].into_iter().collect());
        assert!(!is_claim(&replaced));
        let raw = c.rebuild_raw(claim.node(), vec![x.clone(), claim.args()[1].clone()]);
        assert!(!is_claim(&raw));
    }

    #[test]
    fn a_claim_changes_no_comparison() {
        let c = Context::new();
        let x = c.symbol("x");
        let f = x.powi(2).exp();
        // In both orders of their construction.
        for swapped in [false, true] {
            let f = if swapped { f.powi(2) } else { f.clone() };
            let plain = || c.integral_indef(&f, &x).unwrap();
            let claim = || {
                c.non_elementary_integral(&f, vec![c.tuple_(vec![x.clone()])])
                    .unwrap()
            };
            let (one, other) = if swapped {
                let claim = claim();
                (plain(), claim)
            } else {
                let plain = plain();
                (plain, claim())
            };
            assert!(!is_claim(&one) && is_claim(&other));
            assert_eq!(one, other);
            assert_eq!(&x + &one, &x + &other);
            assert!(c.sub_(&one, &other).is_zero());
            assert_eq!(
                [&one]
                    .into_iter()
                    .collect::<std::collections::HashSet<_>>()
                    .get(&other),
                Some(&&one)
            );
        }
    }
}

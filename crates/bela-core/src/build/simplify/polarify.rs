//! `polarify(eq, subs, lift)` (`sympy/functions/elementary/complexes.py`):
//! the numbers of `eq` as polar numbers, its symbols as polar dummies.

use super::polar::is_polar;
use crate::assume::{Fact, is_number};
use crate::build::logic::is_expr;
use crate::expr::{Compound, Context, Expr, Node, Special};

impl Context {
    /// `_polarify(eq, lift, pause)`.
    fn polarify_rec(&self, eq: &Expr, lift: bool, pause: bool) -> crate::Result<Expr> {
        if is_expr(eq) && is_polar(eq) {
            return Ok(eq.clone());
        }
        if is_expr(eq) && is_number(eq) && !pause {
            return Ok(self.polar_lift_(eq));
        }
        let rec = |a: &Expr, lift: bool, pause: bool| self.polarify_rec(a, lift, pause);
        match eq.node() {
            Node::Symbol(_) if !pause && lift => Ok(self.polar_lift_(eq)),
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => Ok(eq.clone()),
            Node::Add(a) => {
                let args = a
                    .iter()
                    .map(|t| rec(t, lift, true))
                    .collect::<crate::Result<_>>()?;
                let r = self.rebuild(eq.node(), args)?;
                Ok(if lift { self.polar_lift_(&r) } else { r })
            }
            Node::Pow([b, x]) if matches!(b.node(), Node::Special(Special::E)) => {
                Ok(self.pow_(b, &rec(x, lift, false)?))
            }
            Node::Func(..) | Node::Apply(..) => {
                let args = eq
                    .args()
                    .iter()
                    .map(|t| rec(t, lift, false))
                    .collect::<crate::Result<_>>()?;
                self.rebuild(eq.node(), args)
            }
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, a) => {
                // Don't lift the integration variable.
                let mut args = vec![rec(&a[0], lift, pause)?];
                for limit in &a[1..] {
                    let l = limit.args();
                    let mut new = vec![rec(&l[0], false, pause)?];
                    for b in &l[1..] {
                        new.push(rec(b, lift, pause)?);
                    }
                    args.push(self.rebuild(limit.node(), new)?);
                }
                self.rebuild(eq.node(), args)
            }
            _ if eq.args().is_empty() => Ok(eq.clone()),
            _ => {
                let args = eq
                    .args()
                    .iter()
                    .map(|t| {
                        if is_expr(t) {
                            rec(t, lift, pause)
                        } else {
                            Ok(t.clone())
                        }
                    })
                    .collect::<crate::Result<_>>()?;
                self.rebuild(eq.node(), args)
            }
        }
    }

    /// `polarify(eq, subs=False, lift)`.
    pub fn polarify(&self, eq: &Expr, lift: bool) -> crate::Result<Expr> {
        self.check(eq)?;
        self.polarify_rec(eq, lift, false)
    }

    /// `polarify(eq, subs=True)`: the polarified `eq` with its free
    /// symbols replaced by polar dummies, and the pairs (dummy, symbol)
    /// that undo that.
    pub fn polarify_subs(&self, eq: &Expr) -> crate::Result<(Expr, Vec<(Expr, Expr)>)> {
        let eq = self.polarify(eq, false)?;
        let mut reps = vec![];
        for s in self.free_symbols_sorted(&eq) {
            let Node::Symbol(sym) = s.node() else {
                continue;
            };
            let d = self.dummy(Some(sym.name()), &[(Fact::Polar, true)], None)?;
            reps.push((s, d));
        }
        let eq = self.subs_dict(&eq, &reps)?;
        Ok((eq, reps.into_iter().map(|(s, d)| (d, s)).collect()))
    }
}

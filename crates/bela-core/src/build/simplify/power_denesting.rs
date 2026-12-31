use crate::Number;
use crate::build::expr_series_support::*;
use crate::traverse::post_order;
use crate::{Context, Expr, Func, Node, Result};

impl Context {
    /// `powdenest(e, force=True)`.
    pub fn powdenest_f(&self, eq: &Expr) -> Result<Expr> {
        self.powdenest_force_polar(eq, false)
    }

    /// `powdenest(e, force=True, polar=polar)`.
    pub fn powdenest_force_polar(&self, eq: &Expr, polar: bool) -> Result<Expr> {
        // Denest powers of powers whose base is (or may be) positive.
        let mut reps: Vec<(Expr, Expr)> = vec![];
        for p in post_order(std::slice::from_ref(eq)) {
            if !is_pow(&p) {
                continue;
            }
            let (pb, pe) = self.as_base_exp_strict(&p);
            if is_pow(&pb) {
                let (ok, dp) = self.denest_force(&pb, &pe)?;
                if ok != Some(false) && !reps.iter().any(|(k, _)| *k == p) {
                    reps.push((p.clone(), dp));
                }
            }
        }
        let mut eq = eq.clone();
        if !reps.is_empty() {
            eq = self.subs_list(&eq, &reps)?;
        }
        let (peq, back) = self.posify(&eq)?;
        let r = if polar {
            self.powdenest_polar(&peq)?
        } else {
            self.powdenest(&peq)
        };
        let map: crate::hash::ExprMap<Expr> = back.into_iter().collect();
        Ok(self.xreplace_one(&r, &map))
    }

    /// `_denest(b, e)` of `powdenest(force=True)`.
    fn denest_force(&self, b: &Expr, e: &Expr) -> Result<(Option<bool>, Expr)> {
        if !is_pow(b) {
            return Ok((positive(b), self.raw_pow(b, e)));
        }
        let (bb, be) = self.as_base_exp_strict(b);
        self.denest_force(&bb, &self.mul_r(vec![be, e.clone()])?)
    }

    /// `e.subs([(old, new), ...])`, in order.
    pub fn subs_list(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut r = e.clone();
        for (o, n) in pairs {
            if o != n {
                r = self.subs1(&r, o, n)?;
            }
        }
        Ok(r)
    }

    /// `posify(eq)`.
    pub fn posify_pub(&self, eq: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)> {
        self.check(eq)?;
        self.posify(eq)
    }

    /// `posify(eq)`: symbols of unknown sign replaced by positive dummies,
    /// and the map back.
    pub fn posify(&self, eq: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)> {
        let mut reps: Vec<(Expr, Expr)> = vec![];
        for s in self.free_symbols_sorted(eq) {
            if positive(&s).is_none() {
                let mut given: Vec<(crate::assume::Fact, bool)> =
                    vec![(crate::assume::Fact::Positive, true)];
                // `Dummy(s.name, positive=True, **s.assumptions0)`
                if let Node::Symbol(sym) = s.node() {
                    for (f, v) in sym.assumptions() {
                        if !given.iter().any(|(g, _)| g == f) {
                            given.push((*f, *v));
                        }
                    }
                }
                let d = self
                    .dummy(
                        Some(match s.node() {
                            Node::Symbol(sym) => sym.name(),
                            _ => "x",
                        }),
                        &given,
                        None,
                    )
                    .or_else(|_| {
                        self.dummy(None, &[(crate::assume::Fact::Positive, true)], None)
                    })?;
                reps.push((s, d));
            }
        }
        // posify uses Basic.subs, whose Pow hook invokes reflected interval
        // powers. xreplace reconstructs a plain Pow and bypasses that dispatch.
        let r = self.subs_map(eq, &reps)?;
        Ok((r, reps.into_iter().map(|(s, d)| (d, s)).collect()))
    }

    /// `b.replace(log(c*x**ex), log(c) + ex*logx)` for Wilds `c`, `ex`
    /// excluding `x`.
    pub fn replace_log_cx(&self, b: &Expr, x: &Expr, logx: &Expr) -> Result<Expr> {
        let c = self.wild("c", &[], vec![x.clone()], vec![])?;
        let ew = self.wild("ex", &[], vec![x.clone()], vec![])?;
        let pat = self.func_r(
            Func::Log,
            vec![self.mul_r(vec![c.clone(), self.pow_r(x, &ew)?])?],
        )?;
        let val = self.add_r(vec![
            self.log_(&c)?,
            self.mul_r(vec![ew.clone(), logx.clone()])?,
        ])?;
        let exact = self.replace_exact_default(&pat);
        Ok(self.replace_pattern(b, &pat, &val, Some(exact), false)?.0)
    }

    /// `g.replace(lambda x: x.is_Float, lambda x: Rational(x))`.
    pub fn floats_to_rationals(&self, g: &Expr) -> Result<Expr> {
        self.replace_walk(g, false, &mut |e: &Expr| {
            Ok(match e.as_number() {
                // One without an exact value stays a Float.
                Some(Number::Float(f)) => f
                    .to_big_rational()
                    .map(|r| self.number(Number::from_big_rational(r))),
                _ => None,
            })
        })
    }
}

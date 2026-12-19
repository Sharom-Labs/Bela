use super::*;

impl Context {
    // -- relational methods ---------------------------------------------------

    /// `a < b` (and the other operators) as Python evaluates it: the special
    /// methods of `floor`, `ceiling` and `frac` when `a` is one, else the
    /// evaluated relational.
    fn rel_op(&self, k: Compound, a: &Expr, b: &Expr) -> Result<Expr> {
        if matches!(
            a.node(),
            Node::Func(Func::Floor | Func::Ceiling | Func::Frac, _)
        ) {
            return Ok(self.round_compare(k, a, b)?.0);
        }
        self.relational(k, a, b)
    }

    /// `e.__lt__(other)` (and `__le__`, `__gt__`, `__ge__`) for a `floor`,
    /// `ceiling` or `frac` expression `e`. The flag is set when SymPy returns
    /// a Python bool rather than `S.true` or `S.false` (`frac` does that).
    pub fn round_compare(&self, k: Compound, e: &Expr, other: &Expr) -> Result<(Expr, bool)> {
        use Compound::{
            GreaterThan as Ge, LessThan as Le, StrictGreaterThan as Gt, StrictLessThan as Lt,
        };
        self.check_all([e, other])?;
        let Node::Func(f, args) = e.node() else {
            return Err(Error::InvalidArgument(format!(
                "{e} is not floor, ceiling or frac"
            )));
        };
        let raw = || Ok((self.rel_raw_pub(k, e, other), false));
        let tr = (self.boolean(true), false);
        let fa = (self.boolean(false), false);
        let x = &args[0];
        let fo = facts(other);
        let one = self.one();
        match f {
            Func::Floor | Func::Ceiling => {
                let floor = *f == Func::Floor;
                if facts(x).real() == Some(true) {
                    let numeric = is_number(other) && fo.real() == Some(true);
                    let int = fo.integer() == Some(true);
                    if int || numeric {
                        let r = match (floor, k, int) {
                            (true, Le, true) => {
                                self.rel_op(Lt, x, &self.add_(vec![other.clone(), one]))?
                            }
                            (true, Ge, true) => self.rel_op(Ge, x, other)?,
                            (true, Gt, true) => {
                                self.rel_op(Ge, x, &self.add_(vec![other.clone(), one]))?
                            }
                            (true, Lt, true) => self.rel_op(Lt, x, other)?,
                            (true, Le | Lt, false) => {
                                self.rel_op(Lt, x, &self.round_(true, other.clone()))?
                            }
                            (true, _, false) => {
                                self.rel_op(Ge, x, &self.round_(true, other.clone()))?
                            }
                            (false, Lt, true) => self.rel_op(Le, x, &self.sub_(other, &one))?,
                            (false, Gt, true) => self.rel_op(Gt, x, other)?,
                            (false, Ge, true) => self.rel_op(Gt, x, &self.sub_(other, &one))?,
                            (false, Le, true) => self.rel_op(Le, x, other)?,
                            (false, Lt | Le, false) => {
                                self.rel_op(Le, x, &self.round_(false, other.clone()))?
                            }
                            (false, _, false) => {
                                self.rel_op(Gt, x, &self.round_(false, other.clone()))?
                            }
                            _ => unreachable!("inequalities only"),
                        };
                        return Ok((r, false));
                    }
                }
                let same_real = x == other && fo.real() == Some(true);
                let nonint = fo.noninteger() == Some(true);
                let finite = facts(e).finite() == Some(true);
                // (floor, ceiling) results when x == other is real
                let same = match (floor, k) {
                    (true, Le) | (false, Ge) => Some(true),
                    (true, Gt) | (false, Lt) => Some(false),
                    (true, Ge) | (false, Le) if nonint => Some(false),
                    (true, Lt) | (false, Gt) if nonint => Some(true),
                    _ => None,
                };
                if same_real {
                    if let Some(v) = same {
                        return Ok((self.boolean(v), false));
                    }
                }
                let inf = match k {
                    Le | Lt => is_special(other, Special::Infinity),
                    _ => is_special(other, Special::NegativeInfinity),
                };
                if inf && finite {
                    return Ok(tr);
                }
                raw()
            }
            Func::Frac => {
                if facts(e).extended_real() != Some(true) {
                    return raw();
                }
                match k {
                    Ge => {
                        if fo.extended_nonpositive() == Some(true) {
                            return Ok(tr);
                        }
                        if let Some(res) = self.value_one_or_more(other)? {
                            return Ok((self.boolean(!res), true));
                        }
                    }
                    Gt => {
                        if let Some(res) = self.value_one_or_more(other)? {
                            return Ok((self.boolean(!res), true));
                        }
                        if fo.extended_negative() == Some(true) {
                            return Ok(tr);
                        }
                    }
                    Le => {
                        if fo.extended_negative() == Some(true) {
                            return Ok(fa);
                        }
                        if self.value_one_or_more(other)?.is_some() {
                            return Ok(tr);
                        }
                    }
                    Lt => {
                        if fo.extended_nonpositive() == Some(true) {
                            return Ok(fa);
                        }
                        if self.value_one_or_more(other)?.is_some() {
                            return Ok(tr);
                        }
                    }
                    _ => {}
                }
                raw()
            }
            _ => Err(Error::InvalidArgument(format!(
                "{e} is not floor, ceiling or frac"
            ))),
        }
    }

    /// `frac._value_one_or_more(other)`: `Some(true)` when `other >= 1` is
    /// known, else `None`.
    fn value_one_or_more(&self, other: &Expr) -> Result<Option<bool>> {
        let fo = facts(other);
        if fo.extended_real() == Some(true) {
            if is_number(other) {
                let res = self.rel_op(Compound::GreaterThan, other, &self.one())?;
                if res == self.boolean(true) {
                    return Ok(Some(true));
                }
            }
            if fo.integer() == Some(true) && fo.positive() == Some(true) {
                return Ok(Some(true));
            }
        }
        Ok(None)
    }

    /// The `_eval_is_eq` dispatch for `floor`, `ceiling` and `frac` on the
    /// left: compare their rewrites.
    pub(crate) fn round_is_eq(&self, lhs: &Expr, rhs: &Expr) -> Option<Option<bool>> {
        let Node::Func(f, _) = lhs.node() else {
            return None;
        };
        let or = |a: Option<bool>, b: &dyn Fn() -> Option<bool>| {
            if a == Some(true) { a } else { b() }
        };
        Some(match f {
            Func::Floor => or(
                self.is_eq(&self.rewrite_round(lhs, Func::Ceiling, true, &[]), rhs),
                &|| self.is_eq(&self.rewrite_round(lhs, Func::Frac, true, &[]), rhs),
            ),
            Func::Ceiling => or(
                self.is_eq(&self.rewrite_round(lhs, Func::Floor, true, &[]), rhs),
                &|| self.is_eq(&self.rewrite_round(lhs, Func::Frac, true, &[]), rhs),
            ),
            Func::Frac => {
                if self.rewrite_round(lhs, Func::Floor, true, &[]) == *rhs
                    || self.rewrite_round(lhs, Func::Ceiling, true, &[]) == *rhs
                {
                    return Some(Some(true));
                }
                if facts(rhs).extended_negative() == Some(true) {
                    return Some(Some(false));
                }
                if self.value_one_or_more(rhs).ok().flatten().is_some() {
                    return Some(Some(false));
                }
                None
            }
            _ => return None,
        })
    }
}

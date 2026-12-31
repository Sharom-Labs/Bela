use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesAbsoluteContext {
    /// `reduce_abs_inequality(expr, rel, gv)`.
    fn reduce_abs_inequality(&self, expr: &Expr, rel: &str, gv: &Expr) -> Result<Expr>;
    /// `reduce_abs_inequalities(exprs, gv)`.
    fn reduce_abs_inequalities(&self, exprs: &[(Expr, String)], gv: &Expr) -> Result<Expr>;
}

impl InequalitiesAbsoluteContext for crate::Context {
    fn reduce_abs_inequality(&self, expr: &Expr, rel: &str, gv: &Expr) -> Result<Expr> {
        crate::install();
        if facts(gv).extended_real() == Some(false) {
            return Err(Error::Type(filldedent(
                "Cannot solve inequalities with absolute values containing non-real variables.",
            )));
        }
        let mut inequalities = vec![];
        for (e, conds) in self.abs_scan(expr, gv)? {
            let r = match rel {
                "<" => self.relational_op(&self.neg(&e)?, &self.zero(), ">")?,
                "<=" => self.relational_op(&self.neg(&e)?, &self.zero(), ">=")?,
                _ => self.relational_op(&e, &self.zero(), rel)?,
            };
            let mut row = vec![RatItem::Expr(r)];
            row.extend(conds.into_iter().map(RatItem::Expr));
            inequalities.push(row);
        }
        // Each piece has its Abs replaced by +-q, which can cancel a pole of
        // the original expression (Abs(x)/x becomes +-1); keep the poles out.
        let (_, den) = self.as_numer_denom(expr);
        let poles = if self.free_symbols(&den).contains(gv) {
            Some(self.solveset_real(&den, gv)?).filter(|p| set_kind(p) == Some(Compound::FiniteSet))
        } else {
            None
        };
        let Some(poles) = poles else {
            return self.reduce_rational_inequalities(&inequalities, gv, true);
        };
        let rv = self.reduce_rational_inequalities(&inequalities, gv, false)?;
        let rv = self.set_complement(&rv, &poles, true)?;
        self.set_as_relational(&rv, gv)
    }
    fn reduce_abs_inequalities(&self, exprs: &[(Expr, String)], gv: &Expr) -> Result<Expr> {
        crate::install();
        let mut out = vec![];
        for (e, r) in exprs {
            out.push(self.reduce_abs_inequality(e, r, gv)?);
        }
        self.and_or(true, out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InequalitiesAbsoluteContextInternal {
    /// `_bottom_up_scan(expr)` of `reduce_abs_inequality`.
    fn abs_scan(&self, e: &Expr, gv: &Expr) -> Result<Vec<(Expr, Vec<Expr>)>>;
}

impl InequalitiesAbsoluteContextInternal for crate::Context {
    fn abs_scan(&self, e: &Expr, gv: &Expr) -> Result<Vec<(Expr, Vec<Expr>)>> {
        let is_exp = |e: &Expr| matches!(e.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)));
        match e.node() {
            Node::Add(_) | Node::Mul(_) => {
                let add = matches!(e.node(), Node::Add(_));
                let mut exprs: Vec<(Expr, Vec<Expr>)> = vec![];
                for arg in sympy_args(e) {
                    let sub = self.abs_scan(&arg, gv)?;
                    if exprs.is_empty() {
                        exprs = sub;
                    } else {
                        let mut out = vec![];
                        for (a, ca) in &exprs {
                            for (b, cb) in &sub {
                                let v = if add {
                                    self.add([a.clone(), b.clone()])?
                                } else {
                                    self.mul([a.clone(), b.clone()])?
                                };
                                let mut c = ca.clone();
                                c.extend(cb.iter().cloned());
                                out.push((v, c));
                            }
                        }
                        exprs = out;
                    }
                }
                Ok(exprs)
            }
            // (`sqrt(2)` is only a number.)
            Node::Pow([b, n]) if !is_exp(e) && has(e, gv) => {
                if !matches!(n.as_number(), Some(crate::number::Number::Integer(_))) {
                    return Err(Error::InvalidArgument(
                        "Only Integer Powers are allowed on Abs.".into(),
                    ));
                }
                let mut out = vec![];
                for (x, c) in self.abs_scan(b, gv)? {
                    out.push((self.pow(&x, n)?, c));
                }
                Ok(out)
            }
            Node::Func(Func::Abs, a) => {
                let mut out = vec![];
                for (x, c) in self.abs_scan(&a[0], gv)? {
                    let mut c1 = c.clone();
                    c1.push(self.relational(Compound::GreaterThan, &x, &self.zero())?);
                    out.push((x.clone(), c1));
                    let mut c2 = c;
                    c2.push(self.relational(Compound::StrictLessThan, &x, &self.zero())?);
                    out.push((self.neg(&x)?, c2));
                }
                Ok(out)
            }
            _ => Ok(vec![(e.clone(), vec![])]),
        }
    }
}

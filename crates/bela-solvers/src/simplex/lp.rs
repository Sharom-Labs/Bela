//! `lpmin`/`lpmax` (`_lp`): the problem from an objective and relational
//! constraints (`_rel_as_nonpos`, `_lp_matrices`), solved by `_simplex`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{LpValue, Mat, infeasible};
use crate::error::{Error, Result};
use crate::error_text::filldedent;
use crate::expr::{Compound, Expr, Node, Special};
use crate::hash::ExprMap;

/// `_rel_as_nonpos`'s result: the nonpositive expressions, the change of
/// variables and the auxiliary symbols.
type NonPos = (Vec<Expr>, Vec<(Expr, Expr)>, Vec<Expr>);

fn has_inf(e: &Expr) -> bool {
    crate::util::has_where(e, |s| {
        matches!(
            s.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    })
}

fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplexLpContext {
    /// `_lp(min_max, f, constr)`: the optimum and the values of the
    /// symbols (`min_max` naming `min` or `max`).
    fn lp(&self, min_max: &str, f: &Expr, constr: &[Expr]) -> Result<(Expr, Vec<(Expr, LpValue)>)>;
}

impl SimplexLpContext for crate::Context {
    fn lp(&self, min_max: &str, f: &Expr, constr: &[Expr]) -> Result<(Expr, Vec<(Expr, LpValue)>)> {
        // `_lp_matrices`
        let mut np: Vec<Expr> = constr.to_vec();
        let mut syms: Vec<Expr> = vec![];
        for e in std::iter::once(f).chain(constr) {
            for s in self.free_symbols(e) {
                if !syms.contains(&s) {
                    syms.push(s);
                }
            }
        }
        crate::order::ordered(&mut syms);
        let n0 = np.len();
        for i in 0..n0 {
            if let Node::Compound(Compound::Equality, a) = np[i].node() {
                let d = self.sub(&a[0], &a[1])?;
                np[i] = self.relational(Compound::LessThan, &d, &self.zero())?;
                let lhs = match np[i].node() {
                    Node::Compound(Compound::LessThan, a) => a[0].clone(),
                    _ => {
                        return Err(Error::Attribute(format!(
                            "'{}' object has no attribute 'lhs'",
                            crate::order::class_name(&np[i])
                        )));
                    }
                };
                np.push(self.relational(Compound::LessThan, &self.neg_(&lhs), &self.zero())?);
            }
        }
        let Some((np, r, aux)) = self.rel_as_nonpos(&np, &syms)? else {
            return Err(infeasible("\nInconsistent/False constraint"));
        };
        let rmap: ExprMap<Expr> = r.iter().cloned().collect();
        let f = self.xreplace_one(f, &rmap);
        let np: Vec<Expr> = np.iter().map(|e| self.xreplace_one(e, &rmap)).collect();
        let mut xx = syms.clone();
        xx.extend(aux.iter().cloned());
        let (a, b) = self.lp_linear_matrix(&np, &xx)?;
        let (c, d) = self.lp_linear_matrix(std::slice::from_ref(&f), &xx)?;
        let (c, d) = (c.into_iter().next().unwrap(), d.into_iter().next().unwrap());
        let (o, p) = if min_max.contains("max") {
            let nc: Vec<Expr> = c.iter().map(|e| self.neg_(e)).collect();
            let (o, p, _) = self.simplex(&a, &b, &nc, &self.neg_(&d), false)?;
            (self.neg_(&o), p)
        } else if min_max.contains("min") {
            let (o, p, _) = self.simplex(&a, &b, &c, &d, false)?;
            (o, p)
        } else {
            return Err(Error::InvalidArgument("expecting min or max".into()));
        };
        let mut pd: Vec<(Expr, LpValue)> = xx.into_iter().zip(p).collect();
        if !r.is_empty() {
            let pmap: ExprMap<Expr> = pd.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            for (k, v) in &r {
                let v = self.xreplace_one(v, &pmap);
                match pd.iter_mut().find(|(s, _)| s == k) {
                    Some(e) => e.1 = v,
                    None => pd.push((k.clone(), v)),
                }
            }
            let mut keys: Vec<Expr> = pd.iter().map(|(k, _)| k.clone()).collect();
            crate::order::ordered(&mut keys);
            pd = keys
                .into_iter()
                .filter(|k| !aux.contains(k))
                .map(|k| {
                    let v = pd.iter().find(|(s, _)| *s == k).unwrap().1.clone();
                    (k, v)
                })
                .collect();
        }
        Ok((o, pd))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplexLpContextInternal {
    /// `linear_eq_to_matrix(eqs, syms)`: the coefficient rows and the
    /// right-hand sides.
    fn lp_linear_matrix(&self, eqs: &[Expr], syms: &[Expr]) -> Result<(Mat, Vec<Expr>)>;
    /// `_rel_as_nonpos(constr, syms)`: `Ok(None)` for no solution,
    /// `Err` for SymPy's `False` (which `_lp_matrices` fails to unpack).
    fn rel_as_nonpos(&self, constr: &[Expr], syms: &[Expr]) -> Result<Option<NonPos>>;
}

impl SimplexLpContextInternal for crate::Context {
    fn lp_linear_matrix(&self, eqs: &[Expr], syms: &[Expr]) -> Result<(Mat, Vec<Expr>)> {
        let dicts = self.linear_eq_to_dict(eqs, syms)?;
        let mut a = vec![];
        let mut b = vec![];
        for (c, terms) in dicts {
            let mut row = vec![self.zero(); syms.len()];
            for (s, v) in terms {
                let i = syms.iter().position(|x| *x == s).expect("a symbol");
                row[i] = v;
            }
            a.push(row);
            b.push(self.neg_(&c));
        }
        Ok((a, b))
    }
    fn rel_as_nonpos(&self, constr: &[Expr], syms: &[Expr]) -> Result<Option<NonPos>> {
        let mut r: Vec<(Expr, Expr)> = vec![];
        let mut np: Vec<Expr> = vec![];
        let mut aux: Vec<Expr> = vec![];
        let mut next_z = 0;
        let mut ui = || -> Result<Expr> {
            next_z += 1;
            self.dummy(Some(&format!("z{next_z}")), &[], None)
        };
        let mut univariate: Vec<(Expr, Expr)> = vec![];
        let mut unbound: Vec<Expr> = vec![];
        for i in constr {
            if is_true(i) {
                continue;
            }
            if is_false(i) {
                return Ok(None);
            }
            if has_inf(i) {
                return Err(Error::InvalidArgument(
                    "only finite bounds are permitted".into(),
                ));
            }
            let (lts, gts) = match i.node() {
                Node::Compound(Compound::LessThan, a) => (&a[0], &a[1]),
                Node::Compound(Compound::GreaterThan, a) => (&a[1], &a[0]),
                _ => {
                    return Err(Error::Type(filldedent(&format!(
                        "only equalities like Eq(x, y) or non-strict inequalities like x >= y are allowed in lp, not {}",
                        crate::display::to_str(i)
                    ))));
                }
            };
            let e = self.sub(lts, gts)?;
            let freei = self.free_symbols(&e);
            let extra: Vec<&Expr> = freei.iter().filter(|s| !syms.contains(s)).collect();
            if !extra.is_empty() {
                let names: Vec<String> = extra.iter().map(|s| crate::display::to_str(s)).collect();
                return Err(Error::InvalidArgument(format!(
                    "unexpected symbol(s) in constraint: {{{}}}",
                    names.join(", ")
                )));
            }
            if freei.len() > 1 {
                np.push(e);
            } else if let Some(x) = freei.iter().next() {
                let le = self.intern(Node::Compound(
                    Compound::LessThan,
                    vec![e.clone(), self.zero()].into(),
                ));
                let ivl = self.as_set(&le)?;
                match univariate.iter_mut().find(|(s, _)| s == x) {
                    Some((_, v)) => *v = self.set_intersection(vec![v.clone(), ivl], true)?,
                    None => univariate.push((x.clone(), ivl)),
                }
            } else if !e.is_zero() {
                return Err(Error::Type("cannot unpack non-iterable bool object".into()));
            }
        }
        for x in syms {
            let Some((_, i)) = univariate.iter().find(|(s, _)| s == x) else {
                unbound.push(x.clone());
                continue;
            };
            if matches!(i.node(), Node::Compound(Compound::EmptySet, _)) {
                return Ok(None);
            }
            let (a, b) = (self.set_inf(i)?, self.set_sup(i)?);
            let infinite = |v: &Expr| {
                matches!(
                    v.node(),
                    Node::Special(
                        Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
                    )
                )
            };
            if infinite(&a) {
                let u = ui()?;
                r.push((x.clone(), self.sub(&b, &u)?));
                aux.push(u);
            } else if infinite(&b) {
                if !a.is_zero() {
                    let u = ui()?;
                    r.push((x.clone(), self.add([a.clone(), u.clone()])?));
                    aux.push(u);
                }
            } else {
                let u = ui()?;
                aux.push(u.clone());
                r.push((x.clone(), self.add([u.clone(), a.clone()])?));
                np.push(self.sub(&u, &self.sub(&b, &a)?)?);
            }
        }
        for x in unbound {
            let u = ui()?;
            r.push((x.clone(), self.sub(&u, &x)?));
            aux.push(u);
        }
        Ok(Some((np, r, aux)))
    }
}

//! The set-based parts of `sympy/functions/elementary/piecewise.py`:
//! `Piecewise._intervals`, `Piecewise.as_expr_set_pairs`,
//! `piecewise_exclusive` and the univariate branch of
//! `piecewise_simplify_arguments`; and `simplify_univariate` from
//! `sympy/logic/boolalg.py`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::piecewise::pair;
use crate::error::{Error, Result};
use crate::error_text::filldedent;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::order::{ordered, sympy_args};
use crate::per_node::PerNode;
use crate::settings::SimplifyOpts;
use crate::traverse::{has, post_order};

fn kind(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) => Some(*k),
        _ => None,
    }
}

fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

fn is_rel(e: &Expr) -> bool {
    kind(e).is_some_and(|k| k.is_relational())
}

/// A relational's `(lts, gts)`: its lesser and greater sides.
fn lts_gts(e: &Expr) -> Option<(Expr, Expr)> {
    let a = e.args();
    match kind(e)? {
        Compound::StrictLessThan | Compound::LessThan => Some((a[0].clone(), a[1].clone())),
        Compound::StrictGreaterThan | Compound::GreaterThan => Some((a[1].clone(), a[0].clone())),
        _ => None,
    }
}

/// An interval of `_intervals`: `(a, b, expr, index)`.
pub(crate) type Abei = (Expr, Expr, Expr, usize);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PwintervalsContext {
    /// `Piecewise(*pairs)._intervals(sym, err_on_Eq)`: `None` for SymPy's
    /// `(False, message)`.
    fn piecewise_intervals(
        &self,
        pairs: &[(Expr, Expr)],
        sym: &Expr,
        err_on_eq: bool,
    ) -> Result<Option<Vec<Abei>>>;
    /// `_intervals` with SymPy's message on failure (`None` for SymPy's
    /// `False`).
    fn piecewise_intervals_msg(
        &self,
        pairs: &[(Expr, Expr)],
        sym: &Expr,
        err_on_eq: bool,
    ) -> Result<std::result::Result<Vec<Abei>, Option<String>>>;
    /// `simplify_univariate(expr)`.
    fn simplify_univariate_run(&self, expr: &Expr) -> Result<Expr>;
    /// The univariate branch of `piecewise_simplify_arguments`: the new
    /// pairs, or `None` when `_intervals` fails.
    fn pw_simplify_intervals(
        &self,
        pairs: &[(Expr, Expr)],
        x: &Expr,
    ) -> Result<Option<Vec<(Expr, Expr)>>>;
    /// `Piecewise.as_expr_set_pairs(domain)`.
    fn piecewise_as_expr_set_pairs(
        &self,
        pw: &Expr,
        domain: Option<&Expr>,
    ) -> Result<Vec<(Expr, Expr)>>;
    /// `piecewise_exclusive(expr, skip_nan=skip_nan, deep=deep)`.
    fn piecewise_exclusive(&self, e: &Expr, skip_nan: bool, deep: bool) -> Result<Expr>;
}

impl PwintervalsContext for crate::Context {
    fn piecewise_intervals(
        &self,
        pairs: &[(Expr, Expr)],
        sym: &Expr,
        err_on_eq: bool,
    ) -> Result<Option<Vec<Abei>>> {
        Ok(self.piecewise_intervals_msg(pairs, sym, err_on_eq)?.ok())
    }
    fn piecewise_intervals_msg(
        &self,
        pairs: &[(Expr, Expr)],
        sym: &Expr,
        err_on_eq: bool,
    ) -> Result<std::result::Result<Vec<Abei>, Option<String>>> {
        let nonsym = |c: &Expr| {
            Err(Some(filldedent(&format!(
                "A condition not involving {sym} appeared: {c}"
            ))))
        };
        // the relationals, canonical
        let mut keys: Vec<Expr> = vec![];
        for (e, c) in pairs {
            for n in post_order(&[e.clone(), c.clone()]) {
                if is_rel(&n) && !keys.contains(&n) {
                    keys.push(n);
                }
            }
        }
        let mut reps = ExprMap::default();
        for r in keys {
            if crate::relsimp::preserves_shared_infinite_endpoints(&r) {
                if r.args().iter().all(|side| side == sym) {
                    // A collapsed interval guard can become x <= x after
                    // substitution. On this ordered interval it is reflexive,
                    // including at either infinite endpoint.
                    reps.insert(r, self.boolean(true));
                    continue;
                }
                return Ok(Err(None));
            }
            match self.pw_solve_relational(&r, sym)? {
                None => return Ok(Err(None)),
                Some(s) => {
                    reps.insert(r, s);
                }
            }
        }
        let mut args = vec![];
        for (e, c) in pairs {
            let e2 = self.xreplace_rebuild(e, &reps)?.0;
            let c2 = self.xreplace_rebuild(c, &reps)?.0;
            args.push((e2, self.expr_cond(&c2)?));
        }
        let mut expr_cond: Vec<(usize, Expr, Expr)> = vec![];
        let mut default = None;
        for (i, (expr, cond)) in args.iter().enumerate() {
            if is_false(cond) {
                continue;
            }
            if is_true(cond) {
                default = Some((expr.clone(), i));
                break;
            }
            if kind(cond) == Some(Compound::Equality) {
                if err_on_eq {
                    return Ok(Err(Some(format!("encountered Eq condition: {cond}"))));
                }
                continue;
            }
            if let Some(intervals) = crate::pwcells::many_intervals(self, cond, sym)? {
                for (a, b) in intervals {
                    let l = self.py_rel(Compound::StrictLessThan, &a, sym)?;
                    let r = self.py_rel(Compound::StrictLessThan, sym, &b)?;
                    expr_cond.push((i, expr.clone(), self.and_or(true, vec![l, r])?));
                }
                continue;
            }
            let mut c = self.boolean_cnf(cond)?;
            if kind(&c) == Some(Compound::And) {
                c = self.distribute_or_over_and(&c)?;
            }
            if kind(&c) == Some(Compound::Or) {
                for o in sympy_args(&c) {
                    if kind(&o) != Some(Compound::Equality) {
                        expr_cond.push((i, expr.clone(), o));
                    }
                }
            } else if !is_false(&c) {
                expr_cond.push((i, expr.clone(), c));
            }
        }
        let (noo, oo) = (self.neg_oo(), self.oo());
        let mut int_expr: Vec<Abei> = vec![];
        let mut j = 0;
        while j < expr_cond.len() {
            let (iarg, expr, cond) = expr_cond[j].clone();
            j += 1;
            let (lower, upper);
            if kind(&cond) == Some(Compound::And) {
                let mut lo = noo.clone();
                let mut up = oo.clone();
                let mut exclude = vec![];
                for cond2 in sympy_args(&cond) {
                    if !is_rel(&cond2) {
                        return Ok(Err(Some("expecting only Relationals".into())));
                    }
                    match kind(&cond2) {
                        Some(Compound::Equality) => {
                            lo = up.clone();
                            if err_on_eq {
                                return Ok(Err(Some("encountered secondary Eq condition".into())));
                            }
                            break;
                        }
                        Some(Compound::Unequality) => {
                            let a = cond2.args();
                            if a[0] == *sym {
                                exclude.push(a[1].clone());
                            } else if a[1] == *sym {
                                exclude.push(a[0].clone());
                            } else {
                                return Ok(nonsym(&cond2));
                            }
                            continue;
                        }
                        _ => {}
                    }
                    let (l, g) = lts_gts(&cond2).expect("an inequality");
                    if l == *sym {
                        up = self.func(Func::Min, &[g, up])?;
                    } else if g == *sym {
                        lo = self.func(Func::Max, &[l, lo])?;
                    } else {
                        return Ok(nonsym(&cond2));
                    }
                }
                if !exclude.is_empty() {
                    ordered(&mut exclude);
                    let truth = |r: Expr| -> Result<bool> {
                        if is_true(&r) {
                            Ok(true)
                        } else if is_false(&r) {
                            Ok(false)
                        } else {
                            Err(Error::Type(
                                "cannot determine truth value of Relational".into(),
                            ))
                        }
                    };
                    let mut newcond: Vec<(Option<Expr>, Expr)> = vec![];
                    for e in &exclude {
                        // `e < lower == True or e > upper == True`: never
                        // true, but each comparison must evaluate
                        truth(self.relational(Compound::StrictLessThan, e, &lo)?)?;
                        truth(self.relational(Compound::StrictGreaterThan, e, &up)?)?;
                        if newcond.is_empty() {
                            newcond.push((None, lo.clone()));
                        }
                        let prev = newcond.last().unwrap().1.clone();
                        newcond.push((Some(prev), e.clone()));
                    }
                    let prev = newcond.last().unwrap().1.clone();
                    newcond.push((Some(prev), up.clone()));
                    newcond.remove(0);
                    for (a, b) in newcond {
                        let a = a.expect("a bound");
                        let l = self.py_rel(Compound::StrictLessThan, &a, sym)?;
                        let r = self.py_rel(Compound::StrictLessThan, sym, &b)?;
                        let c = self.and_or(true, vec![l, r])?;
                        expr_cond.push((iarg, expr.clone(), c));
                    }
                    continue;
                }
                lower = lo;
                upper = up;
            } else if is_rel(&cond) && kind(&cond) != Some(Compound::Unequality) {
                let (l, g) = lts_gts(&cond).ok_or_else(|| {
                    Error::Attribute("'Equality' object has no attribute 'lts'".into())
                })?;
                if l == *sym {
                    lower = noo.clone();
                    upper = g;
                } else if g == *sym {
                    lower = l;
                    upper = oo.clone();
                } else {
                    return Ok(nonsym(&cond));
                }
            } else {
                return Ok(Err(Some(format!("unrecognized condition: {cond}"))));
            }
            let upper = self.func(Func::Max, &[lower.clone(), upper])?;
            if err_on_eq && lower == upper {
                return Ok(Err(Some("encountered Eq condition".into())));
            }
            let ge = self.relational(Compound::GreaterThan, &lower, &upper)?;
            if !is_true(&ge) {
                int_expr.push((lower, upper, expr, iarg));
            }
        }
        if let Some((d, i)) = default {
            int_expr.push((noo, oo, d, i));
        }
        let mut out: Vec<Abei> = vec![];
        for t in int_expr {
            if !out.contains(&t) {
                out.push(t);
            }
        }
        Ok(Ok(out))
    }
    fn simplify_univariate_run(&self, expr: &Expr) -> Result<Expr> {
        if !crate::boolean_support::is_boolean_function(expr) {
            return Ok(expr.clone());
        }
        let has_eq_ne = post_order(std::slice::from_ref(expr))
            .iter()
            .any(|n| matches!(kind(n), Some(Compound::Equality | Compound::Unequality)));
        if has_eq_ne {
            return Ok(expr.clone());
        }
        let free = self.free_symbols(expr);
        if free.len() != 1 {
            return Ok(expr.clone());
        }
        let x = free.into_iter().next().unwrap();
        // Normalize rounded dyadic boundaries before solving for cells, so
        // both the cell cuts and the endpoint membership use the same exact
        // affine predicate. Leave more general relations to the solver.
        let mut exact = ExprMap::default();
        for atom in post_order(std::slice::from_ref(expr)) {
            let Node::Compound(
                op @ (Compound::LessThan
                | Compound::StrictLessThan
                | Compound::GreaterThan
                | Compound::StrictGreaterThan),
                args,
            ) = atom.node()
            else {
                continue;
            };
            let (bound, term, swap) = if args[0].as_number().is_some() {
                (&args[0], &args[1], false)
            } else if args[1].as_number().is_some() {
                (&args[1], &args[0], true)
            } else {
                continue;
            };
            let Node::Mul(factors) = term.node() else {
                continue;
            };
            if factors.len() != 2 {
                continue;
            }
            let Some(slope) = factors.iter().find(|&e| e != &x) else {
                continue;
            };
            if !factors.contains(&x)
                || !matches!(slope.as_number(), Some(crate::Number::Float(f)) if !f.is_zero())
            {
                continue;
            }
            let rounded = self.div_(bound, slope);
            let cut = crate::relsimp::exact_affine_threshold(
                self,
                slope,
                &self.neg_(bound),
                rounded.clone(),
            );
            if cut != rounded {
                let reverse = swap
                    != (crate::assume::ask(slope, crate::assume::Fact::Negative) == Some(true));
                let isolated = if reverse {
                    self.relational(*op, &x, &cut)?
                } else {
                    self.relational(*op, &cut, &x)?
                };
                exact.insert(atom, isolated);
            }
        }
        let normalized = self.xreplace_rebuild(expr, &exact)?.0;
        let expr = &normalized;
        // `Piecewise((0, c), evaluate=False)`: its ExprCondPair folds a
        // condition holding a Piecewise (which may raise).
        let pairs = vec![(self.zero(), self.expr_cond(expr)?)];
        let Some(iv) = self.piecewise_intervals(&pairs, &x, true)? else {
            return Ok(expr.clone());
        };
        let points = self.isolated_points(expr, &x)?;
        let mut args = vec![];
        let le = |a: &Expr, b: &Expr| self.py_rel(Compound::LessThan, a, b);
        let lt = |a: &Expr, b: &Expr| self.py_rel(Compound::StrictLessThan, a, b);
        let and = |a: Expr, b: Expr| self.and_or(true, vec![a, b]);
        for (a, b, _, _) in iv {
            let infinite = |e: &Expr| crate::assume::facts(e).infinite() == Some(true);
            let c = if matches!(a.node(), Node::Special(Special::NegativeInfinity)) {
                if matches!(b.node(), Node::Special(Special::Infinity)) {
                    self.boolean(true)
                } else if self.subs_is_true(expr, &x, &b)? {
                    le(&x, &b)?
                } else {
                    lt(&x, &b)?
                }
            } else {
                // Every component's endpoints belong to the original
                // condition, not the component constructed on the last pass.
                let incl_a = self.subs_is_true(expr, &x, &a)?;
                let incl_b = self.subs_is_true(expr, &x, &b)?;
                if incl_a && incl_b {
                    if infinite(&b) {
                        self.py_rel(Compound::GreaterThan, &x, &a)?
                    } else {
                        and(le(&a, &x)?, le(&x, &b)?)?
                    }
                } else if incl_a {
                    and(le(&a, &x)?, lt(&x, &b)?)?
                } else if incl_b {
                    if infinite(&b) {
                        self.py_rel(Compound::StrictGreaterThan, &x, &a)?
                    } else {
                        and(lt(&a, &x)?, le(&x, &b)?)?
                    }
                } else {
                    and(lt(&a, &x)?, lt(&x, &b)?)?
                }
            };
            args.push(c);
        }
        // `x**2 <= 0` holds at a point that no interval has.
        let mut found = self.and_or(false, args)?;
        for p in points {
            let holds = self.subs_is_true(expr, &x, &p)?;
            if holds == self.subs_is_true(&found, &x, &p)? {
                continue;
            }
            // Its negation doesn't, though the intervals on both sides do.
            found = if holds {
                let point = self.relational(Compound::Equality, &x, &p)?;
                self.and_or(false, vec![found, point])?
            } else {
                let others = self.relational(Compound::Unequality, &x, &p)?;
                self.and_or(true, vec![found, others])?
            };
        }
        Ok(found)
    }
    fn pw_simplify_intervals(
        &self,
        pairs: &[(Expr, Expr)],
        x: &Expr,
    ) -> Result<Option<Vec<(Expr, Expr)>>> {
        let Some(abe) = self.piecewise_intervals(pairs, x, true)? else {
            return Ok(None);
        };
        for (_, c) in pairs {
            // The intervals have no place for the value at a single point.
            if !self.isolated_points(c, x)?.is_empty() {
                return Ok(None);
            }
        }
        let include = |c: &Expr, a: &Expr| -> Result<bool> {
            match self.subs(c, x, a) {
                Ok(r) => {
                    if let Some(err) = crate::build::take_deferred_error() {
                        if matches!(err, Error::Type(_) | Error::RelationalTruth(_)) {
                            return Ok(false);
                        }
                        return Err(err);
                    }
                    Ok(is_true(&r))
                }
                Err(Error::Type(_) | Error::RelationalTruth(_)) => Ok(false),
                Err(e) => Err(e),
            }
        };
        let infinite = |e: &Expr| crate::assume::facts(e).infinite() == Some(true);
        let mut args = vec![];
        let mut covered = self.empty_set();
        for (a, b, e, i) in abe {
            let c = pairs[i].1.clone();
            let mut a = a;
            let mut incl_a = include(&c, &a)?;
            let incl_b = include(&c, &b)?;
            let iv = self.interval(&a, &b, !incl_a, !incl_b)?;
            let cset = self.set_complement(&iv, &covered, true)?;
            let empty = matches!(kind(&cset), Some(Compound::EmptySet))
                || (matches!(kind(&cset), Some(Compound::FiniteSet)) && cset.args().is_empty());
            if empty {
                continue;
            }
            match self.set_inf(&cset) {
                Ok(inf) => {
                    a = inf;
                    incl_a = include(&c, &a)?;
                }
                Err(Error::NotImplemented(_)) => {}
                Err(e) => return Err(e),
            }
            // With another symbol in the ends that can be open.
            let undecided = std::cell::Cell::new(false);
            let a_cov = |s: &Self| match s.set_in(&covered, &a) {
                Err(Error::Type(_) | Error::RelationalTruth(_)) => {
                    undecided.set(true);
                    Ok(false)
                }
                decided => decided,
            };
            let le = |p: &Expr, q: &Expr| self.py_rel(Compound::LessThan, p, q);
            let lt = |p: &Expr, q: &Expr| self.py_rel(Compound::StrictLessThan, p, q);
            let and = |p: Expr, q: Expr| self.and_or(true, vec![p, q]);
            let newc = if incl_a && incl_b {
                if infinite(&a) && infinite(&b) {
                    self.boolean(true)
                } else if infinite(&b) {
                    if a_cov(self)? {
                        self.py_rel(Compound::StrictGreaterThan, x, &a)?
                    } else {
                        self.py_rel(Compound::GreaterThan, x, &a)?
                    }
                } else if infinite(&a) {
                    le(x, &b)?
                } else if a_cov(self)? {
                    and(lt(&a, x)?, le(x, &b)?)?
                } else {
                    and(le(&a, x)?, le(x, &b)?)?
                }
            } else if incl_a {
                if infinite(&a) {
                    lt(x, &b)?
                } else if a_cov(self)? {
                    and(lt(&a, x)?, lt(x, &b)?)?
                } else {
                    and(le(&a, x)?, lt(x, &b)?)?
                }
            } else if incl_b {
                if infinite(&b) {
                    self.py_rel(Compound::StrictGreaterThan, x, &a)?
                } else {
                    and(lt(&a, x)?, le(x, &b)?)?
                }
            } else if a_cov(self)? {
                lt(x, &b)?
            } else {
                and(lt(&a, x)?, lt(x, &b)?)?
            };
            if undecided.get() {
                return Ok(None);
            }
            covered = self.union2(&covered, &iv)?;
            if matches!(a.node(), Node::Special(Special::NegativeInfinity)) && incl_a {
                let f = self.finite_set(vec![self.neg_oo()], true)?;
                covered = self.union2(&covered, &f)?;
            }
            if matches!(b.node(), Node::Special(Special::Infinity)) && incl_b {
                let f = self.finite_set(vec![self.oo()], true)?;
                covered = self.union2(&covered, &f)?;
            }
            args.push((e, newc));
        }
        if self.set_is_subset(&self.reals(), &covered)? != Some(true) {
            args.push((self.special(Special::NaN), self.boolean(true)));
        }
        Ok(Some(args))
    }
    fn piecewise_as_expr_set_pairs(
        &self,
        pw: &Expr,
        domain: Option<&Expr>,
    ) -> Result<Vec<(Expr, Expr)>> {
        self.check(pw)?;
        let domain = domain.cloned().unwrap_or_else(|| self.reals());
        let mut u = domain.clone();
        let complex = self.set_is_subset(&domain, &self.reals())? != Some(true);
        let mut cond_free = crate::hash::ExprSet::default();
        let mut out = vec![];
        for (expr, cond) in self.pairs_of_pw(pw) {
            cond_free.extend(self.free_symbols(&cond));
            if cond_free.len() > 1 {
                return Err(Error::NotImplemented(filldedent(
                    "multivariate conditions are not handled.",
                )));
            }
            if complex {
                for n in post_order(std::slice::from_ref(&cond)) {
                    if is_rel(&n)
                        && !matches!(kind(&n), Some(Compound::Equality | Compound::Unequality))
                    {
                        return Err(Error::InvalidArgument(filldedent(
                            "Inequalities in the complex domain are not supported. Try the real domain by setting domain=S.Reals",
                        )));
                    }
                }
            }
            let cs = self.as_set(&cond)?;
            let cond_int = self.intersect2(&u, &cs)?;
            u = self.set_complement(&u, &cond_int, true)?;
            if kind(&cond_int) != Some(Compound::EmptySet) {
                out.push((expr, cond_int));
            }
        }
        Ok(out)
    }
    fn piecewise_exclusive(&self, e: &Expr, skip_nan: bool, deep: bool) -> Result<Expr> {
        self.check(e)?;
        if deep {
            return self.piecewise_exclusive_deep(e, skip_nan);
        }
        if matches!(e.node(), Node::Func(Func::Piecewise, _)) {
            return self.make_exclusive(self.pairs_of_pw(e), skip_nan);
        }
        Ok(e.clone())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PwintervalsContextInternal {
    fn pairs_of_pw(&self, pw: &Expr) -> Vec<(Expr, Expr)>;
    /// SymPy's `e.xreplace(rule)`: a node is rebuilt (and evaluated) when
    /// any argument matched the rule, even by an equal value.
    fn xreplace_rebuild(&self, e: &Expr, rule: &ExprMap<Expr>) -> Result<(Expr, bool)>;
    fn xreplace_rebuild_in(
        &self,
        e: &Expr,
        rule: &ExprMap<Expr>,
        known: &mut PerNode<(Expr, bool)>,
    ) -> Result<(Expr, bool)>;
    /// `_solve_relational(r)` of `_intervals`: `None` when it fails.
    fn pw_solve_relational(&self, r: &Expr, sym: &Expr) -> Result<Option<Expr>>;
    /// The points that the inequalities of `cond` have as solutions next to, or
    /// instead of, intervals.
    fn isolated_points(&self, cond: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// Whether `c` holds at `x = a`. It doesn't where a side has no real value
    /// there, as `1/x < 2` at 0.
    fn subs_is_true(&self, c: &Expr, x: &Expr, a: &Expr) -> Result<bool>;
    /// `make_exclusive(*pwargs)` of `piecewise_exclusive`.
    fn make_exclusive(&self, pairs: Vec<(Expr, Expr)>, skip_nan: bool) -> Result<Expr>;
    fn piecewise_exclusive_deep(&self, e: &Expr, skip_nan: bool) -> Result<Expr>;
}

impl PwintervalsContextInternal for crate::Context {
    fn pairs_of_pw(&self, pw: &Expr) -> Vec<(Expr, Expr)> {
        sympy_args(pw)
            .iter()
            .map(|p| {
                let (e, c) = pair(p).expect("pairs");
                (e.clone(), c.clone())
            })
            .collect()
    }
    fn xreplace_rebuild(&self, e: &Expr, rule: &ExprMap<Expr>) -> Result<(Expr, bool)> {
        self.xreplace_rebuild_in(e, rule, &mut PerNode::default())
    }
    fn xreplace_rebuild_in(
        &self,
        e: &Expr,
        rule: &ExprMap<Expr>,
        known: &mut PerNode<(Expr, bool)>,
    ) -> Result<(Expr, bool)> {
        if let Some(v) = rule.get(e) {
            return Ok((v.clone(), true));
        }
        let args = e.args();
        if args.is_empty() || rule.is_empty() {
            return Ok((e.clone(), false));
        }
        if let Some(done) = known.get(e) {
            return Ok(done);
        }
        let mut changed = false;
        let mut new = vec![];
        for a in sympy_args(e) {
            let (b, c) = self.xreplace_rebuild_in(&a, rule, known)?;
            changed |= c;
            new.push(b);
        }
        if !changed {
            let same = (e.clone(), false);
            known.keep(e, &same);
            return Ok(same);
        }
        let r = self.rebuild(e.node(), new)?;
        if let Some(err) = crate::build::take_deferred_error() {
            return Err(err);
        }
        let changed = (r, true);
        if !e.has_impure_opaque() {
            known.keep(e, &changed);
        }
        Ok(changed)
    }
    fn pw_solve_relational(&self, r: &Expr, sym: &Expr) -> Result<Option<Expr>> {
        if !self.free_symbols(r).contains(sym) {
            return Ok(None);
        }
        let rv = match self.solve_inequality_(r, sym, false) {
            Err(Error::NotImplemented(_)) => return Ok(None),
            r => r?,
        };
        if is_rel(&rv) {
            let a = rv.args();
            if a[0] != *sym || self.free_symbols(&a[1]).contains(sym) {
                return Ok(None);
            }
            return Ok(Some(match kind(&rv) {
                Some(Compound::Equality) => self.boolean(false),
                Some(Compound::Unequality) => {
                    let lt = self.py_rel(Compound::StrictLessThan, sym, &a[1]);
                    let gt = self.py_rel(Compound::StrictGreaterThan, sym, &a[1]);
                    match (lt, gt) {
                        (Ok(lt), Ok(gt)) => self.and_or(false, vec![lt, gt])?,
                        (Err(Error::Type(_) | Error::RelationalTruth(_)), _)
                        | (_, Err(Error::Type(_) | Error::RelationalTruth(_))) => {
                            self.boolean(true)
                        }
                        (Err(e), _) | (_, Err(e)) => return Err(e),
                    }
                }
                _ => rv,
            }));
        }
        let lo = self.relational(Compound::StrictLessThan, &self.neg_oo(), sym)?;
        let hi = self.py_rel(Compound::StrictLessThan, sym, &self.oo())?;
        if rv == self.and_or(true, vec![lo, hi])? {
            return Ok(Some(self.boolean(true)));
        }
        Ok(Some(rv))
    }
    fn isolated_points(&self, cond: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut points = vec![];
        for r in post_order(std::slice::from_ref(cond)) {
            let inequality = lts_gts(&r).is_some();
            let bound = r.args().contains(x) && r.args().iter().any(|a| !has(a, x));
            if !inequality || bound || !has(&r, x) {
                continue;
            }
            let solution = match self.solve_inequality_(&r, x, false) {
                Err(Error::NotImplemented(_)) => continue,
                solution => solution?,
            };
            for e in post_order(std::slice::from_ref(&solution)) {
                if kind(&e) != Some(Compound::Equality) {
                    continue;
                }
                let sides = e.args();
                let point = if sides[0] == *x { &sides[1] } else { &sides[0] };
                if !points.contains(point) {
                    points.push(point.clone());
                }
            }
        }
        ordered(&mut points);
        Ok(points)
    }
    fn subs_is_true(&self, c: &Expr, x: &Expr, a: &Expr) -> Result<bool> {
        let r = self.subs(c, x, a);
        match crate::build::take_deferred_error().map_or(r, Err) {
            Ok(r) => Ok(is_true(&r)),
            Err(Error::Type(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn make_exclusive(&self, pairs: Vec<(Expr, Expr)>, skip_nan: bool) -> Result<Expr> {
        let opts = SimplifyOpts::default();
        let mut cumcond = self.boolean(false);
        let mut newargs = vec![];
        let n = pairs.len();
        for (e, c) in &pairs[..n - 1] {
            let nc = self.not(&cumcond)?;
            let cancond = self.simplify(&self.and_or(true, vec![c.clone(), nc])?, opts)?;
            cumcond = self.simplify(&self.and_or(false, vec![c.clone(), cumcond])?, opts)?;
            newargs.push((e.clone(), cancond));
        }
        let (en, cn) = pairs[n - 1].clone();
        let nc = self.not(&cumcond)?;
        let cancond = self.simplify(&self.and_or(true, vec![cn.clone(), nc])?, opts)?;
        newargs.push((en, cancond));
        if !skip_nan {
            cumcond = self.simplify(&self.and_or(false, vec![cn, cumcond])?, opts)?;
            if !is_true(&cumcond) {
                let nc = self.simplify(&self.not(&cumcond)?, opts)?;
                newargs.push((self.special(Special::NaN), nc));
            }
        }
        self.piecewise_new(newargs, false)
    }
    fn piecewise_exclusive_deep(&self, e: &Expr, skip_nan: bool) -> Result<Expr> {
        if !crate::build::piecewise_fold::has_piecewise(e) {
            return Ok(e.clone());
        }
        let args = sympy_args(e)
            .iter()
            .map(|a| self.piecewise_exclusive_deep(a, skip_nan))
            .collect::<Result<Vec<_>>>()?;
        if matches!(e.node(), Node::Func(Func::Piecewise, _)) {
            let pairs = args
                .iter()
                .map(|p| {
                    let (x, c) = pair(p).expect("pairs");
                    (x.clone(), c.clone())
                })
                .collect();
            return self.make_exclusive(pairs, skip_nan);
        }
        self.rebuild(e.node(), args)
    }
}

//! Replacing a function by another one where binders have applications as
//! their variables: `ConditionSet(f(x), f(x) < g(x))` with `g` for `f`, or
//! `Derivative(f(x)*g(x), f(x))`. The replacement goes through all
//! applications, so a variable can become equal to another application, and
//! a symbol of the new function can become a variable.

use super::apart::stand_ins;
use super::rename::{put, rebuild, rename_own};
use super::{Binder, Name, Place, fresh, may_bind, replace};
use crate::hash::{ExprMap, ExprSet};
use crate::raw::FunctionRef;
use crate::recursion::nested;
use crate::traverse::{has, has_node, post_order};
use crate::{Compound, Context, Expr, Node, Result};

/// What replaces the applications of a function.
pub enum NewFunction<'a> {
    Function(&'a FunctionRef),
    /// A `Lambda`.
    Lambda(&'a Expr),
    /// A class that only the bindings can call.
    Other,
}

struct Replacement<'a> {
    old: &'a FunctionRef,
    new: NewFunction<'a>,
    /// The free symbols of the new function's formula.
    names: ExprSet,
}

/// The applications a derivative is by, and what they become.
#[derive(Default)]
struct Variables {
    old: Vec<Expr>,
    new: Vec<Expr>,
}

impl Variables {
    fn are_in(&self, e: &Expr) -> bool {
        self.old.iter().any(|v| has(e, v))
    }
}

fn is_derivative(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Derivative, _))
}

/// Whether `e` can be the variable of a binder and is no symbol.
fn is_variable(e: &Expr) -> bool {
    match e.node() {
        Node::Apply(head, _) => head.is_undefined(),
        _ => is_derivative(e),
    }
}

impl Replacement<'_> {
    fn is_in(&self, e: &Expr) -> bool {
        has_node(e, &|n: &Expr| self.old.applied_in(n))
    }

    /// `e` after the replacement, or None when that is not known here.
    fn image(&self, e: &Expr) -> Option<Expr> {
        let c = e.context();
        let mut memo = ExprMap::<Expr>::default();
        for n in post_order(std::slice::from_ref(e)) {
            let args: Vec<Expr> = (n.args().iter())
                .map(|a| memo.get(a).unwrap_or(a).clone())
                .collect();
            let image = if self.old.applied_in(&n) {
                match &self.new {
                    NewFunction::Function(f) => f.apply(&c, &args).ok()?,
                    NewFunction::Lambda(l) => c.lambda_call(l, &args).ok()?,
                    NewFunction::Other => return None,
                }
            } else {
                rebuild(&n, args).ok()?
            };
            memo.insert(n, image);
        }
        memo.remove(e)
    }

    /// The variables of `e`'s own node that have to be renamed.
    fn captured(&self, e: &Expr, binder: &Binder, dummies: &[Expr]) -> Result<Vec<usize>> {
        let mut out = Vec::new();
        for (i, name) in binder.names.iter().enumerate() {
            let variable = &name.symbol;
            let hit = if matches!(variable.node(), Node::Symbol(_)) {
                self.names.contains(variable)
                    && binder.reached(e, i).any(|(part, _)| self.is_in(part))
            } else {
                match self.image(variable).filter(is_variable) {
                    None => self.is_in(variable),
                    Some(new) => {
                        let mut hit = false;
                        for (part, scope) in binder.reached(e, i) {
                            let part = binder.masked(part, scope, dummies, |_| true)?;
                            hit |= (self.is_in(&part) || *variable != new)
                                && self.image(&part).is_none_or(|part| has(&part, &new));
                        }
                        hit
                    }
                }
            };
            if hit {
                out.push(i);
            }
        }
        Ok(out)
    }

    /// The derivative `e` by applications, with what would become equal to
    /// one of them kept apart as the point of a `Subs`:
    /// `Subs(Derivative(f(x)*_g, f(x)), _g, g(x))`. (With a dummy for `f(x)`
    /// instead, its own derivatives in the expression would be lost.)
    fn derivative_apart(&self, e: &Expr, binder: &Binder, dummies: &[Expr]) -> Result<Expr> {
        let mut variables = Variables::default();
        let mut merged = false;
        for name in &binder.names {
            if matches!(name.symbol.node(), Node::Symbol(_)) {
                continue;
            }
            // Where a variable becomes something else, such as `x**2`, the
            // substitution keeps the variable.
            if let Some(new) = self.image(&name.symbol).filter(|new| {
                matches!(
                    new.node(),
                    Node::Apply(..) | Node::Func(..) | Node::Compound(..)
                )
            }) {
                merged |= variables.new.contains(&new);
                variables.old.push(name.symbol.clone());
                variables.new.push(new);
            }
        }
        if variables.old.is_empty() {
            return Ok(e.clone());
        }
        let c = e.context();
        let body = &e.args()[0];
        let mut points = Vec::new();
        if !merged && self.split(body, &variables, &mut points)? {
            if points.is_empty() {
                return Ok(e.clone());
            }
            let names = points.iter().map(fresh).collect::<Result<Vec<_>>>()?;
            let map = points.iter().cloned().zip(names.iter().cloned()).collect();
            let body = replace(body, &map)?;
            let inner = rebuild(e, put(e.args(), std::iter::once((Place::Arg(0), body)))?)?;
            return c.subs_node(&inner, &names, &points);
        }
        let done = c.derivative_doit_shallow(e)?;
        if !is_derivative(&done) {
            return Ok(done);
        }
        if post_order(std::slice::from_ref(body))
            .iter()
            .any(|n| may_bind(n) && variables.are_in(n))
        {
            return Err(crate::Error::NotImplemented(format!(
                "replacing a function in {e}, where the variables would become equal to \
                 other parts"
            )));
        }
        let to: Vec<_> = (binder.names.iter().zip(dummies).enumerate())
            .filter(|(_, (n, _))| variables.old.contains(&n.symbol))
            .map(|(i, (_, d))| (i, d.clone()))
            .collect();
        rename_own(e, binder, &to)
    }

    /// Collect in `points` the largest parts of `e` that don't have the
    /// `variables` of a derivative but would. False when one is tied to a
    /// variable, as in `Derivative(f(x)*g(x), x)`.
    fn split(&self, e: &Expr, variables: &Variables, points: &mut Vec<Expr>) -> Result<bool> {
        if variables.old.contains(e) || points.contains(e) {
            return Ok(true);
        }
        let binds = may_bind(e);
        if variables.are_in(e) {
            let before = points.len();
            for a in e.args() {
                if !self.split(a, variables, points)? {
                    return Ok(false);
                }
            }
            return Ok(!binds || points.len() == before);
        }
        let clashes = (self.image(e)).is_none_or(|e| variables.new.iter().any(|v| has(&e, v)));
        if clashes {
            if binds || e.args().is_empty() || matches!(e.node(), Node::Apply(..) | Node::Func(..))
            {
                points.push(e.clone());
            } else {
                for a in e.args() {
                    self.split(a, variables, points)?;
                }
            }
        }
        Ok(true)
    }

    fn apart(&self, e: &Expr, memo: &mut ExprMap<Expr>) -> Result<Expr> {
        if let Some(known) = memo.get(e) {
            return Ok(known.clone());
        }
        if !self.is_in(e) {
            return Ok(e.clone());
        }
        let mut out = e.clone();
        let binder = Binder::of(e)?.filter(|b| {
            let symbol = |n: &Name| matches!(n.symbol.node(), Node::Symbol(_));
            (b.names.iter()).any(|n| !symbol(n) || self.names.contains(&n.symbol))
        });
        if let Some(binder) = binder {
            let dummies = stand_ins(&binder, std::iter::once(e).chain(&self.names))?;
            let mut hit = self.captured(e, &binder, &dummies)?;
            if is_derivative(e) {
                hit.retain(|&i| matches!(binder.names[i].symbol.node(), Node::Symbol(_)));
            }
            if !hit.is_empty() {
                let to: Vec<_> = hit.into_iter().map(|i| (i, dummies[i].clone())).collect();
                out = rename_own(e, &binder, &to)?;
            } else if is_derivative(e) {
                out = self.derivative_apart(e, &binder, &dummies)?;
            }
        }
        let args = nested(|| {
            (out.args().iter())
                .map(|a| self.apart(a, memo))
                .collect::<Result<Vec<_>>>()
        })??;
        out = rebuild(&out, args)?;
        memo.insert(e.clone(), out.clone());
        Ok(out)
    }
}

impl Context {
    /// `e` in a form in which all applications of `old` can be replaced by
    /// those of `new` one by one, without changing what a variable means.
    pub fn function_scopes_apart(
        &self,
        e: &Expr,
        old: &FunctionRef,
        new: NewFunction<'_>,
    ) -> Result<Expr> {
        self.check(e)?;
        let names = match &new {
            NewFunction::Lambda(l) => self.free_symbols(l),
            NewFunction::Function(FunctionRef::Head(h)) => {
                match h.defined_function().and_then(|d| d.formula()) {
                    Some((bound, body)) => {
                        let mut names = self.free_symbols(&self.import(body)?);
                        for b in bound {
                            names.remove(&self.import(b)?);
                        }
                        names
                    }
                    None => ExprSet::default(),
                }
            }
            _ => ExprSet::default(),
        };
        Replacement { old, new, names }.apart(e, &mut ExprMap::default())
    }
}

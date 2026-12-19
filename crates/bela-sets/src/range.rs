//! `Range` (`sympy/sets/fancysets.py`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{fuzzy_bool, is_neg_oo, is_oo};
use crate::assume::{facts, fuzzy_and, fuzzy_or};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::Integer;

const OOSLICE: &str = "cannot slice from the end with an infinite value";

/// `e.has(Symbol)`.
fn has_symbol(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Symbol(_)))
}

fn is_integer_node(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(crate::number::Number::Integer(_)))
}

fn infinite(e: &Expr) -> bool {
    facts(e).infinite() == Some(true)
}

/// The constant term of the `a` solution of `diop_linear(A*a + B*b - C)`
/// (`va.as_coeff_Add()[0]`), or `None` without integer solutions.
fn diop_linear_a0(a: &Integer, b: &Integer, c: &Integer) -> Option<Integer> {
    // base_solution_linear(c, a, b, t): _remove_gcd(a, b, c)
    let g = a.gcd(b).gcd(c);
    let div = |x: &Integer| x.div_mod_floor(&g).0;
    let (a, b, c) = if g.is_one() || g.is_zero() {
        (a.clone(), b.clone(), c.clone())
    } else {
        (div(a), div(b), div(c))
    };
    if c.is_zero() {
        return Some(Integer::from(0));
    }
    let (x0, _y0, d) = igcdex(&a.abs(), &b.abs());
    let x0 = if a.is_negative() { x0.neg() } else { x0 };
    if !c.div_mod_floor(&d).1.is_zero() {
        return None;
    }
    Some(c.mul(&x0))
}

/// SymPy's `igcdex(a, b)` for nonnegative `a`, `b`: `(x, y, g)` with
/// `x*a + y*b = g`.
fn igcdex(a: &Integer, b: &Integer) -> (Integer, Integer, Integer) {
    if a.is_zero() || b.is_zero() {
        let g = if a.is_zero() { b.clone() } else { a.clone() };
        if g.is_zero() {
            return (Integer::from(0), Integer::from(1), g);
        }
        return (a.div_mod_floor(&g).0, b.div_mod_floor(&g).0, g);
    }
    let (mut a, mut b) = (a.clone(), b.clone());
    let (mut x, mut r) = (Integer::from(1), Integer::from(0));
    let (mut y, mut s) = (Integer::from(0), Integer::from(1));
    while !b.is_zero() {
        let (q, c) = a.div_mod_floor(&b);
        a = b;
        b = c;
        let nr = x.sub(&q.mul(&r));
        x = r;
        r = nr;
        let ns = y.sub(&q.mul(&s));
        y = s;
        s = ns;
    }
    (x, y, a)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RangeContext {
    /// `Range(start, stop, step)`, with the arguments already expanded as
    /// `slice(*args)` expands them (`start or 0`, `step or 1`).
    fn range_new(&self, args: &[Expr]) -> Result<Expr>;
    /// `Range.size`.
    fn range_size(&self, r: &Expr) -> Result<Expr>;
    /// `bool(range)`: whether it is known not to be null.
    ///
    /// Pinned master's `Range.__bool__` (part of the adopted #30589
    /// cancellation safety, `known-differences.md`): the endpoints not
    /// known infinite are assumed finite, so `Range(x, x + 5, 5)` is not
    /// null although `is_eq(x, x + 5)` alone is undecided for an `x` that
    /// could be `oo`.
    fn range_nonnull(&self, r: &Expr) -> Result<bool>;
    /// `Range.reversed`.
    fn range_reversed(&self, r: &Expr) -> Result<Expr>;
    /// One lazy `Range.__iter__` item. Iteration intentionally differs from
    /// integer indexing in pinned SymPy (notably for infinite sizes).
    fn range_iter_item(&self, r: &Expr, index: usize) -> Result<Option<Expr>>;
    /// `Range[i]` for an integer index.
    fn sets_range_getitem(&self, r: &Expr, i: i64) -> Result<Expr>;
    /// `Range.as_relational(x)` for a Python `int` or `float` `x`: `x >= a`
    /// is the reflected `a <= x` (`int.__ge__` is NotImplemented), and
    /// `x - a` and `Eq(x, a)` sympify it.
    fn range_as_relational_reflected(&self, r: &Expr, x: &Expr) -> Result<Expr>;
    /// Range relational mathematics with explicit variable protocols.
    /// Only the variable's actual arithmetic/comparison is supplied by a host;
    /// sequence, integrality, length, bounds and Boolean policy remain native.
    fn range_as_relational_with<E: From<Error>>(
        &self,
        r: &Expr,
        difference: impl Fn(&Expr) -> std::result::Result<Expr, E>,
        variable_relation: impl Fn(Compound, &Expr) -> std::result::Result<Expr, E>,
    ) -> std::result::Result<Expr, E>;
    /// The elements of a finite numeric `Range`, in order.
    fn range_elements(&self, r: &Expr) -> Result<Vec<Expr>>;
}

impl RangeContext for crate::Context {
    fn range_new(&self, args: &[Expr]) -> Result<Expr> {
        crate::install();
        self.check_all(args)?;
        let [start, stop, step] = args else {
            return Err(Error::Type("Range takes start, stop and step".into()));
        };
        if step.is_zero() {
            return Err(Error::InvalidArgument("step cannot be 0".into()));
        }
        let bad = || {
            Error::InvalidArgument(
                "\nFinite arguments to Range must be integers; `imageset` can define\n\
                 other cases, e.g. use `imageset(i, i/10, Range(3))` to give [0, 1/10,\n1/5]."
                    .into(),
            )
        };
        for w in [start, stop, step] {
            if is_oo(w) || is_neg_oo(w) {
                continue;
            }
            if !crate::build::logic::is_expr(w) {
                return Err(bad());
            }
            if has_symbol(w) && facts(w).integer() != Some(false) {
                continue;
            }
            if !is_integer_node(w) {
                return Err(bad());
            }
        }
        let (mut start, mut step) = (start.clone(), step.clone());
        let stop = stop.clone();
        let mut null = false;
        let mut end = stop.clone();
        if [&start, &stop, &step].iter().any(|i| has_symbol(i)) {
            let dif = self.sub_(&stop, &start);
            let n = self.div_(&dif, &step);
            if matches!(
                n.as_number(),
                Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
            ) {
                if dif.is_zero() {
                    null = true;
                } else {
                    let n = self.func(Func::Floor, &[n])?;
                    end = self.add([start.clone(), self.mul([n, step.clone()])?])?;
                    let rational = matches!(
                        dif.as_number(),
                        Some(
                            crate::number::Number::Integer(_) | crate::number::Number::Rational(_)
                        )
                    );
                    let neg = if rational {
                        facts(&self.sub_(&end, &stop)).negative()
                    } else {
                        facts(&self.sub_(&self.div_(&end, &stop), &self.one())).negative()
                    };
                    if neg == Some(true) {
                        end = self.add([end, step.clone()])?;
                    }
                }
            } else if facts(&n).extended_negative() == Some(true) {
                null = true;
            } else {
                end = stop.clone();
            }
        } else if infinite(&start) {
            let span = self.mul([step.clone(), self.sub_(&stop, &start)])?;
            let nonpos = matches!(span.node(), Node::Special(crate::expr::Special::NaN))
                || self.rel_truth(&self.relational(Compound::LessThan, &span, &self.zero())?)?;
            if nonpos {
                null = true;
            } else if is_integer_node(&step)
                && infinite(&stop)
                && !self.func(Func::Abs, std::slice::from_ref(&step))?.is_one()
            {
                let pos = self.rel_truth(&self.relational(
                    Compound::StrictGreaterThan,
                    &step,
                    &self.zero(),
                )?)?;
                return Err(Error::InvalidArgument(format!(
                    "Step size must be {} in this case.",
                    if pos { 1 } else { -1 }
                )));
            } else {
                end = stop.clone();
            }
        } else {
            let oostep = infinite(&step);
            if oostep {
                let pos = self.rel_truth(&self.relational(
                    Compound::StrictGreaterThan,
                    &step,
                    &self.zero(),
                )?)?;
                step = if pos { self.one() } else { self.int(-1) };
            }
            let q = self.div_(&self.sub_(&stop, &start), &step);
            let n = self.func(Func::Ceiling, &[q])?;
            if self.rel_truth(&self.relational(Compound::LessThan, &n, &self.zero())?)? {
                null = true;
            } else if oostep {
                step = self.one();
                end = self.add([start.clone(), step.clone()])?;
            } else {
                end = self.add([start.clone(), self.mul([n, step.clone()])?])?;
            }
        }
        if null {
            start = self.zero();
            end = self.zero();
            step = self.one();
        }
        Ok(self.range_raw(start, end, step))
    }
    fn range_size(&self, r: &Expr) -> Result<Expr> {
        crate::install();
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        if start == stop {
            return Ok(self.zero());
        }
        let n = self.div_(&self.sub_(stop, start), step);
        if infinite(&n) {
            return Ok(self.oo());
        }
        if facts(&n).extended_nonnegative() == Some(true)
            && r.args().iter().all(|i| facts(i).integer() == Some(true))
        {
            let f = self.func(Func::Floor, &[n])?;
            return self.func(Func::Abs, &[f]);
        }
        Err(Error::InvalidArgument(
            "Invalid method for symbolic Range".into(),
        ))
    }
    fn range_nonnull(&self, r: &Expr) -> Result<bool> {
        crate::install();
        let [start, stop, _] = r.args() else {
            unreachable!()
        };
        let undecided = || Error::InvalidArgument("cannot tell if Range is null or not".into());
        // Undecided without assumptions and provably undecidable with them:
        // skip the assumption system's queries (see `range_witness`).
        if self.is_eq(start, stop).is_none() && self.range_null_undecidable(start, stop) {
            return Err(undecided());
        }
        let finite: Vec<Expr> = [start, stop]
            .into_iter()
            .filter(|a| facts(a).infinite() != Some(true))
            .map(|a| self.q(crate::predicate::Pred::Finite, std::slice::from_ref(a)))
            .collect();
        let assumptions = if finite.is_empty() {
            None
        } else {
            Some(self.and_or(true, finite)?)
        };
        match crate::ext::ask::is_eq(self, start, stop, assumptions.as_ref(), &[])? {
            Some(b) => Ok(!b),
            None => Err(undecided()),
        }
    }
    fn range_reversed(&self, r: &Expr) -> Result<Expr> {
        crate::install();
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        if self.rhas_symbol(r) && !self.range_valid_symbolic(r) {
            return Err(Error::InvalidArgument(
                "invalid method for symbolic range".into(),
            ));
        }
        if start == stop {
            return Ok(r.clone());
        }
        self.range_new(&[
            self.sub_(stop, step),
            self.sub_(start, step),
            self.neg_(step),
        ])
    }
    fn range_iter_item(&self, r: &Expr, index: usize) -> Result<Option<Expr>> {
        crate::install();
        let n = self.range_size(r)?;
        let count = n
            .as_number()
            .and_then(|n| n.as_integer())
            .map(|n| n.to_big());
        if count.is_none() && !infinite(&n) {
            return Err(Error::Type("Cannot iterate over symbolic Range".into()));
        }
        if infinite(&r.args()[0]) {
            return Err(Error::Type(
                "Cannot iterate over Range with infinite start".into(),
            ));
        }
        if count.is_some_and(|n| num_bigint::BigInt::from(index) >= n) {
            return Ok(None);
        }
        if index == 0 {
            return Ok(Some(r.args()[0].clone()));
        }
        Ok(Some(self.add([
            r.args()[0].clone(),
            self.mul([
                self.integer(Integer::from_big(index.into())),
                r.args()[2].clone(),
            ])?,
        ])?))
    }
    fn sets_range_getitem(&self, r: &Expr, i: i64) -> Result<Expr> {
        crate::install();
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        if start == stop {
            return Err(Error::Index("Range index out of range".into()));
        }
        if !self.range_valid_symbolic(r) {
            return Err(Error::InvalidArgument(
                "Invalid method for symbolic Range".into(),
            ));
        }
        if i == 0 {
            if infinite(start) {
                return Err(Error::InvalidArgument(OOSLICE.into()));
            }
            return Ok(start.clone());
        }
        if i == -1 {
            if infinite(stop) {
                return Err(Error::InvalidArgument(OOSLICE.into()));
            }
            return Ok(self.sub_(stop, step));
        }
        let n = self.range_size(r)?;
        let base = if i < 0 { stop } else { start };
        let rv = self.add([base.clone(), self.mul([self.int(i), step.clone()])?])?;
        if infinite(&rv) {
            return Err(Error::InvalidArgument(OOSLICE.into()));
        }
        let val = self.div_(&self.sub_(&rv, start), step);
        let rel = fuzzy_or([
            facts(&val).infinite(),
            fuzzy_and([
                facts(&val).nonnegative(),
                facts(&self.sub_(&n, &val)).nonnegative(),
            ]),
        ]);
        match rel {
            Some(true) => Ok(rv),
            None => Err(Error::InvalidArgument(
                "Invalid method for symbolic Range".into(),
            )),
            Some(false) => Err(Error::Index("Range index out of range".into())),
        }
    }
    fn range_as_relational_reflected(&self, r: &Expr, x: &Expr) -> Result<Expr> {
        crate::install();
        self.range_as_relational_with(
            r,
            |anchor| Ok(self.sub_(x, anchor)),
            |kind, bound| match kind {
                Compound::Equality => self.py_rel(kind, x, bound),
                Compound::StrictLessThan => self.py_rel(Compound::StrictGreaterThan, bound, x),
                Compound::StrictGreaterThan => self.py_rel(Compound::StrictLessThan, bound, x),
                Compound::LessThan => self.py_rel(Compound::GreaterThan, bound, x),
                Compound::GreaterThan => self.py_rel(Compound::LessThan, bound, x),
                k => self.py_rel(k, x, bound),
            },
        )
    }
    fn range_as_relational_with<E: From<Error>>(
        &self,
        r: &Expr,
        difference: impl Fn(&Expr) -> std::result::Result<Expr, E>,
        variable_relation: impl Fn(Compound, &Expr) -> std::result::Result<Expr, E>,
    ) -> std::result::Result<Expr, E> {
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        let a = if infinite(start) {
            if infinite(stop) {
                return Err(Error::Unsupported(
                    "Range.as_relational with two infinite ends".into(),
                )
                .into());
            }
            self.range_reversed(r)?.args()[0].clone()
        } else {
            start.clone()
        };
        let m = self.func(Func::Mod, &[difference(&a)?, step.clone()])?;
        let in_seq = self.py_rel(Compound::Equality, &m, &self.zero())?;
        let ma = self.func(Func::Mod, &[a.clone(), self.one()])?;
        let ms = self.func(Func::Mod, &[step.clone(), self.one()])?;
        let e1 = self.py_rel(Compound::Equality, &ma, &self.zero())?;
        let e2 = self.py_rel(Compound::Equality, &ms, &self.zero())?;
        let ints = self.and_or(true, vec![e1, e2])?;
        let n = self.div_(&self.sub_(stop, start), step);
        if n.is_zero() {
            return Ok(self.boolean(false));
        }
        if n.is_one() {
            let e = variable_relation(Compound::Equality, &a)?;
            return self.and_or(true, vec![e, ints]).map_err(E::from);
        }
        let lower = |a: &Expr, strict_if_inf: bool| -> std::result::Result<Expr, E> {
            let _ = strict_if_inf;
            if infinite(a) {
                variable_relation(Compound::StrictGreaterThan, a)
            } else {
                variable_relation(Compound::GreaterThan, a)
            }
        };
        let upper = |b: &Expr| -> std::result::Result<Expr, E> {
            if infinite(b) {
                variable_relation(Compound::StrictLessThan, b)
            } else {
                variable_relation(Compound::LessThan, b)
            }
        };
        let bounds = match (self.set_inf(r), self.set_sup(r)) {
            (Ok(a), Ok(b)) => Some((a, b)),
            (Err(Error::InvalidArgument(_)), _) | (_, Err(Error::InvalidArgument(_))) => None,
            (Err(e), _) | (_, Err(e)) => return Err(e.into()),
        };
        let range_cond = match bounds {
            Some((a, b)) => self.and_or(true, vec![lower(&a, true)?, upper(&b)?])?,
            None => {
                let (a, b) = (start.clone(), self.sub_(stop, step));
                let c1 = self.py_rel(Compound::GreaterThan, step, &self.one())?;
                let up = self.and_or(true, vec![c1, lower(&a, true)?, upper(&b)?])?;
                let c2 = self.py_rel(Compound::LessThan, step, &self.int(-1))?;
                let la = if infinite(&a) {
                    variable_relation(Compound::StrictLessThan, &a)?
                } else {
                    variable_relation(Compound::LessThan, &a)?
                };
                let gb = if infinite(&b) {
                    variable_relation(Compound::StrictGreaterThan, &b)?
                } else {
                    variable_relation(Compound::GreaterThan, &b)?
                };
                let down = self.and_or(true, vec![c2, la, gb])?;
                self.and_or(false, vec![up, down])?
            }
        };
        self.and_or(true, vec![in_seq, ints, range_cond])
            .map_err(E::from)
    }
    fn range_elements(&self, r: &Expr) -> Result<Vec<Expr>> {
        crate::install();
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        let n = self.range_size(r)?;
        if !(is_integer_node(&n) || infinite(&n)) {
            return Err(Error::Type("Cannot iterate over symbolic Range".into()));
        }
        if infinite(start) {
            return Err(Error::Type(
                "Cannot iterate over Range with infinite start".into(),
            ));
        }
        if start == stop {
            return Ok(vec![]);
        }
        if infinite(&n) {
            return Err(Error::Unsupported(
                "iterating over an infinite Range".into(),
            ));
        }
        let count = n
            .as_number()
            .and_then(|k| k.as_integer())
            .and_then(|k| k.to_i64())
            .ok_or_else(|| Error::Unsupported("a Range too long to iterate".into()))?;
        let mut out = Vec::with_capacity(count as usize);
        let mut i = start.clone();
        for _ in 0..count {
            out.push(i.clone());
            i = self.add([i, step.clone()])?;
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RangeContextInternal {
    fn range_raw(&self, start: Expr, stop: Expr, step: Expr) -> Expr;
    fn rhas_symbol(&self, r: &Expr) -> bool;
    fn range_valid_symbolic(&self, r: &Expr) -> bool;
    /// `Range._inf` (`inf`) or `Range._sup`.
    fn range_bound(&self, r: &Expr, inf: bool) -> Result<Expr>;
    /// `Range._contains(other)`.
    fn range_contains(&self, r: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// `Range.as_relational(x)`.
    fn range_as_relational(&self, r: &Expr, x: &Expr) -> Result<Expr>;
    /// `is_subset_sets(Range, Interval)`.
    fn range_subset_interval(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// `is_subset_sets(Range, FiniteSet)`.
    fn range_subset_finiteset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// `intersection_sets(Range, Interval)`.
    fn range_intersect_interval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// Python's `max(a, b)` of SymPy numbers.
    fn py_max(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// Python's `min(a, b)` of SymPy numbers.
    fn py_min(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `intersection_sets(Range, Range)`.
    fn range_intersect_range(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    fn sign(&self, e: &Expr) -> Result<Expr>;
    fn first_finite_point(&self, r1: &Expr, c: &Expr, step: &Expr) -> Result<Option<Expr>>;
    fn updated_range(&self, r: &Expr, first: &Expr, step: &Expr) -> Result<Expr>;
}

impl RangeContextInternal for crate::Context {
    fn range_raw(&self, start: Expr, stop: Expr, step: Expr) -> Expr {
        self.set_raw(Compound::Range, vec![start, stop, step])
    }
    fn rhas_symbol(&self, r: &Expr) -> bool {
        r.args().iter().any(has_symbol)
    }
    fn range_valid_symbolic(&self, r: &Expr) -> bool {
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        let n = self.div_(&self.sub_(stop, start), step);
        facts(&n).extended_positive() == Some(true)
            && r.args()
                .iter()
                .all(|i| facts(i).integer() == Some(true) || infinite(i))
    }
    fn range_bound(&self, r: &Expr, inf: bool) -> Result<Expr> {
        crate::install();
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        if !self.range_nonnull(r)? {
            return Err(Error::NotImplemented(format!(
                "(EmptySet)._{}",
                if inf { "inf" } else { "sup" }
            )));
        }
        let last = self.sub_(stop, step);
        if self.rhas_symbol(r) {
            if r.args()
                .iter()
                .all(|i| facts(i).integer() == Some(true) || infinite(i))
            {
                let dif = self.sub_(stop, start);
                if facts(step).positive() == Some(true) && facts(&dif).positive() == Some(true) {
                    return Ok(if inf { start.clone() } else { last });
                } else if facts(step).negative() == Some(true)
                    && facts(&dif).negative() == Some(true)
                {
                    return Ok(if inf { last } else { start.clone() });
                }
            }
            return Err(Error::InvalidArgument(
                "invalid method for symbolic range".into(),
            ));
        }
        let pos =
            self.rel_truth(&self.relational(Compound::StrictGreaterThan, step, &self.zero())?)?;
        Ok(if pos == inf { start.clone() } else { last })
    }
    fn range_contains(&self, r: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let [start, stop, step] = r.args() else {
            unreachable!()
        };
        if start == stop {
            return Ok(Some(self.boolean(false)));
        }
        if !crate::build::logic::is_expr(other) {
            return Err(Error::Unsupported(
                "Range membership of a non-expression".into(),
            ));
        }
        let f = facts(other);
        if f.infinite() == Some(true) {
            return Ok(Some(self.boolean(false)));
        }
        if f.integer() != Some(true) {
            return Ok(f.integer().map(|b| self.boolean(b)));
        }
        let n = if self.rhas_symbol(r) {
            if !self.range_valid_symbolic(r) {
                return Ok(None);
            }
            self.div_(&self.sub_(stop, start), step)
        } else {
            self.range_size(r)?
        };
        let reference = if facts(start).finite() == Some(true) {
            start
        } else if facts(stop).finite() == Some(true) {
            stop
        } else {
            return Ok(Some(self.boolean(true)));
        };
        if n.is_one() {
            let first = self.range_getitem(r, 0)?;
            return self.relational(Compound::Equality, other, &first).map(Some);
        }
        let res = self.func(Func::Mod, &[self.sub_(reference, other), step.clone()])?;
        if res.is_zero() {
            if self.rhas_symbol(r) {
                return self.range_as_relational(r, other).map(Some);
            }
            let a = self.py_rel(Compound::GreaterThan, other, &self.set_inf(r)?)?;
            let b = self.py_rel(Compound::LessThan, other, &self.set_sup(r)?)?;
            return self.and_or(true, vec![a, b]).map(Some);
        }
        if is_integer_node(&res) {
            return Ok(Some(self.boolean(false)));
        }
        Ok(None)
    }
    fn range_as_relational(&self, r: &Expr, x: &Expr) -> Result<Expr> {
        crate::install();
        self.range_as_relational_with(
            r,
            |anchor| Ok(self.sub_(x, anchor)),
            |kind, bound| self.py_rel(kind, x, bound),
        )
    }
    fn range_subset_interval(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        crate::install();
        if facts(&a.args()[2]).positive() != Some(true) {
            return Ok(None);
        }
        let ib = self.iv(b).unwrap();
        let (inf, sup) = (self.set_inf(a)?, self.set_sup(a)?);
        let left = if ib.lo && facts(&inf).finite() == Some(true) {
            self.relational(Compound::StrictGreaterThan, &inf, &ib.start)?
        } else {
            self.relational(Compound::GreaterThan, &inf, &ib.start)?
        };
        let right = if ib.ro && facts(&sup).finite() == Some(true) {
            self.relational(Compound::StrictLessThan, &sup, &ib.end)?
        } else {
            self.relational(Compound::LessThan, &sup, &ib.end)?
        };
        Ok(fuzzy_and([fuzzy_bool(&left), fuzzy_bool(&right)]))
    }
    fn range_subset_finiteset(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        crate::install();
        let size = match self.range_size(a) {
            Ok(s) => s,
            Err(Error::InvalidArgument(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let blen = self.int(self.elements(b).len() as i64);
        if self.rel_truth(&self.relational(Compound::StrictGreaterThan, &size, &blen)?)? {
            return Ok(Some(false));
        }
        if self.rhas_symbol(a) {
            let els = self.range_elements(a)?;
            return super::lazy_and(&els, |x| Ok(fuzzy_bool(&self.set_contains(b, x)?)));
        }
        let mut a_set = self.range_elements(a)?;
        let mut remaining = self.elements(b).len();
        let mut candidates = 0usize;
        for x in self.elements(b) {
            if is_integer_node(x) {
                a_set.retain(|y| y != x);
            } else if crate::assume::fuzzy_not(facts(x).integer()) == Some(true) {
            } else {
                candidates += 1;
            }
            remaining -= 1;
            if a_set.len() > remaining + candidates {
                return Ok(Some(false));
            }
            if a_set.is_empty() {
                return Ok(Some(true));
            }
        }
        Ok(None)
    }
    fn range_intersect_interval(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let ib = self.iv(b).unwrap();
        let num = |e: &Expr| crate::assume::is_number(e);
        if !(a.args().iter().all(num) && num(&ib.start) && num(&ib.end)) {
            return Ok(None);
        }
        if self.range_size(a)?.is_zero() {
            return Ok(Some(self.empty_set()));
        }
        let mx = self.py_max(&ib.start, &self.set_inf(a)?)?;
        let mut start = self.func(Func::Ceiling, &[mx])?;
        if !self.set_in(b, &start)? {
            start = self.add([start, self.one()])?;
        }
        let mn = self.py_min(&ib.end, &self.set_sup(a)?)?;
        let mut end = self.func(Func::Floor, &[mn])?;
        if !self.set_in(b, &end)? {
            end = self.sub_(&end, &self.one());
        }
        let r = self.range_new(&[start, self.add([end, self.one()])?, self.one()])?;
        self.range_intersect_range(a, &r)
    }
    fn py_max(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::install();
        let gt = self.rel_truth(&self.relational(Compound::StrictGreaterThan, b, a)?)?;
        Ok(if gt { b.clone() } else { a.clone() })
    }
    fn py_min(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        crate::install();
        let lt = self.rel_truth(&self.relational(Compound::StrictLessThan, b, a)?)?;
        Ok(if lt { b.clone() } else { a.clone() })
    }
    fn range_intersect_range(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let num = |e: &Expr| crate::assume::is_number(e);
        if !(a.args().iter().all(num) && b.args().iter().all(num)) {
            return Ok(None);
        }
        let empty = Ok(Some(self.empty_set()));
        if !self.range_nonnull(b)? || !self.range_nonnull(a)? {
            return empty;
        }
        if self.rel_truth(&self.relational(
            Compound::StrictLessThan,
            &self.set_sup(b)?,
            &self.set_inf(a)?,
        )?)? {
            return empty;
        }
        if self.rel_truth(&self.relational(
            Compound::StrictGreaterThan,
            &self.set_inf(b)?,
            &self.set_sup(a)?,
        )?)? {
            return empty;
        }
        let mut r1 = a.clone();
        if infinite(&r1.args()[0]) {
            r1 = self.range_reversed(&r1)?;
        }
        let mut r2 = b.clone();
        if infinite(&r2.args()[0]) {
            r2 = self.range_reversed(&r2)?;
        }
        if infinite(&r1.args()[0]) {
            return Ok(Some(b.clone()));
        }
        if infinite(&r2.args()[0]) {
            return Ok(Some(a.clone()));
        }
        let int = |e: &Expr| -> Result<Integer> {
            match e.as_number() {
                Some(crate::number::Number::Integer(i)) => Ok(i.clone()),
                _ => Err(Error::Unsupported("Range with non-integer values".into())),
            }
        };
        // diop_linear(r1.start + a*r1.step - r2.start - b*r2.step)
        let (s1, st1) = (int(&r1.args()[0])?, int(&r1.args()[2])?);
        let (s2, st2) = (int(&r2.args()[0])?, int(&r2.args()[2])?);
        let Some(a0) = diop_linear_a0(&st1, &st2.neg(), &s2.sub(&s1)) else {
            return empty;
        };
        let c = self.integer(s1.add(&a0.mul(&st1)));
        let step = {
            let g = st1.gcd(&st2);
            self.integer(st1.mul(&st2).div_mod_floor(&g).0.abs())
        };
        let Some(p1) = self.first_finite_point(&r1, &c, &step)? else {
            return empty;
        };
        let Some(p2) = self.first_finite_point(&r2, &c, &step)? else {
            return empty;
        };
        let mut u1 = self.updated_range(a, &p1, &step)?;
        let mut u2 = self.updated_range(b, &p2, &step)?;
        if facts(&u1.args()[2]).negative() == Some(true) {
            u1 = self.range_reversed(&u1)?;
        }
        if facts(&u2.args()[2]).negative() == Some(true) {
            u2 = self.range_reversed(&u2)?;
        }
        let start = self.py_max(&u1.args()[0], &u2.args()[0])?;
        let stop = self.py_min(&u1.args()[1], &u2.args()[1])?;
        self.range_new(&[start, stop, step]).map(Some)
    }
    fn sign(&self, e: &Expr) -> Result<Expr> {
        self.func(Func::Sign, std::slice::from_ref(e))
    }
    fn first_finite_point(&self, r1: &Expr, c: &Expr, step: &Expr) -> Result<Option<Expr>> {
        let start = &r1.args()[0];
        if c == start {
            return Ok(Some(c.clone()));
        }
        let st = self.mul([self.sign(&self.sub_(start, c))?, step.clone()])?;
        let rr = self.range_new(&[
            c.clone(),
            self.add([start.clone(), st.clone()])?,
            st.clone(),
        ])?;
        let mut s1 = self.range_getitem(&rr, -1)?;
        if s1 != *start && self.sign(&r1.args()[2])? != self.sign(&st)? {
            s1 = self.sub_(&s1, &st);
        }
        if !self.set_in(r1, &s1)? {
            return Ok(None);
        }
        Ok(Some(s1))
    }
    fn updated_range(&self, r: &Expr, first: &Expr, step: &Expr) -> Result<Expr> {
        let st = self.mul([self.sign(&r.args()[2])?, step.clone()])?;
        if facts(&r.args()[0]).finite() == Some(true) {
            self.range_new(&[first.clone(), r.args()[1].clone(), st])
        } else {
            self.range_new(&[
                r.args()[0].clone(),
                self.add([first.clone(), st.clone()])?,
                st,
            ])
        }
    }
}

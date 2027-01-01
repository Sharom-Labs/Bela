//! `piecewise_fold`, the folding of a `Piecewise` out of an
//! `ExprCondPair` condition, and `Piecewise._eval_rewrite_as_ITE`.
//!
//! Ported from SymPy 1.14 (`sympy/functions/elementary/piecewise.py`).
//! The rewrite as `ITE` uses `as_set` of the conditions to see whether
//! they cover the reals.
//!
//! TODO, the rest of piecewise.py: NumPy's printing of an `ITE`
//! condition and the rewrite as `KroneckerDelta`. The set-based methods
//! are in `pwintervals.rs` and `piecewise_simplify` in `pwsimp.rs`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use super::piecewise::pair;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprSet;
use crate::order::{ordered, sympy_args};
use crate::traverse::post_order;

fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

/// `e.has(Piecewise)`.
pub fn has_piecewise(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_piecewise)
}

fn pairs_of(pw: &Expr) -> Vec<(Expr, Expr)> {
    pw.args()
        .iter()
        .map(|p| {
            let (e, c) = pair(p).expect("pairs");
            (e.clone(), c.clone())
        })
        .collect()
}

impl Context {
    /// The outermost `Piecewise` functions of `e` that can be folded out of it.
    /// One whose conditions have the variable of an integral or a sum around it
    /// has no meaning outside of that.
    fn foldable_piecewise(&self, e: &Expr) -> Result<Vec<Expr>> {
        let mut found = vec![];
        if !has_piecewise(e) {
            return Ok(found);
        }
        let mut seen = ExprSet::default();
        let mut stack = vec![e.clone()];
        while let Some(e) = stack.pop() {
            if !seen.insert(e.clone()) {
                continue;
            }
            if is_piecewise(&e) {
                found.push(e);
            } else if !self.binds_a_condition(&e)? {
                stack.extend(e.args().iter().cloned());
            }
        }
        Ok(found)
    }

    /// Whether a condition of a `Piecewise` in `e` has a variable that `e`
    /// binds, such as `y` in `Integral(Piecewise((1, y < x), (0, True)), (y, 0, 1))`.
    fn binds_a_condition(&self, e: &Expr) -> Result<bool> {
        let bound = self.bound_variables(e)?;
        Ok(!bound.is_empty()
            && post_order(std::slice::from_ref(e)).iter().any(|n| {
                is_piecewise(n)
                    && pairs_of(n).iter().any(|(_, condition)| {
                        let free = self.free_symbols(condition);
                        bound.iter().any(|x| free.contains(x))
                    })
            }))
    }

    // -- the rewrite as ITE -------------------------------------------------

    /// `Piecewise._eval_rewrite_as_ITE(*args)`.
    #[allow(clippy::needless_range_loop)]
    pub(crate) fn piecewise_as_ite(&self, args: &[Expr]) -> Result<Expr> {
        let mut pairs: Vec<(Expr, Expr)> = args
            .iter()
            .map(|p| {
                let (e, c) = pair(p).expect("pairs");
                (e.clone(), c.clone())
            })
            .collect();
        let default = pairs.iter().any(|(_, c)| is_true(c));
        let uncovered = |condition: &Expr| {
            Error::NotImplemented(crate::error_text::filldedent(&format!(
                "A method to determine whether a multivariate conditional is \
                 consistent with a complete coverage of all variables has not \
                 been implemented so the rewrite is being stopped after \
                 encountering `{condition}`. This error would not occur if a default \
                 expression like `(foo, True)` were given."
            )))
        };
        let mut byfree: Vec<(Expr, Expr)> = vec![];
        let mut end = None;
        for i in 0..pairs.len() {
            let (b, c) = pairs[i].clone();
            if !super::logic::is_boolean(&b) && !is_true(&b) && !b.is_one() {
                return Err(Error::Type(format!(
                    "\nExpecting Boolean or bool but got `{}`",
                    crate::order::class_name(&b)
                )));
            }
            if is_true(&c) {
                end = Some(i);
                break;
            }
            let subs = match c.node() {
                Node::Compound(Compound::Or, a) => a.to_vec(),
                _ => vec![c.clone()],
            };
            let mut collapsed = false;
            for sc in &subs {
                let mut free: Vec<Expr> = self.free_symbols(sc).into_iter().collect();
                ordered(&mut free);
                let Some(x) = free.first().cloned() else {
                    // A condition like `f(2) > 0` covers no set of values.
                    if default {
                        continue;
                    }
                    return Err(uncovered(sc));
                };
                if !byfree.iter().any(|(s, _)| *s == x) {
                    byfree.push((x.clone(), self.empty_set()));
                }
                match self.as_set(sc) {
                    Ok(set) => {
                        let slot = byfree.iter_mut().find(|(s, _)| *s == x).expect("slot");
                        slot.1 = self.union2(&slot.1, &set)?;
                    }
                    // SymPy raises NotImplementedError for relationals with
                    // periodic solutions (unless the set is trivial, which
                    // bela does not decide: it treats them all so, as before)
                    Err(Error::NotImplemented(_)) | Err(Error::Unsupported(_))
                        if self.as_set_periodic(sc) =>
                    {
                        if !default {
                            return Err(Error::Unsupported(format!("as_set of {sc}")));
                        }
                    }
                    Err(Error::NotImplemented(_)) => {
                        if !default {
                            return Err(uncovered(sc));
                        }
                    }
                    Err(e) => return Err(e),
                }
                let full = byfree.iter().any(|(s, set)| {
                    *s == x
                        && (matches!(set.node(), Node::Compound(Compound::UniversalSet, _))
                            || self.is_reals(set))
                });
                if full {
                    pairs[i].1 = self.boolean(true);
                    collapsed = true;
                    break;
                }
            }
            if collapsed {
                end = Some(i);
                break;
            }
        }
        let Some(i) = end else {
            return Err(Error::InvalidArgument(
                "\nConditions must cover all reals or a final default condition `(foo,\nTrue)` must be given."
                    .into(),
            ));
        };
        let mut last = pairs[i].0.clone();
        for (a, c) in pairs[..i].iter().rev() {
            last = self.ite(c, a, &last)?;
        }
        self.canonical_relationals(&last)
    }

    /// `_canonical(cond)`: every relational in `cond` canonical.
    pub fn canonical_relationals(&self, e: &Expr) -> Result<Expr> {
        match e.node() {
            Node::Compound(k, _) if k.is_relational() => self.rel_canonical(e),
            _ => {
                let args = e.args();
                if args.is_empty() {
                    return Ok(e.clone());
                }
                let new: Vec<Expr> = args
                    .iter()
                    .map(|a| self.canonical_relationals(a))
                    .collect::<Result<_>>()?;
                if new.as_slice() == args {
                    Ok(e.clone())
                } else {
                    self.rebuild(e.node(), new)
                }
            }
        }
    }

    // -- ExprCondPair and piecewise_fold --------------------------------------

    /// The condition of `ExprCondPair(expr, cond)`: a `Piecewise` in it is
    /// folded out and the result written with `ITE`.
    pub fn expr_cond(&self, c: &Expr) -> Result<Expr> {
        self.check(c)?;
        // ExprCondPair tests equality to Python True/False before folding.
        // Float zeros/ones are not equal to those exact Boolean atoms.
        if let Some(crate::number::Number::Integer(i)) = c.as_number() {
            if i.is_zero() || i.is_one() {
                return Ok(self.boolean(i.is_one()));
            }
        }
        let mut f = if has_piecewise(c) {
            self.piecewise_fold(c, Some(true))?
        } else {
            c.clone()
        };
        if is_piecewise(&f) {
            f = self.rewrite(&f, crate::rewrite::Target::ITE)?;
        }
        if !super::logic::is_boolean(&f) {
            return Err(Error::Type(format!(
                "\nSecond argument must be a Boolean, not `{}`",
                crate::order::class_name(&f),
            )));
        }
        Ok(f)
    }

    /// `Piecewise(*pairs, evaluate=evaluate)` with each condition through
    /// `ExprCondPair`.
    pub fn piecewise_new(&self, pairs: Vec<(Expr, Expr)>, evaluate: bool) -> Result<Expr> {
        let pairs = pairs
            .into_iter()
            .map(|(e, c)| Ok((e, self.expr_cond(&c)?)))
            .collect::<Result<Vec<_>>>()?;
        let r = self.piecewise(pairs, evaluate);
        if let Some(err) = super::func::take_eval_error() {
            return Err(err);
        }
        Ok(r)
    }

    /// The condition under which a `Piecewise` with the pairs `inner`, inside
    /// of another one under `outer`, has no value: there the pairs after it
    /// don't count. `None` where the conditions are seen to cover `outer`.
    fn piecewise_gap(&self, inner: &[(Expr, Expr)], outer: &Expr) -> Result<Option<Expr>> {
        let covered = self.and_or(false, inner.iter().map(|(_, c)| c.clone()).collect())?;
        if is_true(&covered) {
            return Ok(None);
        }
        let rest = self.and_or(true, vec![self.not(&covered)?, outer.clone()])?;
        if matches!(rest.node(), Node::Special(Special::False)) {
            return Ok(None);
        }
        // Three or more conditions can cover the line without `Or` seeing it.
        if self.free_symbols(&rest).len() == 1
            && self.as_set(&rest).is_ok_and(|set| set == self.empty_set())
        {
            return Ok(None);
        }
        // The pairs of `inner` come first, so `outer` alone says the rest.
        Ok(Some(outer.clone()))
    }

    /// `piecewise_fold(expr, evaluate)`: `None` is SymPy's
    /// `evaluate=None`, which only drops repeated conditions.
    pub fn piecewise_fold(&self, e: &Expr, evaluate: Option<bool>) -> Result<Expr> {
        self.check(e)?;
        if !has_piecewise(e) || !is_piecewise(e) && self.binds_a_condition(e)? {
            return Ok(e.clone());
        }
        let mut new_args: Vec<(Expr, Expr)> = vec![];
        if is_piecewise(e) {
            let pairs = pairs_of(e);
            let count = pairs.len();
            for (position, (ei, c)) in pairs.into_iter().enumerate() {
                let ei = if is_piecewise(&ei) {
                    ei
                } else {
                    self.piecewise_fold(&ei, Some(true))?
                };
                let c = if matches!(c.node(), Node::Compound(Compound::ITE, _)) {
                    let nnf = self.to_nnf(&c)?;
                    self.simplify_logic(&nnf, Some(true), true, false, None)?
                } else {
                    c
                };
                if is_piecewise(&ei) {
                    let inner = pairs_of(&ei);
                    let gap = if position + 1 < count {
                        self.piecewise_gap(&inner, &c)?
                    } else {
                        None
                    };
                    for (ej, cj) in inner {
                        let ej = self.piecewise_fold(&ej, Some(true))?;
                        new_args.push((ej, self.and_or(true, vec![cj, c.clone()])?));
                    }
                    // A pair that has this condition already leaves no gap, and
                    // repeating the condition would move that pair back.
                    if let Some(gap) = gap
                        && !new_args.iter().any(|(_, seen)| *seen == gap)
                    {
                        new_args.push((self.special(Special::NaN), gap));
                    }
                } else {
                    new_args.push((ei, c));
                }
            }
        } else {
            let all = sympy_args(e);
            // (a noncommutative product keeps its order)
            let commutative_op = matches!(e.node(), Node::Add(_))
                || (matches!(e.node(), Node::Mul(_)) && crate::assume::commutes(e));
            let args: Vec<Expr> = if commutative_op {
                let (p, mut args): (Vec<Expr>, Vec<Expr>) = all.into_iter().partition(is_piecewise);
                // sift by the conditions
                let mut pc: Vec<(Expr, Vec<Expr>)> = vec![];
                for x in p {
                    let conds: Vec<Expr> = pairs_of(&x).into_iter().map(|(_, c)| c).collect();
                    let key = self.tuple_(conds);
                    match pc.iter_mut().find(|(k, _)| *k == key) {
                        Some(slot) => slot.1.push(x),
                        None => pc.push((key, vec![x])),
                    }
                }
                let mut keys: Vec<Expr> = pc.iter().map(|(k, _)| k.clone()).collect();
                ordered(&mut keys);
                for k in keys {
                    let group = pc.iter().find(|(k2, _)| *k2 == k).expect("key").1.clone();
                    if group.len() > 1 {
                        // The conditions are the same: combine the
                        // expressions condition by condition.
                        let pargs: Vec<Vec<(Expr, Expr)>> = group.iter().map(pairs_of).collect();
                        let n = pargs[0].len();
                        let mut collected = vec![];
                        for i in 0..n {
                            let es: Vec<Expr> = pargs.iter().map(|a| a[i].0.clone()).collect();
                            collected.push((self.rebuild(e.node(), es)?, pargs[0][i].1.clone()));
                        }
                        args.push(self.piecewise_new(collected, false)?);
                        continue;
                    }
                    args.extend(group);
                }
                args
            } else {
                all
            };
            let folded: Vec<Expr> = args
                .iter()
                .map(|a| self.piecewise_fold(a, Some(true)))
                .collect::<Result<_>>()?;
            let options: Vec<Vec<(Expr, Expr)>> = folded
                .iter()
                .map(|f| {
                    if is_piecewise(f) {
                        pairs_of(f)
                    } else {
                        vec![(f.clone(), self.boolean(true))]
                    }
                })
                .collect();
            // itertools.product
            let mut idx = vec![0usize; options.len()];
            'outer: loop {
                let es: Vec<Expr> = idx
                    .iter()
                    .zip(&options)
                    .map(|(&i, o)| o[i].0.clone())
                    .collect();
                let cs: Vec<Expr> = idx
                    .iter()
                    .zip(&options)
                    .map(|(&i, o)| o[i].1.clone())
                    .collect();
                new_args.push((self.rebuild(e.node(), es)?, self.and_or(true, cs)?));
                let mut j = options.len();
                loop {
                    if j == 0 {
                        break 'outer;
                    }
                    j -= 1;
                    idx[j] += 1;
                    if idx[j] < options[j].len() {
                        break;
                    }
                    idx[j] = 0;
                }
            }
        }
        if evaluate.is_none() {
            // `reversed([(e, c) for c, e in {c: e for e, c in
            // reversed(new_args)}.items()])`: each condition once, where
            // it last appears, with the expression of its first.
            let mut out: Vec<(Expr, Expr)> = vec![];
            for (i, (_, c)) in new_args.iter().enumerate() {
                if new_args[i + 1..].iter().any(|(_, c2)| c2 == c) {
                    continue;
                }
                let first = new_args.iter().find(|(_, c2)| c2 == c).expect("first");
                out.push((first.0.clone(), c.clone()));
            }
            new_args = out;
        }
        let rv = self.piecewise_new(new_args, evaluate == Some(true))?;
        if evaluate.is_none() && is_piecewise(&rv) {
            if let [p] = rv.args() {
                let (x, c) = pair(p).expect("pair");
                if is_true(c) {
                    return Ok(x.clone());
                }
            }
        }
        for p in self.foldable_piecewise(&rv)? {
            for (x, _) in pairs_of(&p) {
                if !self.foldable_piecewise(&x)?.is_empty() {
                    return self.piecewise_fold(&rv, Some(true));
                }
            }
        }
        Ok(rv)
    }
}

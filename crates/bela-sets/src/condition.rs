//! `ConditionSet(sym, condition, base_set)` (`sympy/sets/conditionset.py`),
//! over a symbol or a (nested) tuple of them.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{fuzzy_bool, is_false, is_finiteset, is_set, is_true, set_kind};
pub use crate::build::set_support::flat_symbols;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::hash::{ExprMap, ExprSet};

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

/// Whether two signatures have the same shape (SymPy compares
/// `ConditionSet(s, Eq(adummy, 0)).as_dummy().sym`, in which each symbol
/// becomes a canonical one).
fn same_signature(a: &Expr, b: &Expr) -> bool {
    match (is_tuple(a), is_tuple(b)) {
        (false, false) => true,
        (true, true) => {
            a.args().len() == b.args().len()
                && a.args()
                    .iter()
                    .zip(b.args())
                    .all(|(x, y)| same_signature(x, y))
        }
        _ => false,
    }
}

/// `ok_sig(a, b)` of `ConditionSet._contains`: `b` has the tuple shape of
/// the signature `a`.
fn ok_sig(a: &Expr, b: &Expr) -> bool {
    match (is_tuple(a), is_tuple(b)) {
        (false, false) => true,
        (true, true) => {
            a.args().len() == b.args().len()
                && a.args().iter().zip(b.args()).all(|(x, y)| ok_sig(x, y))
        }
        _ => false,
    }
}

/// `a.is_symbol`, which `Lambda` requires of its signature's items.
fn lambda_symbol(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Symbol(_) | Node::Compound(Compound::BaseScalar, _)
    ) || crate::matrix_node::is_symbol_like(e)
}

/// `str(Lambda(signature, body))`.
fn lambda_str(signature: &Expr, body: &Expr) -> String {
    let pars = signature.args();
    let sig = if pars.len() == 1 { &pars[0] } else { signature };
    format!(
        "Lambda({}, {})",
        crate::display::to_str(sig),
        crate::display::to_str(body)
    )
}

/// `Lambda._check_signature`: SymPy's `BadSignatureError`.
fn check_lambda_signature(signature: &Expr) -> Result<()> {
    let mut seen = ExprSet::default();
    for v in flat_symbols(signature) {
        if !lambda_symbol(&v) {
            return Err(Error::BadSignature(format!(
                "Lambda signature should be only tuples and symbols, not {v}"
            )));
        }
        if !seen.insert(v.clone()) {
            return Err(Error::BadSignature(format!("Duplicate symbol {v}")));
        }
    }
    Ok(())
}

/// The substitution of `Lambda(signature, body)(*args)` (its
/// `_match_signature`), with SymPy's `BadArgumentsError`.
fn check_lambda_arity(signature: &Expr, body: &Expr, given: usize) -> Result<()> {
    let n = signature.args().len();
    if n != given {
        return Err(Error::BadArguments(format!(
            "{} takes exactly {n} argument{} ({} given)",
            lambda_str(signature, body),
            if n == 1 { "" } else { "s" },
            given
        )));
    }
    Ok(())
}

fn lambda_map(signature: &Expr, body: &Expr, args: &[Expr]) -> Result<ExprMap<Expr>> {
    check_lambda_arity(signature, body, args.len())?;
    let pars = signature.args();
    fn rmatch(pars: &[Expr], args: &[Expr], map: &mut ExprMap<Expr>) -> Result<()> {
        for (p, a) in pars.iter().zip(args) {
            if is_tuple(p) {
                if !is_tuple(a) || p.args().len() != a.args().len() {
                    return Err(Error::BadArguments(format!("Can't match {a} and {p}")));
                }
                rmatch(p.args(), a.args(), map)?;
            } else {
                map.insert(p.clone(), a.clone());
            }
        }
        Ok(())
    }
    let mut map = ExprMap::default();
    rmatch(pars, args, &mut map)?;
    Ok(map)
}

/// The base set of `ConditionSet(x, condition, base)` when the condition is
/// one on parameters only (free of `x`); any other set unchanged. A change of
/// variables uses this: with `tau = log(t)` by definition, the solution
/// `{exp(tau)}` needs no condition that `tau` is a value of `log`.
pub fn parameter_base(c: &crate::Context, set: &Expr) -> Expr {
    match set.node() {
        Node::Compound(Compound::ConditionSet, args)
            if !c.free_symbols(&args[1]).contains(&args[0]) =>
        {
            args[2].clone()
        }
        _ => set.clone(),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ConditionContext {
    /// A set given as the condition: `And(*(Eq(lhs, 0) for lhs in
    /// condition))`, as `ConditionSet` (deprecatedly) reads it.
    fn condition_set_set_condition(&self, condition: &Expr) -> Result<Expr>;
    /// `ConditionSet.__new__(sym, condition, base_set)`.
    fn condition_set(&self, sym: &Expr, condition: &Expr, base_set: &Expr) -> Result<Expr>;
    /// `ConditionSet.as_relational(other)`.
    /// Check the Lambda call shape before runtime argument coercion.
    fn condition_set_relational_check(&self, s: &Expr, given: usize) -> Result<()>;
    /// Apply the condition Lambda independently of base-set membership.
    /// A runtime-aware caller can retain the original membership operand.
    fn condition_set_relational_apply(&self, s: &Expr, args: &[Expr]) -> Result<Expr>;
}

impl ConditionContext for crate::Context {
    fn condition_set_set_condition(&self, condition: &Expr) -> Result<Expr> {
        crate::install();
        let eqs = self
            .elements(condition)
            .iter()
            .map(|lhs| self.relational(Compound::Equality, lhs, &self.zero()))
            .collect::<Result<Vec<_>>>()?;
        self.and_or(true, eqs)
    }
    fn condition_set(&self, sym: &Expr, condition: &Expr, base_set: &Expr) -> Result<Expr> {
        crate::install();
        self.check_all([sym, condition, base_set])?;
        let flat = flat_symbols(sym);
        let mut seen = ExprSet::default();
        if !flat.iter().all(|s| seen.insert(s.clone())) {
            return Err(Error::BadSignature("Duplicate symbols detected".into()));
        }
        if !is_set(base_set) {
            return Err(Error::Type(format!(
                "base set should be a Set object, not {base_set}"
            )));
        }
        let condition = if is_finiteset(condition) {
            self.condition_set_set_condition(condition)?
        } else {
            condition.clone()
        };
        let mut condition = self.as_boolean(&condition)?;
        let mut base_set = base_set.clone();
        let mut sym = sym.clone();
        if is_true(&condition) {
            return Ok(base_set);
        }
        if is_false(&condition)
            || set_kind(&base_set) == Some(Compound::EmptySet)
            || (set_kind(&base_set) == Some(Compound::Range)
                && self.set_is_empty(&base_set)? == Some(true))
        {
            return Ok(self.empty_set());
        }
        for i in &flat {
            if !self.diff_wrt(i)? {
                return Err(Error::InvalidArgument(format!("`{i}` is not symbol-like")));
            }
        }
        if is_false(&self.set_contains(&base_set, &sym)?) {
            return Err(Error::Type(format!(
                "sym `{sym}` is not in base_set `{base_set}`"
            )));
        }
        let mut know = None;
        if is_finiteset(&base_set) {
            let (mut t, mut none) = (vec![], vec![]);
            for e in self.elements(&base_set).to_vec() {
                match fuzzy_bool(&self.subs(&condition, &sym, &e)?) {
                    Some(true) => t.push(e),
                    None => none.push(e),
                    Some(false) => {}
                }
            }
            if none.is_empty() {
                return self.finite_set(t, true);
            }
            know = Some(self.finite_set(t, true)?);
            base_set = self.finite_set(none, true)?;
        }
        if let Node::Compound(Compound::ConditionSet, a) = base_set.node() {
            let (s, c, b) = (a[0].clone(), a[1].clone(), a[2].clone());
            if !same_signature(&sym, &s) {
                return Err(Error::BadSignature(
                    "sym does not match sym of base set".into(),
                ));
            }
            let pairs: Vec<(Expr, Expr)> = flat_symbols(&sym)
                .into_iter()
                .zip(flat_symbols(&s))
                .collect();
            let meets = |x: &Expr, y: &Expr| {
                let fy = self.free_symbols(y);
                self.free_symbols(x).iter().any(|v| fy.contains(v))
            };
            if s == sym {
                condition = self.and_or(true, vec![condition, c])?;
                base_set = b;
            } else if !meets(&c, &sym) {
                let reps: ExprMap<Expr> = pairs.into_iter().map(|(k, v)| (v, k)).collect();
                let c2 = self.xreplace_one(&c, &reps);
                condition = self.and_or(true, vec![condition, c2])?;
                base_set = b;
            } else if !meets(&condition, &s) {
                let reps: ExprMap<Expr> = pairs.into_iter().collect();
                sym = self.xreplace_one(&sym, &reps);
                let c2 = self.xreplace_one(&condition, &reps);
                condition = self.and_or(true, vec![c2, c])?;
                base_set = b;
            }
        }
        if let Node::Compound(Compound::Contains, a) = condition.node()
            && sym == a[0]
            && is_set(&a[1])
        {
            return self.intersect2(&a[1], &base_set);
        }
        let rv = self.set_raw(Compound::ConditionSet, vec![sym, condition, base_set]);
        match know {
            None => Ok(rv),
            Some(k) => self.union2(&k, &rv),
        }
    }
    fn condition_set_relational_check(&self, s: &Expr, given: usize) -> Result<()> {
        crate::install();
        let a = s.args();
        let sig = if is_tuple(&a[0]) {
            a[0].clone()
        } else {
            self.tuple_(vec![a[0].clone()])
        };
        check_lambda_signature(&sig)?;
        check_lambda_arity(&sig, &a[1], given)
    }
    fn condition_set_relational_apply(&self, s: &Expr, args: &[Expr]) -> Result<Expr> {
        crate::install();
        let a = s.args();
        let sig = if is_tuple(&a[0]) {
            a[0].clone()
        } else {
            self.tuple_(vec![a[0].clone()])
        };
        check_lambda_signature(&sig)?;
        let map = lambda_map(&sig, &a[1], args)?;
        self.apply_condition(&a[1], map)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ConditionContextInternal {
    /// `ConditionSet._contains(other)`.
    fn condition_set_contains(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// The condition `e` with its variables replaced as `map` says,
    /// reporting SymPy's errors from evaluation.
    fn apply_condition(&self, e: &Expr, map: ExprMap<Expr>) -> Result<Expr>;
    fn condition_set_relational(&self, s: &Expr, other: &Expr) -> Result<Expr>;
}

impl ConditionContextInternal for crate::Context {
    fn condition_set_contains(&self, s: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let a = s.args();
        if !ok_sig(&a[0], other) {
            return Ok(Some(self.boolean(false)));
        }
        let base_cond = self.contains_new(other, &a[2], true)?;
        if is_false(&base_cond) {
            return Ok(Some(base_cond));
        }
        // `Lambda((sym,), condition)(other)`, None when the call raises a
        // `TypeError`.
        let sig = self.tuple_(vec![a[0].clone()]);
        check_lambda_signature(&sig)?;
        let lambda_cond = match lambda_map(&sig, &a[1], std::slice::from_ref(other))
            .and_then(|m| self.apply_condition(&a[1], m))
        {
            Ok(c) => c,
            Err(Error::Type(_) | Error::RelationalTruth(_) | Error::BadArguments(_)) => {
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        self.and_or(true, vec![base_cond, lambda_cond]).map(Some)
    }
    fn apply_condition(&self, e: &Expr, map: ExprMap<Expr>) -> Result<Expr> {
        let pairs: Vec<(Expr, Expr)> = map.into_iter().collect();
        let r = self.replace_free(e, &pairs)?;
        if let Some(err) = crate::build::take_deferred_error() {
            return Err(err);
        }
        Ok(r)
    }
    fn condition_set_relational(&self, s: &Expr, other: &Expr) -> Result<Expr> {
        crate::install();
        let a = s.args();
        // `Lambda(sym, condition)`, called with `*other` for a tuple.
        let sig = if is_tuple(&a[0]) {
            a[0].clone()
        } else {
            self.tuple_(vec![a[0].clone()])
        };
        check_lambda_signature(&sig)?;
        let args = if is_tuple(&a[0]) {
            if !is_tuple(other) {
                return Err(Error::Type(format!(
                    "{} argument after * must be an iterable, not {}",
                    lambda_str(&sig, &a[1]),
                    crate::order::class_name(other)
                )));
            }
            other.args().to_vec()
        } else {
            vec![other.clone()]
        };
        let f = self.condition_set_relational_apply(s, &args)?;
        let b = self.set_contains(&a[2], other)?;
        self.and_or(true, vec![f, b])
    }
}

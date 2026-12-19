//! Calling-thread assumptions for the native API, separate from the dialect.
use std::cell::RefCell;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Once, Weak};

use bela_core::build::binder::Opened;
use bela_core::hash::ExprMap;
use bela_core::predicate::Pred;
use bela_core::set_node::{is_false, is_true};
use bela_core::{Compound, Context, Error, Expr, Node, Result};

use crate::prelude::RefineContext;

struct Frame {
    token: i64,
    owner: Expr,
    facts: Vec<Expr>,
}

/// Supplies validated execution-local host facts only when the engine needs them.
pub type ScopeReader = dyn Fn(&Context, &mut Vec<Expr>) -> Result<()> + Send + Sync;

struct Scopes {
    frames: Vec<Frame>,
    reader: Option<Weak<ScopeReader>>,
}

thread_local! {
    static SCOPES: RefCell<Scopes> = const { RefCell::new(Scopes { frames: Vec::new(), reader: None }) };
}

struct Lifecycle;
impl bela_core::ext::lifecycle::Subsystem for Lifecycle {
    fn state_at_default(&self) -> bool {
        SCOPES.with_borrow(|scopes| scopes.frames.is_empty())
    }
}

/// Share a reader among the thread's open host scopes. The thread holds only
/// a weak reference, so the last scope's exit disables the callback.
pub fn lease_reader(make: impl FnOnce() -> Arc<ScopeReader>) -> Arc<ScopeReader> {
    SCOPES.with_borrow_mut(|scopes| {
        if let Some(reader) = scopes.reader.as_ref().and_then(Weak::upgrade) {
            return reader;
        }
        let reader = make();
        scopes.reader = Some(Arc::downgrade(&reader));
        reader
    })
}

fn active(c: &Context) -> Result<Vec<Expr>> {
    let (mut facts, reader) = SCOPES.with_borrow(|scopes| {
        let facts = scopes
            .frames
            .iter()
            .filter(|f| c.owns(&f.owner))
            .flat_map(|f| f.facts.iter().cloned())
            .collect();
        (facts, scopes.reader.as_ref().and_then(Weak::upgrade))
    });
    // The reader may re-enter the host; don't hold the thread-local borrow.
    if let Some(reader) = reader {
        reader(c, &mut facts)?;
    }
    Ok(facts)
}

/// Verify that the expression already is a symbolic condition. Do not
/// coerce an integer, a scalar symbol or a host object's truth value.
pub fn require_condition(c: &Context, e: &Expr) -> Result<()> {
    c.check(e)?;
    if bela_core::kind::kind(e) == bela_core::kind::Kind::Boolean && !e.needs_host() {
        return Ok(());
    }
    Err(Error::Type(
        "expected a symbolic condition; use a.equal_to(b) or a.not_equal_to(b) for symbolic equality"
            .into(),
    ))
}

/// Construct a native ordering condition. Explicit numeric atoms are
/// compared exactly; a symbolic comparison is not decided from an evalf
/// approximation. Callers can pass the returned condition to `ask`.
pub fn ordering(c: &Context, kind: Compound, lhs: &Expr, rhs: &Expr) -> Result<Expr> {
    use std::cmp::Ordering;
    use bela_core::Special;
    use bela_core::assume::facts;
    use bela_core::build::logic::is_expr;

    c.check_all([lhs, rhs])?;
    for operand in [lhs, rhs] {
        if matches!(operand.node(), Node::Special(Special::NaN)) {
            return Err(Error::Type("cannot order NaN".into()));
        }
        if !is_expr(operand) || facts(operand).extended_real() == Some(false) {
            return Err(Error::Type(format!("cannot order {operand}")));
        }
    }
    let numeric = match (lhs.as_number(), rhs.as_number()) {
        (Some(a), Some(b)) => Some(a.cmp_value(b)),
        _ => match (lhs.node(), rhs.node()) {
            (Node::Special(Special::Infinity), Node::Special(Special::Infinity))
            | (
                Node::Special(Special::NegativeInfinity),
                Node::Special(Special::NegativeInfinity),
            ) => Some(Ordering::Equal),
            (
                Node::Special(Special::NegativeInfinity),
                Node::Special(Special::Infinity) | Node::Number(_),
            )
            | (Node::Number(_), Node::Special(Special::Infinity)) => Some(Ordering::Less),
            (
                Node::Special(Special::Infinity),
                Node::Special(Special::NegativeInfinity) | Node::Number(_),
            )
            | (Node::Number(_), Node::Special(Special::NegativeInfinity)) => {
                Some(Ordering::Greater)
            }
            _ => None,
        },
    };
    if let Some(order) = numeric {
        let holds = match kind {
            Compound::StrictLessThan => order.is_lt(),
            Compound::LessThan => order.is_le(),
            Compound::StrictGreaterThan => order.is_gt(),
            Compound::GreaterThan => order.is_ge(),
            _ => return Err(Error::Type("expected an ordering operation".into())),
        };
        return Ok(c.boolean(holds));
    }
    c.logic_unevaluated(kind, vec![lhs.clone(), rhs.clone()])
}

/// Prove that a symbolic expression is different from a numeric literal.
/// A proof of equality is not a numeric key: it can depend on assumptions,
/// whereas a Python object's hash must remain stable.
pub fn provably_distinct_from_number(c: &Context, lhs: &Expr, rhs: &Expr) -> Result<bool> {
    use bela_core::kind::{Kind, kind};
    use bela_core::{
        Special,
        assume::{Fact, ask},
    };

    if matches!(lhs.node(), Node::Special(Special::ComplexInfinity))
        || matches!(
            kind(lhs),
            Kind::Boolean | Kind::Matrix | Kind::Set(_) | Kind::Tuple(_)
        )
        || (rhs.is_zero() && ask(lhs, Fact::Zero) == Some(false))
    {
        return Ok(true);
    }
    if lhs.needs_host() || rhs.needs_host() {
        return Ok(false);
    }
    let unequal = c.logic_unevaluated(Compound::Unequality, vec![lhs.clone(), rhs.clone()])?;
    Ok(ask_all(c, &[unequal])? == Some(true))
}

fn canonical(c: &Context, expr: &Expr) -> Result<Expr> {
    if let Node::Compound(k, xs) = expr.node()
        && k.is_relational()
    {
        return c.rel_canonical(&c.relational(*k, &xs[0], &xs[1])?);
    }
    Ok(expr.clone())
}

fn exact_rational(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(bela_core::Number::Integer(_) | bela_core::Number::Rational(_))
    )
}

/// The exact rational bounds of the declared domains of the symbols in
/// `roots`, as ordering facts (`1 <= u`, `u <= 2` for `u` in `[1, 2]`).
/// Endpoints of an interval keep its openness; other sets contribute their
/// infimum and supremum as weak bounds, which hold whether or not attained.
fn domain_bounds(c: &Context, roots: &[Expr]) -> Result<Vec<Expr>> {
    let mut bounds = Vec::new();
    for e in bela_core::traverse::post_order(roots) {
        let Node::Symbol(symbol) = e.node() else {
            continue;
        };
        let Some(domain) = symbol.declared_domain() else {
            continue;
        };
        // Bounds of a set with nonreal members say nothing about order.
        if bela_core::assume::facts(&e).real() != Some(true) {
            continue;
        }
        let (lower, upper) = if let Some(iv) = c.iv(domain) {
            ((Some(iv.start), iv.lo), (Some(iv.end), iv.ro))
        } else {
            (
                (c.set_inf(domain).ok(), false),
                (c.set_sup(domain).ok(), false),
            )
        };
        let kind = |strict| {
            if strict {
                Compound::StrictLessThan
            } else {
                Compound::LessThan
            }
        };
        if let (Some(lo), strict) = lower
            && exact_rational(&lo)
        {
            bounds.push(ordering(c, kind(strict), &lo, &e)?);
        }
        if let (Some(hi), strict) = upper
            && exact_rational(&hi)
        {
            bounds.push(ordering(c, kind(strict), &e, &hi)?);
        }
    }
    Ok(bounds)
}

/// Tighten an exact rational bound on a declared integer symbol before
/// handing it to the real-affine prover. Never round bounds on real symbols.
fn integer_bound(c: &Context, fact: &Expr) -> Result<Option<Expr>> {
    use super::affine::{Relation, compare};
    use bela_core::assume::{Fact, ask};

    let Some(cmp) = compare(fact) else {
        return Ok(None);
    };
    if !matches!(cmp.relation, Relation::Lt | Relation::Le) {
        return Ok(None);
    }
    let zero = c.zero();
    let (l, r) = (cmp.left.unwrap_or(&zero), cmp.right.unwrap_or(&zero));
    let integer_symbol =
        |x: &Expr| matches!(x.node(), Node::Symbol(_)) && ask(x, Fact::Integer) == Some(true);
    let exact = |x: &Expr| {
        x.as_number()
            .filter(|n| n.is_exact())
            .and_then(|n| n.to_big_rational())
    };
    let strict = cmp.relation == Relation::Lt;
    if integer_symbol(r)
        && let Some(q) = exact(l)
    {
        let bound = if strict {
            q.floor().to_integer() + 1
        } else {
            q.ceil().to_integer()
        };
        return ordering(c, Compound::LessThan, &c.integer(bound), r).map(Some);
    }
    if integer_symbol(l)
        && let Some(q) = exact(r)
    {
        let bound = if strict {
            q.ceil().to_integer() - 1
        } else {
            q.floor().to_integer()
        };
        return ordering(c, Compound::LessThan, l, &c.integer(bound)).map(Some);
    }
    Ok(None)
}

/// `b**k > 0` (or `>= 0`) for an exact rational exponent `k` follows from
/// `b > 0`, and then `b**k < 0` (or `<= 0`) is false. Real powers of a
/// positive base are positive whatever the exponent.
fn power_sign(c: &Context, q: &Expr, facts: &[Expr], depth: usize) -> Result<Option<bool>> {
    let Some((lo, hi, _)) = super::exp_order::order(q) else {
        return Ok(None);
    };
    let (power, positive_claim) = if lo.is_zero() {
        (hi, true)
    } else if hi.is_zero() {
        (lo, false)
    } else {
        return Ok(None);
    };
    let Node::Pow([base, exponent]) = power.node() else {
        return Ok(None);
    };
    if !exact_rational(exponent) {
        return Ok(None);
    }
    let Ok(base_positive) = ordering(c, Compound::StrictLessThan, &c.zero(), base) else {
        return Ok(None);
    };
    Ok((decide_at(c, &base_positive, facts, depth + 1)? == Some(true)).then_some(positive_claim))
}

/// Decide an ordinary symbolic condition without consulting mutable
/// compatibility assumptions or coercing an undecided condition to false.
fn decide(c: &Context, expr: &Expr, facts: &[Expr]) -> Result<Option<bool>> {
    decide_at(c, expr, facts, 0)
}

fn decide_at(c: &Context, expr: &Expr, facts: &[Expr], depth: usize) -> Result<Option<bool>> {
    let q = canonical(c, expr)?;
    if is_true(&q) || facts.contains(&q) {
        return Ok(Some(true));
    }
    if is_false(&q) {
        return Ok(Some(false));
    }
    let negated = canonical(c, &c.not(&q)?)?;
    if facts.contains(&negated) {
        return Ok(Some(false));
    }
    if depth < 4
        && let Some(answer) = power_sign(c, &q, facts, depth)?
    {
        return Ok(Some(answer));
    }
    let mut premises = facts.to_vec();
    let mut roots = facts.to_vec();
    roots.push(q.clone());
    for bound in domain_bounds(c, &roots)? {
        if !is_true(&bound) && !premises.contains(&bound) {
            premises.push(bound);
        }
    }
    for fact in facts {
        if let Some(bound) = integer_bound(c, fact)?
            && !is_true(&bound)
            && !premises.contains(&bound)
        {
            premises.push(bound);
        }
    }
    Ok(super::ask(&q, &premises).and_then(|proof| proof.replay()))
}

fn is_abs(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(bela_core::Func::Abs, _))
}

/// Replace `Abs(a)` by `a` or `-a` where the sign of `a` is decided. The
/// facts are about free symbols: the variable of a binder is another
/// variable, of which only its own declaration is known.
fn refine_abs(c: &Context, expr: &Expr, facts: &[Expr]) -> Result<Expr> {
    if !bela_core::traverse::has_node(expr, is_abs) {
        return Ok(expr.clone());
    }
    refine_abs_in(c, expr, facts, &mut ExprMap::default())
}

fn refine_abs_in(c: &Context, e: &Expr, facts: &[Expr], memo: &mut ExprMap<Expr>) -> Result<Expr> {
    if e.args().is_empty() {
        return Ok(e.clone());
    }
    if let Some(known) = memo.get(e) {
        return Ok(known.clone());
    }
    let refined = bela_core::recursion::nested(|| match Opened::open_hidden(e)? {
        Some(opened) => refine_abs_under(c, opened, facts),
        None => {
            let args = (e.args().iter())
                .map(|a| refine_abs_in(c, a, facts, memo))
                .collect::<Result<Vec<_>>>()?;
            if args.as_slice() == e.args() {
                Ok(e.clone())
            } else {
                c.rebuild(e.node(), args)
            }
        }
    })??;
    let refined = match refined.node() {
        Node::Func(bela_core::Func::Abs, args) => {
            abs_by_sign(c, &args[0], facts)?.unwrap_or(refined)
        }
        _ => refined,
    };
    memo.insert(e.clone(), refined.clone());
    Ok(refined)
}

/// [`refine_abs`] inside a binder.
fn refine_abs_under(c: &Context, opened: Opened, facts: &[Expr]) -> Result<Expr> {
    let mut known = facts.to_vec();
    for (variable, dummy) in opened.variables() {
        if variable != dummy {
            for bound in domain_bounds(c, std::slice::from_ref(variable))? {
                known.push(c.replace_free(&bound, &[(variable.clone(), dummy.clone())])?);
            }
        }
    }
    let mut memo = ExprMap::default();
    let parts = (opened.places())
        .map(|(part, variable)| {
            if variable {
                Ok(part)
            } else {
                refine_abs_in(c, &part, &known, &mut memo)
            }
        })
        .collect::<Result<_>>()?;
    opened.close(parts, &ExprMap::default())
}

/// `Abs(arg)` where the sign of `arg` is decided.
fn abs_by_sign(c: &Context, arg: &Expr, facts: &[Expr]) -> Result<Option<Expr>> {
    let zero = c.zero();
    let (Ok(nonnegative), Ok(nonpositive)) = (
        ordering(c, Compound::LessThan, &zero, arg),
        ordering(c, Compound::LessThan, arg, &zero),
    ) else {
        return Ok(None);
    };
    if decide(c, &nonnegative, facts)? == Some(true) {
        return Ok(Some(arg.clone()));
    }
    if decide(c, &nonpositive, facts)? == Some(true) {
        return c.neg(arg).map(Some);
    }
    Ok(None)
}

fn add_facts(c: &Context, facts: &mut Vec<Expr>, new: &[Expr]) -> Result<()> {
    // Admit the conjuncts in source order so conflicts name the assumption.
    check_facts(c, facts, new, |_| {})
}

fn check_facts(
    c: &Context,
    facts: &mut Vec<Expr>,
    new: &[Expr],
    mut record: impl FnMut(&Expr),
) -> Result<()> {
    let mut work: Vec<_> = new.iter().rev().collect();
    while let Some(e) = work.pop() {
        require_condition(c, e)?;
        if let Node::Compound(Compound::And, args) = e.node() {
            work.extend(args.iter().rev());
            continue;
        }
        if decide(c, e, facts)? == Some(false) {
            return Err(Error::InvalidArgument(format!(
                "contradictory assumption {e} under {}",
                c.and_or(true, facts.clone())?
            )));
        }
        let q = canonical(c, e)?;
        if !is_true(&q) {
            record(&q);
            if !facts.contains(&q) {
                facts.push(q);
            }
        }
    }
    Ok(())
}

/// Validate against the active facts, but return only the new scope's own
/// normalized facts. A duplicate must survive an out-of-order parent exit.
pub fn prepare_scope(c: &Context, conditions: &[Expr]) -> Result<Vec<Expr>> {
    let mut own = Vec::new();
    check_facts(c, &mut active(c)?, conditions, |fact| {
        if !own.contains(fact) {
            own.push(fact.clone());
        }
    })?;
    Ok(own)
}

/// Open a context-owned scope, only after all new facts have been validated.
pub fn enter(c: &Context, conditions: &[Expr]) -> Result<i64> {
    static REGISTER: Once = Once::new();
    static TOKEN: AtomicI64 = AtomicI64::new(1);
    REGISTER.call_once(|| bela_core::ext::lifecycle::register(&Lifecycle));
    let mut facts = active(c)?;
    let before = facts.len();
    add_facts(c, &mut facts, conditions)?;
    let token = TOKEN.fetch_add(1, Ordering::Relaxed);
    SCOPES.with_borrow_mut(|scopes| {
        scopes.frames.push(Frame {
            token,
            owner: c.zero(),
            facts: facts.split_off(before),
        })
    });
    Ok(token)
}

/// Close the innermost scope on the same thread and in the same context.
pub fn leave(c: &Context, token: i64) -> Result<()> {
    SCOPES.with_borrow_mut(|scopes| {
        let frames = &mut scopes.frames;
        let Some(index) = frames
            .iter()
            .rposition(|f| f.token == token && c.owns(&f.owner))
        else {
            return Err(Error::InvalidArgument(
                "assumption scopes must close in reverse order in their original context".into(),
            ));
        };
        let ordered = index + 1 == frames.len();
        // Diagnose the bad exit order without retaining facts from a scope
        // whose caller already tried to close it.
        frames.remove(index);
        if ordered {
            Ok(())
        } else {
            Err(Error::InvalidArgument(
                "assumption scopes must close in reverse order in their original context".into(),
            ))
        }
    })
}

pub fn ask_all(c: &Context, conditions: &[Expr]) -> Result<Option<bool>> {
    c.check_all(conditions)?;
    let facts = active(c)?;
    let mut known = true;
    for e in conditions {
        require_condition(c, e)?;
        match decide(c, e, &facts)? {
            Some(true) => (),
            Some(false) => return Ok(Some(false)),
            None => known = false,
        }
    }
    if known {
        Ok(Some(true))
    } else if conditions.len() > 1 {
        // The public argument list is a conjunction. Even if its parts
        // are individually undecided, their conjunction may be impossible.
        decide(
            c,
            &c.logic_unevaluated(Compound::And, conditions.to_vec())?,
            &facts,
        )
    } else {
        Ok(None)
    }
}

/// Feed the existing symbolic refinement kernel ordinary predicates that
/// follow directly from comparisons with zero, plus the original facts.
pub fn refine(c: &Context, expr: &Expr, conditions: &[Expr]) -> Result<Expr> {
    c.check(expr)?;
    let mut facts = active(c)?;
    add_facts(c, &mut facts, conditions)?;
    for e in facts.clone() {
        let Node::Compound(k, xs) = e.node() else {
            continue;
        };
        let [l, r] = xs.as_ref() else { continue };
        let (x, pred) = match (k, l.is_zero(), r.is_zero()) {
            (Compound::StrictLessThan | Compound::StrictGreaterThan, _, _) => {
                let (lo, hi) = if *k == Compound::StrictLessThan {
                    (l, r)
                } else {
                    (r, l)
                };
                if lo.is_zero() {
                    (hi, Pred::Positive)
                } else if hi.is_zero() {
                    (lo, Pred::Negative)
                } else {
                    continue;
                }
            }
            (Compound::Equality, true, _) => (r, Pred::Zero),
            (Compound::Equality, _, true) => (l, Pred::Zero),
            _ => continue,
        };
        facts.push(c.applied(&c.predicate(pred), std::slice::from_ref(x)));
    }
    let expr = if let Some((body, guard)) = super::holes::branch(expr) {
        match decide(c, guard, &facts)? {
            Some(true) => body,
            Some(false) => return Ok(c.special(bela_core::Special::NaN)),
            None => expr,
        }
    } else {
        expr
    };
    let expr = refine_abs(c, expr, &facts)?;
    let facts = c.and_or(true, facts)?;
    c.refine(&expr, &facts, &[])
}

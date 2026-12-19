//! Shared answers of the `ask` queries made within one top-level query.
//!
//! The handlers of one query ask the same nested questions many times (an
//! `is_eq` under assumptions asks `Q.real`, `Q.zero`, `Q.finite`, ... of
//! the same terms, and each of those asks again), and every unresolved
//! one runs the SAT solver. A query's answer depends only on its
//! proposition, assumptions, context and global assumptions (and the
//! thread's build settings), so within one top-level query each distinct
//! question is answered once.
//!
//! The memo lives only while a [`Scope`] is open, so nothing is kept
//! between queries (global assumptions and registered handlers may change
//! between them). As in the solver memos (`build::memo`), a query over an
//! instance of a user class is never memoized, a hit is not returned past
//! the recursion limit, and an answer is kept only when nothing cut its
//! computation short. The caller leaves the memo off while user code has
//! handlers for built-in predicates, since those need not be pure.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use super::cnf::{Cnf, Encoded};
use crate::build::memo::Setting;
use crate::expr::{Context, Expr};

type Key = (bool, Setting, Expr, Expr, Vec<Expr>, Vec<Expr>);

/// The class facts of an expression as one CNF, and the arguments of
/// their predicates.
type ClassFacts = (Cnf, BTreeSet<Expr>);

/// What one scope keeps: the answers, and the pure intermediate results
/// the SAT path recomputes for every query (the CNF of an expression,
/// the class facts of a subexpression; the encoded known facts are kept
/// longer, see [`known`]).
#[derive(Default)]
struct Data {
    answers: HashMap<Key, Option<bool>>,
    cnfs: HashMap<(Setting, Expr), Rc<Cnf>>,
    clsfacts: HashMap<(Setting, Expr), Rc<ClassFacts>>,
}

thread_local! {
    static MEMO: RefCell<(usize, Data)> = RefCell::new((0, Data::default()));
}

/// `f()`, kept in the open scope's `table` under `key` (computed afresh
/// with no scope open, or over an instance of a user class).
fn scoped<K: std::hash::Hash + Eq, V>(
    table: fn(&mut Data) -> &mut HashMap<K, Rc<V>>,
    key: impl FnOnce() -> K,
    impure: bool,
    f: impl FnOnce() -> crate::Result<V>,
) -> crate::Result<Rc<V>> {
    if impure || MEMO.with(|m| m.borrow().0 == 0) {
        return f().map(Rc::new);
    }
    let key = key();
    if let Some(hit) = MEMO.with(|m| table(&mut m.borrow_mut().1).get(&key).cloned()) {
        return Ok(hit);
    }
    let Some(stamp) = crate::build::func::eval_stamp() else {
        return f().map(Rc::new);
    };
    let v = Rc::new(f()?);
    if crate::build::func::eval_stamp() == Some(stamp) {
        MEMO.with(|m| table(&mut m.borrow_mut().1).insert(key, v.clone()));
    }
    Ok(v)
}

/// `assume_cnf(e)`, shared within the open scope.
pub(crate) fn cnf(
    c: &Context,
    e: &Expr,
    f: impl FnOnce() -> crate::Result<Cnf>,
) -> crate::Result<Rc<Cnf>> {
    scoped(
        |d| &mut d.cnfs,
        || (Setting::of(c), e.clone()),
        e.has_impure_opaque(),
        f,
    )
}

thread_local! {
    static KNOWN: RefCell<HashMap<(usize, u8), Rc<Encoded>>> = RefCell::new(HashMap::new());
}

/// The encoded known facts of group `which` (fixed tables of predicates),
/// kept per context until `clear_cache()`.
pub(crate) fn known(c: &Context, which: u8, f: impl FnOnce() -> Encoded) -> Rc<Encoded> {
    super::install();
    // The address of a context cannot be reused while an entry holds its
    // predicates (and so the context) alive.
    let key = (c.as_raw() as usize, which);
    if let Some(hit) = KNOWN.with(|m| m.borrow().get(&key).cloned()) {
        return hit;
    }
    let v = Rc::new(f());
    KNOWN.with(|m| m.borrow_mut().insert(key, v.clone()));
    v
}

/// Drop the kept known facts and consistency answers (for `clear_cache()`).
pub fn clear() {
    let old = KNOWN.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(old);
    let old = CONSISTENT.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(old);
}

thread_local! {
    static CONSISTENT: RefCell<HashMap<(usize, bool, Cnf), bool>> = RefCell::new(HashMap::new());
}

/// Whether the local facts `facts` (clauses over bare predicates) are
/// consistent with the known facts: a function of fixed tables, kept per
/// context until `clear_cache()`.
pub(crate) fn consistent(
    c: &Context,
    facts: &Cnf,
    reference: bool,
    f: impl FnOnce() -> bool,
) -> bool {
    super::install();
    let key = (c.as_raw() as usize, reference, facts.clone());
    if let Some(hit) = CONSISTENT.with(|m| m.borrow().get(&key).copied()) {
        return hit;
    }
    let v = f();
    let old = CONSISTENT.with(|m| {
        let mut m = m.borrow_mut();
        let old = if m.len() >= 4096 {
            std::mem::take(&mut *m)
        } else {
            HashMap::new()
        };
        m.insert(key, v);
        old
    });
    drop(old);
    v
}

/// The class facts of `e` (as one CNF) and the arguments of their
/// predicates, shared within the open scope.
pub(crate) fn clsfacts(
    c: &Context,
    e: &Expr,
    f: impl FnOnce() -> crate::Result<ClassFacts>,
) -> crate::Result<Rc<ClassFacts>> {
    scoped(
        |d| &mut d.clsfacts,
        || (Setting::of(c), e.clone()),
        e.has_impure_opaque(),
        f,
    )
}

/// An open memo scope; nested scopes share the outermost one's answers.
pub struct Scope(());

impl Scope {
    /// Open (or join) the memo scope of the current top-level query.
    pub fn enter() -> Scope {
        MEMO.with(|m| m.borrow_mut().0 += 1);
        Scope(())
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        // Drop the answers after releasing the borrow (dropping a node can
        // run code that reaches a memo).
        let old = MEMO.with(|m| {
            let mut m = m.borrow_mut();
            m.0 -= 1;
            if m.0 == 0 {
                std::mem::take(&mut m.1)
            } else {
                Data::default()
            }
        });
        drop(old);
    }
}

/// `f()` (the query), answered from the open scope's memo when it can be.
pub(crate) fn memoized(
    c: &Context,
    proposition: &Expr,
    assumptions: &Expr,
    context: &[Expr],
    global: &[Expr],
    f: impl FnOnce() -> crate::Result<Option<bool>>,
) -> crate::Result<Option<bool>> {
    let impure = |e: &Expr| e.has_impure_opaque();
    if impure(proposition)
        || impure(assumptions)
        || context.iter().any(impure)
        || global.iter().any(impure)
        || !crate::recursion::can_enter()
    {
        return f();
    }
    let Some(stamp) = crate::build::func::eval_stamp() else {
        return f();
    };
    let key = (
        super::ask::reference_active(),
        Setting::of(c),
        proposition.clone(),
        assumptions.clone(),
        context.to_vec(),
        global.to_vec(),
    );
    if let Some(hit) = MEMO.with(|m| m.borrow().1.answers.get(&key).copied()) {
        return Ok(hit);
    }
    let _scope = Scope::enter();
    let r = f()?;
    if crate::build::func::eval_stamp() == Some(stamp) {
        MEMO.with(|m| {
            m.borrow_mut().1.answers.insert(key, r);
        });
    }
    Ok(r)
}

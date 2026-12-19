//! Pattern matching: `Basic.match`, the `matches` methods and `replace`.
//!
//! Ported from SymPy 1.14 (`sympy/core/basic.py`, `operations.py`,
//! `add.py`, `mul.py`, `power.py`, `symbol.py`, `function.py`), Copyright
//! (c) SymPy Development Team, BSD-3-Clause. Each function names its SymPy
//! original. A match result is a [`Repl`], a dict that keeps SymPy's
//! insertion order.
//!
//! `Mul.matches` has SymPy's two paths: `_matches_commutative`, and
//! `_matches_noncomm` for noncommutative products.

use crate::Result;
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::{node_count, ordered, sort_key, sympy_args};
use crate::traverse::{any_post_order, post_order};

use super::num::Coeff;

mod commutative;
mod inverse;
mod noncommutative;
mod replacement;
mod structural;

/// `m[w]` of a match dictionary.
pub fn mget(m: &Repl, w: &Expr) -> Option<Expr> {
    m.0.iter().find(|(k, _)| k == w).map(|(_, v)| v.clone())
}

impl crate::expr::Context {
    /// `Wild(name, exclude=exclude)`.
    pub fn mwild(&self, name: &str, exclude: &[Expr]) -> Result<Expr> {
        self.wild(name, &[], exclude.to_vec(), vec![])
    }
}

/// A match dictionary `{wild: expr}`, in insertion order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repl(pub Vec<(Expr, Expr)>);

impl Repl {
    /// `d[k] = v`.
    pub fn insert(&mut self, k: &Expr, v: &Expr) {
        match self.0.iter_mut().find(|(a, _)| a == k) {
            Some(e) => e.1 = v.clone(),
            None => self.0.push((k.clone(), v.clone())),
        }
    }

    fn map(&self) -> ExprMap<Expr> {
        self.0.iter().cloned().collect()
    }
}

/// `e.xreplace(d)`, or `None` if rebuilding fails.
fn xrep(e: &Expr, d: &Repl) -> Option<Expr> {
    if d.0.is_empty() {
        return Some(e.clone());
    }
    crate::subs::xreplace(std::slice::from_ref(e), &d.map())
        .ok()
        .map(|mut v| v.pop().unwrap())
}

/// Whether `e` is an instance of SymPy's `Expr`.
pub fn is_expr(e: &Expr) -> bool {
    match e.node() {
        Node::Special(s) => !matches!(s, Special::True | Special::False),
        Node::Compound(k, _) => {
            matches!(
                *k,
                Compound::Derivative
                    | Compound::Integral
                    | Compound::NonElementaryIntegral
                    | Compound::Subs
                    | Compound::Order
                    | Compound::Limit
                    | Compound::Sum
                    | Compound::Product
                    | Compound::AccumBounds
                    | Compound::CRootOf
                    | Compound::RootSum
            ) || matches!(*k, Compound::Ext(h) if h.has(crate::ext::flags::EXPR))
        }
        Node::Opaque(c, _) => c.is_expr(),
        _ => true,
    }
}

/// `e.is_Symbol` (a `WildFunction` is not one).
fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if !s.is_wild_function())
}

/// `e.is_Number`.
fn is_number(e: &Expr) -> bool {
    Coeff::of(e).is_some_and(|c| c.is_number_class())
}

/// `isinstance(e, (Wild, WildFunction))`.
fn is_wild_atom(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if s.is_wild() || s.is_wild_function())
}

/// `e.has(Wild, WildFunction)`.
pub(crate) fn has_wild(e: &Expr) -> bool {
    if is_wild_atom(e) {
        return true;
    }
    if e.args().is_empty() {
        return false;
    }
    any_post_order(std::slice::from_ref(e), is_wild_atom)
}

/// `isinstance(e, Function)` (with `AppliedUndef`): what a `WildFunction`
/// matches.
fn is_function(e: &Expr) -> bool {
    match e.node() {
        Node::Func(f, _) => !matches!(f, Func::Min | Func::Max),
        Node::Apply(..) => true,
        Node::Symbol(s) => s.is_wild_function(),
        _ => false,
    }
}

/// `e.has(p)` for an expression `p`: some subexpression is `p`, or (for a
/// sum or product `p`, `AssocOp._has_matcher`) has all of `p`'s
/// arguments among its own.
pub fn has_subexpr(e: &Expr, p: &Expr) -> bool {
    if e == p {
        return true;
    }
    if matches!(e.node(), Node::Number(_) | Node::Special(_) | Node::Str(_))
        || (matches!(e.node(), Node::Symbol(_)) && e.args().is_empty())
    {
        return false;
    }
    // Only associative patterns have an extra subset-match phase. For the
    // usual symbol/function query, stop on the first exact match without
    // allocating the complete traversal. Preserve the two-phase dispatch for
    // associative patterns (including its assumption-query order).
    if !matches!(
        p.node(),
        Node::Add(_) | Node::Mul(_) | Node::Compound(Compound::And | Compound::Or, _)
    ) {
        return any_post_order(std::slice::from_ref(e), |n| n == p);
    }
    let nodes = post_order(std::slice::from_ref(e));
    if nodes.contains(p) {
        return true;
    }
    nodes.iter().any(|n| assoc_has_matcher(n, p))
}

/// `p._has_matcher()(n)`: `n` is `p`, or (for a sum or product `p`,
/// `AssocOp._has_matcher`) has all of `p`'s arguments among its own.
pub fn has_matcher(n: &Expr, p: &Expr) -> bool {
    n == p || assoc_has_matcher(n, p)
}

/// `AssocOp._has_matcher` past the equality test.
fn assoc_has_matcher(n: &Expr, p: &Expr) -> bool {
    let same = |n: &Expr| match (n.node(), p.node()) {
        (Node::Add(_), Node::Add(_)) | (Node::Mul(_), Node::Mul(_)) => true,
        (Node::Compound(a, _), Node::Compound(b, _)) => a == b,
        _ => false,
    };
    // AssocOp: sums, products and the lattice operations And and Or.
    if !matches!(
        p.node(),
        Node::Add(_) | Node::Mul(_) | Node::Compound(Compound::And | Compound::Or, _)
    ) || !same(n)
    {
        return false;
    }
    if p.maybe_nc() {
        // The commutative arguments as a subset, the others as a
        // contiguous run.
        let split = |e: &Expr| -> (Vec<Expr>, Vec<Expr>) {
            sympy_args(e).into_iter().partition(crate::assume::commutes)
        };
        let (c, nc) = split(p);
        let (c2, nc2) = split(n);
        return c.iter().all(|a| c2.contains(a))
            && (nc.is_empty()
                || (nc.len() <= nc2.len() && nc2.windows(nc.len()).any(|w| w == nc)));
    }
    // Commutative arguments: a subset test.
    p.args().iter().all(|a| n.args().contains(a))
}

thread_local! {
    /// An error raised while matching (SymPy raises from inside `matches`);
    /// reported by the entry points.
    static MATCH_ERROR: std::cell::RefCell<Option<crate::Error>> =
        const { std::cell::RefCell::new(None) };
}

fn set_match_error(e: crate::Error) {
    MATCH_ERROR.with_borrow_mut(|m| {
        m.get_or_insert(e);
    });
}

/// The slot of [`set_match_error`] (emptied after a panic).
pub(crate) fn match_error_slot()
-> &'static std::thread::LocalKey<std::cell::RefCell<Option<crate::Error>>> {
    &MATCH_ERROR
}

pub(crate) fn take_match_error() -> Option<crate::Error> {
    MATCH_ERROR.with_borrow_mut(Option::take)
}

/// `pat.matches(expr, repl, old)` from inside a tensor class's `matches`:
/// an error raised while matching comes back as an error.
pub fn tens_or_core_matches(
    pat: &Expr,
    expr: &Expr,
    repl: &Repl,
    old: bool,
) -> Result<Option<Repl>> {
    if let Some((family, _)) = crate::ext::flagged(pat, crate::ext::flags::MATCHES)
        && let Some(r) = family.matches(pat, expr, repl, old)
    {
        return r;
    }
    let r = pat.context().matches(pat, expr, repl, old);
    match take_match_error() {
        Some(e) => Err(e),
        None => Ok(r),
    }
}

impl Context {
    /// `expr.match(pattern, old)`: the values of the pattern's `Wild`s
    /// that make it `expr`, or `None`.
    pub fn pattern_match(&self, expr: &Expr, pattern: &Expr, old: bool) -> Result<Option<Repl>> {
        self.check_all([expr, pattern])?;
        take_match_error();
        let r = self.matches(pattern, expr, &Repl::default(), old);
        match take_match_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `pattern.matches(expr, repl_dict, old)`.
    pub fn pattern_matches(
        &self,
        pattern: &Expr,
        expr: &Expr,
        repl: &Repl,
        old: bool,
    ) -> Result<Option<Repl>> {
        self.check_all([expr, pattern])?;
        self.check_all(repl.0.iter().flat_map(|(k, v)| [k, v]))?;
        take_match_error();
        let r = self.matches(pattern, expr, repl, old);
        match take_match_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }

    /// `Add._combine_inverse(lhs, rhs)` (with `add`) or
    /// `Mul._combine_inverse(lhs, rhs)`.
    pub fn combine_inverse(&self, lhs: &Expr, rhs: &Expr, add: bool) -> Result<Expr> {
        self.check_all([lhs, rhs])?;
        Ok(if add {
            self.add_combine_inverse(lhs, rhs)
        } else {
            self.mul_combine_inverse(lhs, rhs)
        })
    }

    /// `e.has(p)` for an expression `p`.
    pub fn has_pattern(&self, e: &Expr, p: &Expr) -> Result<bool> {
        self.check_all([e, p])?;
        Ok(has_subexpr(e, p))
    }

    /// The `matches` method of `pat`'s class.
    pub fn matches(&self, pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Option<Repl> {
        match pat.node() {
            Node::Symbol(s) if s.is_wild() => {
                // Wild.matches
                let w = s.wild().unwrap();
                if w.exclude.iter().any(|x| has_subexpr(expr, x)) {
                    return None;
                }
                if !w.properties.iter().all(|f| f.test(expr)) {
                    return None;
                }
                let mut d = repl.clone();
                d.insert(pat, expr);
                Some(d)
            }
            Node::Symbol(s) if s.is_wild_function() => {
                // WildFunction.matches
                if !is_function(expr) {
                    return None;
                }
                let n = match expr.node() {
                    // A WildFunction's args are (Symbol(name),).
                    Node::Symbol(_) => 1,
                    _ => expr.args().len(),
                };
                if s.wild_function_nargs().is_some_and(|ns| !ns.contains(&n)) {
                    return None;
                }
                let mut d = repl.clone();
                d.insert(pat, expr);
                Some(d)
            }
            // Atom.matches
            Node::Number(_) | Node::Special(_) | Node::Symbol(_) => {
                (pat == expr).then(|| repl.clone())
            }
            Node::Add(_) => self.matches_commutative(pat, expr, repl, old),
            Node::Mul(_) => {
                // Mul.matches
                let (pc, ec) = (ask(pat, Fact::Commutative), ask(expr, Fact::Commutative));
                if pc == Some(true) && ec == Some(true) {
                    self.matches_commutative(pat, expr, repl, old)
                } else if pc != ec {
                    None
                } else {
                    self.mul_matches_nc(pat, expr, repl, old)
                }
            }
            Node::Pow(_) => self.pow_matches(pat, expr, repl, old),
            // The `matches` of the `sympy.tensor.tensor` classes.
            Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::MATCHES)
                    && let Some(r) = crate::ext::family(h.family).matches(pat, expr, repl, old) =>
            {
                match r {
                    Ok(r) => r,
                    Err(e) => {
                        set_match_error(e);
                        None
                    }
                }
            }
            _ => self.basic_matches(pat, expr, repl, old),
        }
    }

    /// `e.as_powers_dict()`, in insertion order.
    pub fn as_powers_dict(&self, e: &Expr) -> Vec<(Expr, Expr)> {
        let mut d: Vec<(Expr, Expr)> = vec![];
        let add =
            |d: &mut Vec<(Expr, Expr)>, b: Expr, x: Expr| match d.iter_mut().find(|(k, _)| *k == b)
            {
                Some(entry) => entry.1 = self.add_(vec![entry.1.clone(), x]),
                None => d.push((b, x)),
            };
        let one_term = |t: &Expr| -> Vec<(Expr, Expr)> {
            match t.node() {
                Node::Special(Special::NegativeInfinity) => vec![
                    (self.int(-1), self.one()),
                    (self.special(Special::Infinity), self.one()),
                ],
                _ => {
                    let (b, x) = self.as_base_exp(t);
                    vec![(b, x)]
                }
            }
        };
        let terms = match e.node() {
            Node::Mul(_) => sympy_args(e),
            _ => vec![e.clone()],
        };
        for t in terms {
            for (b, x) in one_term(&t) {
                add(&mut d, b, x);
            }
        }
        d
    }
}

/// `bool(e)`: false for a zero number and for `false`.
pub fn truthy(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) => !n.is_zero(),
        Node::Special(Special::False) => false,
        Node::Compound(Compound::Tuple | Compound::TupleArg, args) => !args.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod atom_check_tests;

#[cfg(test)]
mod combine_inverse_tests;

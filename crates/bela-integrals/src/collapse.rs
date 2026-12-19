//! bela extension (not in SymPy 1.14): integrate with the blocks of the
//! integrand that are free of the integration variable collapsed into fresh
//! constants, then substitute them back.
//!
//! An integrand like `K*(alpha + B*(A*z + T)**N)*(A*z + T)`, with `K`, `A`,
//! `B` and `N` products and powers of many constant symbols, makes every
//! method carry all of those symbols through matching, ansatz and
//! simplification. Integrating `c1*(alpha + c3*(c2*z + T)**c4)*(c2*z + T)`
//! and putting the blocks back is the same antiderivative at a fraction of
//! the work (Stack Overflow q59339831: 0.42 s to 0.01 s).
//!
//! Why this is exact:
//!
//! - A block is a maximal subexpression free of `x` (with the `x`-free
//!   summands of a sum, or factors of a product, taken together), so the
//!   integrand is `g(x, E1, ..., Ek)` for the collapsed `g` and the blocks
//!   `Ei`. A fresh constant `ci` carries only facts proved for `Ei`
//!   (positive, real, nonzero, ...), so every value the constant may take
//!   includes the block's. An antiderivative `G(x, c)` of `g`, valid for
//!   those values, gives `G(x, E)`, an antiderivative of the integrand;
//!   substitution changes no value. Conditions the integrator returns on
//!   `ci` become the same conditions on `Ei`.
//! - The integrator answers for generic constants: a formula can fail on a
//!   lower-dimensional set of them that its conditions don't name (as with
//!   `conds="none"`). That is harmless only while the blocks are
//!   independent, so their values are not confined to such a set. The
//!   blocks are therefore peeled one at a time: each takes a symbol that is
//!   in no block still unpeeled, in no limit and nowhere else in the
//!   integrand, and its partial derivative in that symbol must be certified
//!   nonzero at a sample point by ball arithmetic. (`K*A` and `A` peel as
//!   `K*A` by a symbol of `K`, then `A`.) In that order the Jacobian of the
//!   blocks and the remaining symbols is triangular with a nonzero
//!   diagonal: the blocks are independent coordinates. If no block can be
//!   peeled, nothing is collapsed. A relation that
//!   holds identically between blocks (`(a + b)**2` next to
//!   `a**2 + 2*a*b + b**2`) or a block that is secretly constant fails the
//!   test. Symbols with discrete assumptions (integer, ...) are not
//!   collapsed, since their values form no open set.
//! - Only `Add`, `Mul`, `Pow` and elementary functions are walked; anything
//!   else (Piecewise, user functions, special functions, unevaluated
//!   objects) leaves the integrand as written.
//!
//! When: the collapse runs only where it removes at least
//! [`MIN_SYMBOLS_REMOVED`] constant symbols, the case of formulas with many
//! physical constants. Smaller integrands keep the ordinary path and its
//! output form. If the collapsed integral is not done, the ordinary path
//! runs on the original integrand.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::{ExprMap, ExprSet};
use bela_ball_eval::{Dyadic, Sign};

use super::has;

/// The fewest constant symbols a collapse must remove to be used.
pub(crate) const MIN_SYMBOLS_REMOVED: usize = 3;

/// The name prefix of the placeholder symbols; an integrand that already
/// has such a symbol is left alone.
const PLACEHOLDER: &str = "_bela_collapse_block_";

/// The facts a fresh constant takes over from its block when proved.
const KEPT_FACTS: [Fact; 7] = [
    Fact::Positive,
    Fact::Negative,
    Fact::Nonnegative,
    Fact::Nonpositive,
    Fact::Nonzero,
    Fact::Real,
    Fact::Finite,
];

/// Assumptions whose symbols range over a discrete set.
const DISCRETE_FACTS: [Fact; 6] = [
    Fact::Integer,
    Fact::Even,
    Fact::Odd,
    Fact::Prime,
    Fact::Composite,
    Fact::Zero,
];

#[cfg(test)]
thread_local! {
    /// Tests only: compare with the ordinary path.
    static ORDINARY_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tests only: `run` with the collapse switched off on this thread.
#[cfg(test)]
pub(crate) fn ordinary_only<T>(run: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ORDINARY_ONLY.with(|o| o.set(false));
        }
    }
    ORDINARY_ONLY.with(|o| o.set(true));
    let _reset = Reset;
    run()
}

/// The collapsed integrand and the substitution that undoes it.
pub(crate) struct Collapsed {
    pub(crate) integrand: Expr,
    pub(crate) back: ExprMap<Expr>,
}

fn elementary(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Sin | Cos
            | Tan
            | Cot
            | Sec
            | Csc
            | Asin
            | Acos
            | Atan
            | Acot
            | Sinh
            | Cosh
            | Tanh
            | Coth
            | Sech
            | Csch
            | Asinh
            | Acosh
            | Atanh
            | Exp
            | Log
    )
}

/// Whether `e` is made of numbers, symbols, finite constants, `Add`, `Mul`,
/// `Pow` and elementary functions only.
fn plain(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .all(|n| match n.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_) => true,
            Node::Special(_) => ask(n, Fact::Finite) == Some(true),
            Node::Func(f, _) => elementary(*f),
            _ => false,
        })
}

fn atomic(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
    )
}

struct Walk<'a> {
    c: &'a Context,
    x: &'a Expr,
    /// Block -> placeholder symbol.
    blocks: ExprMap<Expr>,
    /// The blocks in order of discovery, with their proved facts.
    order: Vec<(Expr, Vec<(Fact, bool)>)>,
}

impl Walk<'_> {
    /// A block's placeholder, or `b` itself when collapsing it gains
    /// nothing: a number, a symbol, or a number times a symbol.
    fn block(&mut self, b: Expr) -> Result<Expr> {
        let trivial = atomic(&b)
            || matches!(b.node(), Node::Mul(a) if a.len() == 2 && a.iter().all(atomic))
            || self.c.free_symbols(&b).is_empty();
        if trivial {
            return Ok(b);
        }
        if let Some(c) = self.blocks.get(&b) {
            return Ok(c.clone());
        }
        // A placeholder with the block's proved facts, so that the
        // collapsed integrand evaluates as it will with the constant; it
        // becomes a fresh Dummy once every block is accepted.
        let given: Vec<(Fact, bool)> = KEPT_FACTS
            .iter()
            .filter(|f| ask(&b, **f) == Some(true))
            .map(|f| (*f, true))
            .collect();
        let tag = self
            .c
            .symbol_with(&format!("{PLACEHOLDER}{}", self.order.len()), &given)?;
        self.blocks.insert(b.clone(), tag.clone());
        self.order.push((b, given));
        Ok(tag)
    }

    /// `e` with its blocks replaced, or `None` outside the walked forms.
    fn go(&mut self, e: &Expr) -> Result<Option<Expr>> {
        if !has(e, self.x) {
            return self.block(e.clone()).map(Some);
        }
        Ok(Some(match e.node() {
            Node::Symbol(_) => e.clone(),
            Node::Add(args) | Node::Mul(args) => {
                let add = matches!(e.node(), Node::Add(_));
                let (free, dependent): (Vec<Expr>, Vec<Expr>) =
                    args.iter().cloned().partition(|a| !has(a, self.x));
                let mut parts = Vec::with_capacity(dependent.len() + 1);
                if !free.is_empty() {
                    let b = if add {
                        self.c.add_(free)
                    } else {
                        self.c.mul_(free)
                    };
                    parts.push(self.block(b)?);
                }
                for a in &dependent {
                    let Some(a) = self.go(a)? else {
                        return Ok(None);
                    };
                    parts.push(a);
                }
                if add {
                    self.c.add_(parts)
                } else {
                    self.c.mul_(parts)
                }
            }
            Node::Pow([b, p]) => {
                let (Some(b), Some(p)) = (self.go(b)?, self.go(p)?) else {
                    return Ok(None);
                };
                self.c.pow_(&b, &p)
            }
            Node::Func(f, args) if elementary(*f) => {
                let mut new = Vec::with_capacity(args.len());
                for a in args {
                    let Some(a) = self.go(a)? else {
                        return Ok(None);
                    };
                    new.push(a);
                }
                self.c.func_(*f, new)
            }
            _ => return Ok(None),
        }))
    }
}

/// A sample point for `symbols`, inside their assumptions: distinct
/// integers from 2 up, negated for a symbol that is negative or
/// nonpositive. `None` for an assumption with no open set of values.
fn sample_point(symbols: &[Expr]) -> Option<Vec<(Expr, Dyadic)>> {
    let mut point = vec![];
    for (k, s) in symbols.iter().enumerate() {
        if DISCRETE_FACTS.iter().any(|f| ask(s, *f) == Some(true)) {
            return None;
        }
        let negative = ask(s, Fact::Nonpositive) == Some(true);
        let v = k as i64 + 2;
        point.push((
            s.clone(),
            Dyadic::integer(if negative { -v } else { v }).ok()?,
        ));
    }
    Some(point)
}

/// Whether `d` is certified nonzero at `point`.
fn nonzero_at(d: &Expr, point: &[(Expr, Dyadic)]) -> bool {
    bela_ball_eval::evaluate_at_point(d, point, 128)
        .ok()
        .and_then(|b| bela_ball_eval::ball_sign(&b).ok())
        .is_some_and(|s| matches!(s, Sign::Positive | Sign::Negative))
}

/// The nodes [`few_constants`] looks at before it stops guessing.
const PREFILTER_NODES: usize = 256;

/// Whether `f` certainly has fewer than `MIN_SYMBOLS_REMOVED + 1` symbols
/// besides `x`: the common case, decided without allocating. `false` when
/// unsure (a large tree), for the full count to decide.
fn few_constants(f: &Expr, x: &Expr) -> bool {
    fn walk<'a>(
        e: &'a Expr,
        x: &Expr,
        seen: &mut [Option<&'a Expr>; MIN_SYMBOLS_REMOVED + 1],
        budget: &mut usize,
    ) -> bool {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        if let Node::Symbol(_) = e.node() {
            if e == x || seen.iter().flatten().any(|s| *s == e) {
                return true;
            }
            return match seen.iter_mut().find(|s| s.is_none()) {
                Some(slot) => {
                    *slot = Some(e);
                    !seen.iter().all(Option::is_some)
                }
                None => false,
            };
        }
        e.args().iter().all(|a| walk(a, x, seen, budget))
    }
    let mut seen = [None; MIN_SYMBOLS_REMOVED + 1];
    let mut budget = PREFILTER_NODES;
    walk(f, x, &mut seen, &mut budget)
}

/// The collapse of `f` for integration in `x` between `ends`, or `None`
/// when it does not apply (see the module documentation).
pub(crate) fn collapse(
    c: &Context,
    f: &Expr,
    x: &Expr,
    ends: &[Expr],
) -> Result<Option<Collapsed>> {
    #[cfg(test)]
    if ORDINARY_ONLY.with(std::cell::Cell::get) {
        return Ok(None);
    }
    if !matches!(x.node(), Node::Symbol(_)) || few_constants(f, x) {
        return Ok(None);
    }
    let mut constants = c.free_symbols(f);
    constants.remove(x);
    // Cheap bound first: a collapse keeps at least one constant.
    if constants.len() < MIN_SYMBOLS_REMOVED + 1 || !plain(f) {
        return Ok(None);
    }
    if ask(f, Fact::Commutative) != Some(true)
        || constants
            .iter()
            .any(|s| matches!(s.node(), Node::Symbol(s) if s.name().starts_with(PLACEHOLDER)))
    {
        return Ok(None);
    }
    let mut walk = Walk {
        c,
        x,
        blocks: ExprMap::default(),
        order: vec![],
    };
    let Some(g) = walk.go(f)? else {
        return Ok(None);
    };
    if walk.order.is_empty() {
        return Ok(None);
    }
    let placeholders: ExprSet = walk.blocks.values().cloned().collect();
    let kept: ExprSet = c
        .free_symbols(&g)
        .into_iter()
        .filter(|s| !placeholders.contains(s))
        .collect();
    let remaining = kept.iter().filter(|s| *s != x).count() + walk.order.len();
    if constants.len() < remaining + MIN_SYMBOLS_REMOVED {
        return Ok(None);
    }
    // Symbols a block may not count as private: the ends', the
    // integrand's remaining ones and the other blocks'.
    let mut outside: ExprSet = kept;
    for e in ends {
        outside.extend(c.free_symbols(e));
    }
    let block_symbols: Vec<ExprSet> = walk.order.iter().map(|(b, _)| c.free_symbols(b)).collect();
    let mut all: Vec<Expr> = constants.iter().cloned().collect();
    all.sort_by(crate::order::compare);
    let Some(point) = sample_point(&all) else {
        return Ok(None);
    };
    // Peel the blocks one at a time: each takes a symbol that no block
    // still unpeeled has and in which it certainly varies. Peeled in this
    // order the Jacobian is triangular with a nonzero diagonal.
    let mut unpeeled: Vec<usize> = (0..walk.order.len()).collect();
    let mut used: ExprSet = ExprSet::default();
    while !unpeeled.is_empty() {
        let mut peeled = None;
        'blocks: for (at, &i) in unpeeled.iter().enumerate() {
            let mut own: Vec<&Expr> = block_symbols[i]
                .iter()
                .filter(|s| {
                    !outside.contains(*s)
                        && !used.contains(*s)
                        && unpeeled
                            .iter()
                            .all(|&j| j == i || !block_symbols[j].contains(*s))
                })
                .collect();
            own.sort_by(|a, b| crate::order::compare(a, b));
            for s in own {
                if nonzero_at(&c.diff1(&walk.order[i].0, s)?, &point) {
                    peeled = Some((at, s.clone()));
                    break 'blocks;
                }
            }
        }
        let Some((at, s)) = peeled else {
            return Ok(None);
        };
        unpeeled.remove(at);
        used.insert(s);
    }
    // The fresh constants, with the facts proved for their blocks.
    let mut fresh: ExprMap<Expr> = ExprMap::default();
    let mut back: ExprMap<Expr> = ExprMap::default();
    for (i, (b, given)) in walk.order.iter().enumerate() {
        let constant = c.dummy(Some(&format!("c{}", i + 1)), given, None)?;
        fresh.insert(walk.blocks[b].clone(), constant.clone());
        back.insert(constant, b.clone());
    }
    let integrand = c.xreplace_one(&g, &fresh);
    Ok(Some(Collapsed { integrand, back }))
}

#[cfg(test)]
mod tests;

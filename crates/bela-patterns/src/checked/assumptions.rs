//! Immutable explicit assumptions for one checked rewrite call (`given=`).
//! Facts only feed proofs; the subject, matcher bindings and returned
//! symbols are untouched.
use std::collections::HashMap;

use bela_core::{
    Compound, Context, Error, Expr, Node, Special,
    assume::{Fact, commutes},
    hash::ExprSet,
    predicate::{Pred, as_applied_builtin},
};

type Result<T> = std::result::Result<T, Error>;

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

/// A comparison of a symbol with zero (`0 < w`, `w > 0`, `w != 0`) as a
/// unary fact on the symbol.
fn comparison(e: &Expr) -> Option<(Fact, Expr)> {
    let Node::Compound(kind, args) = e.node() else {
        return None;
    };
    let [l, r] = args.as_ref() else {
        return None;
    };
    let (zero_left, zero_right) = (l.is_zero(), r.is_zero());
    let fact = |left_is_zero: bool, when_left: Fact, when_right: Fact| {
        if left_is_zero && !zero_right {
            Some((when_left, r.clone()))
        } else if zero_right && !zero_left {
            Some((when_right, l.clone()))
        } else {
            None
        }
    };
    match kind {
        Compound::StrictLessThan => fact(zero_left, Fact::Positive, Fact::Negative),
        Compound::StrictGreaterThan => fact(zero_left, Fact::Negative, Fact::Positive),
        Compound::Unequality => fact(zero_left, Fact::Nonzero, Fact::Nonzero),
        Compound::Equality => fact(zero_left, Fact::Zero, Fact::Zero),
        _ => None,
    }
}

const MAX_CLAUSES: usize = 128;

#[derive(Default, Debug, Clone)]
pub struct Assumptions {
    clauses: Vec<Expr>,
    views: HashMap<Expr, Expr>,
}

impl Assumptions {
    pub fn new(c: &Context, inputs: &[Expr]) -> Result<Self> {
        if inputs.len() > MAX_CLAUSES {
            return Err(invalid("rewrite assumption count limit"));
        }
        let mut clauses = Vec::new();
        let mut pending: Vec<_> = inputs.iter().rev().collect();
        let mut visited: usize = 0;
        let mut facts = HashMap::<Expr, Vec<(Fact, bool)>>::new();
        while let Some(e) = pending.pop() {
            visited += 1;
            if visited > MAX_CLAUSES {
                return Err(invalid("rewrite assumption count limit"));
            }
            c.check(e)?;
            match e.node() {
                Node::Special(Special::True) => continue,
                Node::Compound(Compound::And, args) => {
                    if args.len() + pending.len() + visited > MAX_CLAUSES {
                        return Err(invalid("rewrite assumption count limit"));
                    }
                    pending.extend(args.iter().rev());
                    continue;
                }
                Node::Special(Special::False) => {
                    return Err(invalid("inconsistent rewrite assumptions"));
                }
                _ => {}
            }
            let (value, symbol) = if let Some(found) = comparison(e) {
                found
            } else {
                let Some((predicate, [symbol])) = as_applied_builtin(e) else {
                    return Err(invalid(
                        "given facts must be comparisons of plain symbols with zero (0 < w) or supported unary facts",
                    ));
                };
                let value = match predicate {
                    Pred::Finite => Fact::Finite,
                    Pred::Complex => Fact::Complex,
                    Pred::Real => Fact::Real,
                    Pred::Rational => Fact::Rational,
                    Pred::Integer => Fact::Integer,
                    Pred::Positive => Fact::Positive,
                    Pred::Negative => Fact::Negative,
                    Pred::Zero => Fact::Zero,
                    Pred::NonZero => Fact::Nonzero,
                    _ => return Err(invalid("unsupported rewrite assumption predicate")),
                };
                (value, symbol.clone())
            };
            let symbol = &symbol;
            let Node::Symbol(s) = symbol.node() else {
                return Err(invalid("rewrite assumptions require plain symbols"));
            };
            if !s.custom_assumptions().is_empty()
                || s.subclass().is_some()
                || s.is_wild()
                || s.is_wild_function()
                || !commutes(symbol)
            {
                return Err(invalid(
                    "rewrite assumptions require plain commutative symbols",
                ));
            }
            let given = facts
                .entry(symbol.clone())
                .or_insert_with(|| s.given().to_vec());
            if given.contains(&(value, false)) {
                return Err(invalid("inconsistent rewrite assumptions"));
            }
            if !given.contains(&(value, true)) {
                given.push((value, true));
            }
            if !clauses.contains(e) {
                clauses.push(e.clone());
            }
        }
        let views = facts
            .into_iter()
            .map(|(symbol, facts)| {
                let Node::Symbol(s) = symbol.node() else {
                    unreachable!()
                };
                let view = c
                    .symbol_with(s.name(), &facts)
                    .map_err(|e| invalid(format!("inconsistent rewrite assumptions: {e}")))?;
                Ok((symbol, view))
            })
            .collect::<Result<_>>()?;
        Ok(Self { clauses, views })
    }

    /// Whether the facts hold for the arguments of `e`. They don't where
    /// `e` gives an assumed symbol other values: `0 < x` says nothing about
    /// `x` in the integrand of `Integral(f(x), (x, -1, 1))`, nor near `x`
    /// in a derivative. Only nodes known to take their arguments at the
    /// same point count; any other that contains an assumed symbol does not.
    /// (A traversal that opens binders, [`crate::scope`], need not ask
    /// about them.)
    pub fn hold_inside(&self, e: &Expr) -> bool {
        use Compound::*;
        if self.views.is_empty() {
            return true;
        }
        match e.node() {
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) | Node::Apply(..) => true,
            Node::Compound(
                Tuple | ExprCondPair | Equality | Unequality | StrictLessThan | LessThan
                | StrictGreaterThan | GreaterThan | And | Or | Not | Xor | Implies | Equivalent
                | Nand | Nor | Xnor | ITE | Interval | FiniteSet | Union | Intersection,
                _,
            ) => true,
            _ => !self.mentioned_in(e),
        }
    }

    /// Whether an assumed symbol occurs in `e`, bound or free.
    fn mentioned_in(&self, e: &Expr) -> bool {
        let mut seen = ExprSet::default();
        let mut stack = vec![e.clone()];
        while let Some(e) = stack.pop() {
            if self.views.contains_key(&e) {
                return true;
            }
            for a in e.args() {
                if seen.insert(a.clone()) {
                    stack.push(a.clone());
                }
            }
        }
        false
    }

    /// `e` with each assumed symbol replaced by its view (the symbol with
    /// the given facts) where the facts hold, for provers that read facts
    /// from symbols.
    pub fn apply(&self, e: &Expr) -> Result<Expr> {
        if self.views.is_empty() {
            return Ok(e.clone());
        }
        let mut memo = HashMap::new();
        self.apply_memo(e, &mut memo)
    }

    fn apply_memo(&self, e: &Expr, memo: &mut HashMap<Expr, Expr>) -> Result<Expr> {
        if let Some(view) = self.views.get(e) {
            return Ok(view.clone());
        }
        if e.args().is_empty() || !self.hold_inside(e) {
            return Ok(e.clone());
        }
        if let Some(done) = memo.get(e) {
            return Ok(done.clone());
        }
        let args = e
            .args()
            .iter()
            .map(|a| self.apply_memo(a, memo))
            .collect::<Result<Vec<_>>>()?;
        let out = if args.as_slice() == e.args() {
            e.clone()
        } else {
            e.context().rebuild(e.node(), args)?
        };
        memo.insert(e.clone(), out.clone());
        Ok(out)
    }

    /// These assumptions and `more`.
    pub fn with(&self, c: &Context, more: &[Expr]) -> Result<Self> {
        let mut all = self.clauses.clone();
        all.extend(more.iter().cloned());
        Assumptions::new(c, &all)
    }

    pub fn view<'a>(&'a self, expr: &'a Expr) -> &'a Expr {
        self.views.get(expr).unwrap_or(expr)
    }
}

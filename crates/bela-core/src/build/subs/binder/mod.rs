//! Bound variables: the one account of which arguments of a node are its
//! variables, which are expressions, and which variables reach which
//! expression. Substitution (`subs`, `substitute`), `as_dummy` and the
//! pattern engine's `replace_matching` all read it.
//!
//! - `open`: a binder with its variables replaced by dummies, to be worked
//!   on and closed again (`replace_matching`).
//! - `rename`: renaming of bound and free variables.
//! - `apart`: renaming just the variables a replacement would be captured
//!   by (substitution).
//! - `functions`: the same where a function is replaced by another one.

use crate::expr::{Compound, Expr, Node};
use crate::opaque::hooks;
use crate::{Func, Result};

mod apart;
mod functions;
mod open;
mod rename;

pub(crate) use apart::{Replaced, Replacements, clear_memo};
pub use functions::NewFunction;
pub use open::Opened;
pub use rename::{binders_of, bound_names, fresh, rename_bound, rename_free, replace};
pub(crate) use rename::{put, rename_own};

/// Where a variable or part of a binder stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Arg(usize),
    /// An item of a tuple argument, as in the limits `(x, 0, 1)`.
    Item(usize, usize),
    /// Inside variable number i, when that is not a symbol: `t` in
    /// `Derivative(L, f(t))`, which is free although `f(t)` is not.
    Within(usize),
}

#[derive(Debug)]
pub(crate) struct Name {
    pub(crate) symbol: Expr,
    /// For a variable that also stands for the point where the node is
    /// evaluated, and so is free (`x` in `Derivative(f(x), x)` and
    /// `Integral(f(x), x)`): the variables that reach this point, as `y`
    /// does in `Integral(x*y, x, (y, 0, 1))`.
    pub(crate) point: Option<Vec<usize>>,
}

impl Name {
    fn bound(symbol: Expr) -> Self {
        Name {
            symbol,
            point: None,
        }
    }

    pub(crate) fn is_point(&self) -> bool {
        self.point.is_some()
    }
}

#[derive(Debug)]
pub(crate) struct Part {
    pub(crate) place: Place,
    /// The variables that reach this part, innermost first.
    pub(crate) scope: Vec<usize>,
}

/// How the arguments of a binder divide into variables and expressions.
#[derive(Debug)]
pub(crate) struct Binder {
    pub(crate) names: Vec<Name>,
    /// The places that hold variables, and which.
    pub(crate) slots: Vec<(Place, Vec<usize>)>,
    pub(crate) parts: Vec<Part>,
}

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

fn is_transform(e: &Expr) -> bool {
    let transform = match e.node() {
        Node::Func(f, _) => f.is_transform(),
        Node::Apply(head, _) => head.base().is_some_and(Func::is_transform),
        _ => false,
    };
    transform && e.args().len() >= 3
}

/// The variable of an extension class with one limit, as
/// `SeqFormula(formula, (x, start, stop))`.
fn extension_variable(e: &Expr) -> Option<&Expr> {
    let Node::Compound(Compound::Ext(h), args) = e.node() else {
        return None;
    };
    let limit = args.get(1).filter(|l| is_tuple(l))?;
    let variable = limit.args().first()?;
    crate::ext::family(h.family)
        .bound_variables(e)
        .is_some_and(|v| v.contains(variable))
        .then_some(variable)
}

/// The user class of `e`, when it names its bound symbols and leaves
/// substitution to its base class.
fn hosted_names(e: &Expr) -> Option<Vec<Expr>> {
    let Node::Opaque(class, _) = e.node() else {
        return None;
    };
    (class.has(hooks::BOUND_SYMBOLS))
        .then(|| class.def().bound_symbols(e).unwrap_or_default())
        .filter(|names| !names.is_empty())
}

/// Whether `e`'s class can bind variables (a quick test before
/// [`Binder::of`]).
#[inline]
pub(crate) fn may_bind(e: &Expr) -> bool {
    match e.node() {
        Node::Compound(k, _) => {
            matches!(
                k,
                Compound::Derivative
                    | Compound::Subs
                    | Compound::Lambda
                    | Compound::ConditionSet
                    | Compound::Limit
                    | Compound::RootSum
            ) || k.has_limits()
                || (matches!(k, Compound::Ext(_)) && e.args().get(1).is_some_and(is_tuple))
        }
        Node::Func(f, _) => f.is_transform(),
        Node::Apply(head, _) => head.base().is_some_and(Func::is_transform),
        Node::Opaque(class, _) => class.has(hooks::BOUND_SYMBOLS),
        _ => false,
    }
}

impl Binder {
    /// Add the insides of the variables that are free and not symbols.
    fn with_insides(mut self) -> Self {
        for (i, n) in self.names.iter().enumerate() {
            if n.is_point() && !n.symbol.args().is_empty() {
                self.parts.push(Part {
                    place: Place::Within(i),
                    scope: Vec::new(),
                });
            }
        }
        self
    }

    pub(crate) fn at<'e>(&'e self, args: &'e [Expr], place: Place) -> &'e Expr {
        match place {
            Place::Arg(i) => &args[i],
            Place::Item(i, k) => &args[i].args()[k],
            Place::Within(i) => &self.names[i].symbol,
        }
    }

    /// The variables at `slot`, all reaching the parts `inside` and none
    /// of the parts `outside`.
    fn simple(names: Vec<Expr>, slot: usize, inside: usize, outside: Vec<Place>) -> Self {
        let all: Vec<usize> = (0..names.len()).collect();
        let mut parts = vec![Part {
            place: Place::Arg(inside),
            scope: all.clone(),
        }];
        parts.extend(outside.into_iter().map(|place| Part {
            place,
            scope: Vec::new(),
        }));
        Binder {
            names: names.into_iter().map(Name::bound).collect(),
            slots: vec![(Place::Arg(slot), all)],
            parts,
        }
    }

    /// `(f, (x, a, b), (y, c, d), ...)`, the innermost variable first: each
    /// variable reaches `f` and the bounds to its left.
    fn limits(args: &[Expr]) -> Option<Self> {
        let n = args.len() - 1;
        let mut binder = Binder {
            names: Vec::with_capacity(n),
            slots: Vec::with_capacity(n),
            parts: vec![Part {
                place: Place::Arg(0),
                scope: (0..n).collect(),
            }],
        };
        for (j, limit) in args.iter().enumerate().skip(1) {
            if !is_tuple(limit) || limit.args().is_empty() {
                return None;
            }
            binder.names.push(Name {
                symbol: limit.args()[0].clone(),
                point: (limit.args().len() == 1).then(|| (j..n).collect()),
            });
            binder.slots.push((Place::Item(j, 0), vec![j - 1]));
            binder.parts.extend((1..limit.args().len()).map(|k| Part {
                place: Place::Item(j, k),
                scope: (j..n).collect(),
            }));
        }
        Some(binder.with_insides())
    }

    /// `Subs(f, (x, y, ...), (a, b, ...))`: the points are put in one after
    /// the other, so a variable also reaches the points before its own.
    /// (A nested `Subs` is flattened into this form.)
    fn evaluation(args: &[Expr]) -> Option<Self> {
        let (names, points) = (args[1].args(), args[2].args());
        if names.len() != points.len() {
            return None;
        }
        let n = names.len();
        let mut parts = vec![Part {
            place: Place::Arg(0),
            scope: (0..n).collect(),
        }];
        parts.extend((0..n).map(|i| Part {
            place: Place::Item(2, i),
            scope: (i + 1..n).collect(),
        }));
        Some(Binder {
            names: names.iter().cloned().map(Name::bound).collect(),
            slots: (0..n).map(|i| (Place::Item(1, i), vec![i])).collect(),
            parts,
        })
    }

    /// `(f, (x, n), (y, m), ...)`. A numeric order is not an expression
    /// anyone wrote, so it is not a part.
    fn derivative(args: &[Expr]) -> Option<Self> {
        let mut binder = Binder {
            names: Vec::new(),
            slots: Vec::new(),
            parts: Vec::new(),
        };
        for (j, pair) in args.iter().enumerate().skip(1) {
            let [variable, order] = pair.args() else {
                return None;
            };
            let known = binder.names.iter().position(|n| n.symbol == *variable);
            let i = known.unwrap_or_else(|| {
                binder.names.push(Name {
                    symbol: variable.clone(),
                    point: Some(Vec::new()),
                });
                binder.names.len() - 1
            });
            binder.slots.push((Place::Item(j, 0), vec![i]));
            if !matches!(order.node(), Node::Number(_)) {
                binder.parts.push(Part {
                    place: Place::Item(j, 1),
                    scope: Vec::new(),
                });
            }
        }
        binder.parts.insert(
            0,
            Part {
                place: Place::Arg(0),
                scope: (0..binder.names.len()).collect(),
            },
        );
        Some(binder.with_insides())
    }

    /// A host class that names its bound symbols: an argument (or a tuple)
    /// of them holds variables, a tuple starting with one is a limit, and
    /// they reach every other argument.
    fn hosted(args: &[Expr], names: Vec<Expr>) -> Self {
        let at = |e: &Expr| names.iter().position(|n| n == e);
        let mut binder = Binder {
            names: Vec::new(),
            slots: Vec::new(),
            parts: Vec::new(),
        };
        for (i, arg) in args.iter().enumerate() {
            let items: &[Expr] = if is_tuple(arg) { arg.args() } else { &[] };
            if let Some(n) = at(arg) {
                binder.slots.push((Place::Arg(i), vec![n]));
            } else if !items.is_empty() && items.iter().all(|x| at(x).is_some()) {
                let held = items.iter().filter_map(at).collect();
                binder.slots.push((Place::Arg(i), held));
            } else if let Some(n) = items.first().and_then(at) {
                binder.slots.push((Place::Item(i, 0), vec![n]));
                binder.parts.extend((1..items.len()).map(|k| Part {
                    place: Place::Item(i, k),
                    scope: Vec::new(),
                }));
            } else {
                binder.parts.push(Part {
                    place: Place::Arg(i),
                    scope: (0..names.len()).collect(),
                });
            }
        }
        binder.names = names.into_iter().map(Name::bound).collect();
        binder
    }

    /// The binding structure of `e`'s own node, or None when it binds
    /// nothing.
    pub(crate) fn of(e: &Expr) -> Result<Option<Self>> {
        if !may_bind(e) {
            return Ok(None);
        }
        let args = e.args();
        Ok(match e.node() {
            Node::Compound(Compound::Derivative, _) if args.len() > 1 => Binder::derivative(args),
            Node::Compound(Compound::Lambda, _) => Some(Binder::simple(
                e.context().lambda_variables(e)?,
                0,
                1,
                vec![],
            )),
            Node::Compound(Compound::ConditionSet, _) => Some(Binder::simple(
                crate::build::set_support::flat_symbols(&args[0]),
                0,
                1,
                vec![Place::Arg(2)],
            )),
            Node::Compound(Compound::Subs, _) => Binder::evaluation(args),
            Node::Compound(Compound::Limit, _) => Some(Binder::simple(
                vec![args[1].clone()],
                1,
                0,
                vec![Place::Arg(2)],
            )),
            Node::Compound(Compound::RootSum, _) if args.len() == 3 => Some(Binder::simple(
                vec![args[2].clone()],
                2,
                0,
                vec![Place::Arg(1)],
            )),
            Node::Compound(k, _) if k.has_limits() && args.len() > 1 => Binder::limits(args),
            Node::Compound(Compound::Ext(_), _) => extension_variable(e).map(|variable| Binder {
                names: vec![Name::bound(variable.clone())],
                slots: vec![(Place::Item(1, 0), vec![0])],
                parts: std::iter::once(Part {
                    place: Place::Arg(0),
                    scope: vec![0],
                })
                .chain((1..args[1].args().len()).map(|k| Part {
                    place: Place::Item(1, k),
                    scope: Vec::new(),
                }))
                .collect(),
            }),
            Node::Opaque(..) => hosted_names(e).map(|names| Binder::hosted(args, names)),
            _ if is_transform(e) => Some(Binder::simple(
                vec![args[1].clone()],
                1,
                0,
                (2..args.len()).map(Place::Arg).collect(),
            )),
            _ => None,
        })
    }
}

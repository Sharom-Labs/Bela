//! Relationals, logic, sets, containers and calculus objects.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::display::precedence::{NOT, RELATIONAL};
use crate::display::to_str;
use crate::expr::{Compound, Expr, Node, Special};

use super::StrPrinter;

impl StrPrinter<'_> {
    /// `_print_Tuple`, `_print_Derivative`, `_print_Subs`, and the
    /// relational and logic printers.
    pub fn print_compound(&mut self, k: Compound, a: &[Expr]) -> String {
        match k {
            // `_print_Predicate` and `_print_AppliedPredicate`
            Compound::Predicate(p) => format!("Q.{}", p.name()),
            Compound::UndefinedPredicate => format!("Q.{}", str_name(&a[0])),
            Compound::AppliedPredicate => {
                format!(
                    "{}({})",
                    self.print(&a[0]),
                    self.stringify(&a[1..], ", ", 0)
                )
            }
            Compound::Equality | Compound::Unequality => {
                let name = if k == Compound::Equality { "Eq" } else { "Ne" };
                format!("{name}({}, {})", self.print(&a[0]), self.print(&a[1]))
            }
            Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan => {
                let (lower, op, upper) = if self.s.sympyrepr || self.source_relations {
                    // PythonPrinter generates code to reconstruct the original
                    // object, not just a condition with the same truth set.
                    (&a[0], k.rel_op().expect("relational"), &a[1])
                } else {
                    increasing_edge(k, a).expect("inequality")
                };
                let l = self.parenthesize(lower, RELATIONAL);
                let r = self.parenthesize(upper, RELATIONAL);
                format!("{l} {op} {r}")
            }
            Compound::And => {
                // A printer hook can customize individual comparisons. In
                // that case visit them normally rather than eliding nodes.
                if !self.s.sympyrepr
                    && !self.source_relations
                    && self.hook.is_none()
                    && let Some(chain) = inequality_chain(a)
                {
                    let mut text = self.parenthesize(chain.start, RELATIONAL);
                    for (op, upper) in chain.links {
                        let upper_text = self.parenthesize(upper, RELATIONAL);
                        let _ = write!(text, " {op} {upper_text}");
                    }
                    return text;
                }
                // An unevaluated conjunction may have no arguments.
                let Some(first) = a.first() else {
                    return String::new();
                };
                // Relationals bounded below by -oo go first.
                let c = first.context();
                let mut args = a.to_vec();
                for j in 0..args.len() {
                    let x = args[j].clone();
                    let low = matches!(x.node(), Node::Compound(k, _) if k.is_relational())
                        && c.rel_canonical(&x).is_ok_and(|r| {
                            r.args().get(1).is_some_and(|rhs| {
                                matches!(rhs.node(), Node::Special(Special::NegativeInfinity))
                            })
                        });
                    if low {
                        let v = args.remove(j);
                        args.insert(0, v);
                    }
                }
                self.stringify(&args, " & ", 38)
            }
            Compound::Or => self.stringify(a, " | ", 36),
            Compound::Xor => self.stringify(a, " ^ ", 37),
            Compound::Not => format!("~{}", self.parenthesize(&a[0], NOT)),
            Compound::Implies
            | Compound::Equivalent
            | Compound::Nand
            | Compound::Nor
            | Compound::Xnor
            | Compound::ITE => {
                let args: Vec<String> = a.iter().map(|x| self.print(x)).collect();
                format!("{}({})", k.name(), args.join(", "))
            }
            Compound::Tuple | Compound::TupleArg | Compound::ExprCondPair => self.print_tuple(a),
            // `_print_Lambda`; `IdentityFunction` is `Lambda(_x, _x)`.
            Compound::IdentityFunction => "Lambda(_x, _x)".into(),
            Compound::Lambda => {
                let sig = &a[0];
                let sig_s =
                    if sig.args().len() == 1 && crate::lambda::is_symbol_like(&sig.args()[0]) {
                        self.print(&sig.args()[0])
                    } else {
                        self.print(sig)
                    };
                format!("Lambda({sig_s}, {})", self.print(&a[1]))
            }
            Compound::Interval => {
                // `_print_Interval` formats the endpoints with `format`:
                // `str`, but a Float's `Decimal` form.
                let fmt = |x: &Expr| match x.node() {
                    Node::Number(crate::Number::Float(f)) => crate::display::float::float_format(f),
                    _ => to_str(x),
                };
                let (s, e) = (fmt(&a[0]), fmt(&a[1]));
                let inf = |x: &Expr| crate::assume::facts(x).infinite() == Some(true);
                let (l, r) = (
                    matches!(a[2].node(), Node::Special(Special::True)),
                    matches!(a[3].node(), Node::Special(Special::True)),
                );
                let m = if (inf(&a[0]) && inf(&a[1]))
                    || (inf(&a[0]) && !r)
                    || (inf(&a[1]) && !l)
                    || (!l && !r)
                {
                    ""
                } else if l && r {
                    ".open"
                } else if l {
                    ".Lopen"
                } else {
                    ".Ropen"
                };
                format!("Interval{m}({s}, {e})")
            }
            Compound::ConditionSet => {
                // `_print_ConditionSet`
                let (s, c) = (self.print(&a[0]), self.print(&a[1]));
                if matches!(a[2].node(), Node::Compound(Compound::UniversalSet, _)) {
                    format!("ConditionSet({s}, {c})")
                } else {
                    format!("ConditionSet({s}, {c}, {})", self.print(&a[2]))
                }
            }
            Compound::FiniteSet => {
                let mut items = a.to_vec();
                crate::order::sort_by_key(&mut items, crate::order::sort_key);
                let args: Vec<String> = items.iter().map(|x| self.print(x)).collect();
                let nested = items.iter().any(|x| {
                    crate::traverse::post_order(std::slice::from_ref(x))
                        .iter()
                        .any(|n| matches!(n.node(), Node::Compound(Compound::FiniteSet, _)))
                });
                if nested {
                    format!("FiniteSet({})", args.join(", "))
                } else {
                    format!("{{{}}}", args.join(", "))
                }
            }
            Compound::EmptySet
            | Compound::UniversalSet
            | Compound::Reals
            | Compound::Naturals
            | Compound::Naturals0
            | Compound::Integers
            | Compound::Rationals
            | Compound::Complexes
            | Compound::Union
            | Compound::Intersection
            | Compound::Complement
            | Compound::SymmetricDifference
            | Compound::ProductSet
            | Compound::Range
            | Compound::Contains
            | Compound::Set
            | Compound::DisjointUnion
            | Compound::ImageSet
            | Compound::CartesianComplexRegion
            | Compound::PolarComplexRegion
            | Compound::PowerSet
            | Compound::SetExpr
            | Compound::OmegaPower => {
                // `_print_Basic`, and the singletons by name.
                if k.is_singleton_set() {
                    return k.name().to_string();
                }
                let mut a = a.to_vec();
                if matches!(k, Compound::Union | Compound::Intersection) {
                    // `_print_LatticeOp`: sorted by default_sort_key.
                    crate::order::sort_by_key(&mut a, crate::order::sort_key);
                }
                let args: Vec<String> = a.iter().map(|x| self.print(x)).collect();
                format!("{}({})", k.name(), args.join(", "))
            }
            // _print_Order
            Compound::Order => {
                let points: Vec<&Expr> = a[1..].iter().map(|t| &t.args()[1]).collect();
                if points.iter().all(|p| p.is_zero()) {
                    if a.len() <= 2 {
                        format!("O({})", self.print(&a[0]))
                    } else {
                        let mut items = vec![a[0].clone()];
                        items.extend(a[1..].iter().map(|t| t.args()[0].clone()));
                        format!("O({})", self.stringify(&items, ", ", 0))
                    }
                } else {
                    format!("O({})", self.stringify(a, ", ", 0))
                }
            }
            // _print_UnevaluatedExpr
            Compound::UnevaluatedExpr => self.print(&a[0]),
            // _print_AccumulationBounds
            Compound::AccumBounds => {
                format!("AccumBounds({}, {})", self.print(&a[0]), self.print(&a[1]))
            }
            // _print_Limit
            Compound::Limit => format!(
                "Limit({}, {}, {}, dir='{}')",
                self.print(&a[0]),
                self.print(&a[1]),
                self.print(&a[2]),
                self.print(&a[3])
            ),
            Compound::Derivative => {
                // Variables with count 1 print bare; others as (v, n).
                let mut parts = vec![self.print(&a[0])];
                for vc in &a[1..] {
                    let pair = vc.args();
                    if pair[1].is_one() {
                        parts.push(self.print(&pair[0]));
                    } else {
                        parts.push(self.print(vc));
                    }
                }
                format!("Derivative({})", parts.join(", "))
            }
            Compound::Subs => {
                let (old, new) = (a[1].args(), a[2].args());
                let (old, new) = if old.len() == 1 {
                    (self.print(&old[0]), self.print(&new[0]))
                } else {
                    (self.print(&a[1]), self.print(&a[2]))
                };
                format!("Subs({}, {old}, {new})", self.print(&a[0]))
            }
            // `_print_Sum` (a limit of just the variable prints bare), and
            // `_print_Basic` for a Product (`ArraySum`: the tensor printer rules).
            Compound::Sum | Compound::Product => {
                let mut parts = vec![self.print(&a[0])];
                for l in &a[1..] {
                    parts.push(match l.args() {
                        [v] if k == Compound::Sum => self.print(v),
                        _ => self.print(l),
                    });
                }
                format!("{}({})", k.name(), parts.join(", "))
            }
            // `_print_Integral`: a one-element limit prints as its variable.
            Compound::Integral | Compound::NonElementaryIntegral => {
                let mut parts = vec![self.print(&a[0])];
                for l in &a[1..] {
                    parts.push(match l.args() {
                        [v] => self.print(v),
                        _ => self.print(l),
                    });
                }
                format!("Integral({})", parts.join(", "))
            }
            // `_print_ComplexRootOf` and `_print_RootSum`: the polynomial
            // in lex order.
            Compound::CRootOf => {
                format!("CRootOf({}, {})", self.print_lex(&a[0]), self.print(&a[1]))
            }
            Compound::RootSum => {
                let mut parts = vec![self.print_lex(&a[0])];
                if !matches!(a[1].node(), Node::Compound(Compound::IdentityFunction, _)) {
                    parts.push(self.print(&a[1]));
                }
                format!("RootSum({})", parts.join(", "))
            }
            // `_print_Ordinal`: `Ordinal.__str__`.
            Compound::OrdinalZero => "ord0".into(),
            Compound::OrdinalOmega => "w".into(),
            Compound::Ordinal => match a.first() {
                None => "ord0".into(),
                Some(t) => {
                    let c = t.context();
                    c.ordinal_str(&c.intern(Node::Compound(k, a.into())))
                }
            },
            Compound::Ext(e) if e.family == crate::ext::families::NATIVE_UNITS => {
                str_name(&a[0]).to_owned()
            }

            Compound::Ext(e) => format!("{}({})", e.name(), self.stringify(a, ", ", 0)),
            _ => unreachable!("vector nodes print in print_vector"),
        }
    }
}

impl StrPrinter<'_> {
    /// `_print_Add(e, order='lex')`.
    fn print_lex(&mut self, e: &Expr) -> String {
        let lex = crate::display::PrintOrder::Monomial(crate::order::MonomialOrder::Lex, false);
        // `_print_Add(expr, order='lex')` orders only the top-level terms.
        if matches!(e.node(), Node::Add(_)) {
            self.print_add_in(e, lex)
        } else {
            self.print(e)
        }
    }
}

fn increasing_edge(k: Compound, args: &[Expr]) -> Option<(&Expr, &'static str, &Expr)> {
    let [lhs, rhs] = args else { return None };
    match k {
        Compound::StrictLessThan => Some((lhs, "<", rhs)),
        Compound::LessThan => Some((lhs, "<=", rhs)),
        Compound::StrictGreaterThan => Some((rhs, "<", lhs)),
        Compound::GreaterThan => Some((rhs, "<=", lhs)),
        _ => None,
    }
}

struct InequalityChain<'a> {
    start: &'a Expr,
    links: Vec<(&'static str, &'a Expr)>,
}

fn inequality_chain(args: &[Expr]) -> Option<InequalityChain<'_>> {
    if args.len() < 2 {
        return None;
    }
    let mut outgoing = HashMap::with_capacity(args.len());
    let mut incoming = HashSet::with_capacity(args.len());
    for arg in args {
        let Node::Compound(k, pair) = arg.node() else {
            return None;
        };
        let (lower, op, upper) = increasing_edge(*k, pair)?;
        // Never drop an edge, or pick a path through a branch.
        if outgoing.insert(lower, (op, upper)).is_some() || !incoming.insert(upper) {
            return None;
        }
    }
    let start = *outgoing.keys().find(|lower| !incoming.contains(*lower))?;
    let mut here = start;
    let mut links = Vec::with_capacity(args.len());
    while let Some((op, upper)) = outgoing.remove(here) {
        links.push((op, upper));
        here = upper;
    }
    // A disconnected path or cycle still has unused edges.
    outgoing
        .is_empty()
        .then_some(InequalityChain { start, links })
}

/// The string of a `Str` node (an undefined predicate's name).
pub(crate) fn str_name(e: &Expr) -> &str {
    match e.node() {
        crate::expr::Node::Str(s) => s,
        _ => "?",
    }
}

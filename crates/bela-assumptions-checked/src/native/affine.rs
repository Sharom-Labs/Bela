//! Expression admission for strict/weak rational affine inequalities and
//! equalities. Keep this entirely separate from the compatibility dialect.
use super::exp_order::{Admission, Form, forced_real, order};
use super::{Certificate, Linear, Q, Trace, linear, polarity, rational, validate_linear};
use bela_core::{
    Compound, Expr, Node, Special,
    predicate::{Pred, as_applied_builtin},
};

pub(crate) mod justification;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Relation {
    Lt,
    Le,
    Eq,
    Ne,
}

pub(super) struct Comparison<'a> {
    // `None` denotes rational zero for unary sign predicates.
    pub(super) left: Option<&'a Expr>,
    pub(super) right: Option<&'a Expr>,
    pub(super) relation: Relation,
}

pub(super) fn compare(e: &Expr) -> Option<Comparison<'_>> {
    if let Some((left, right, strict)) = order(e) {
        return Some(Comparison {
            left: Some(left),
            right: Some(right),
            relation: if strict { Relation::Lt } else { Relation::Le },
        });
    }
    let (left, right, relation) = match e.node() {
        Node::Compound(Compound::Equality | Compound::Unequality, args) => {
            let [l, r] = args.as_ref() else {
                return None;
            };
            let rel = if matches!(e.node(), Node::Compound(Compound::Equality, _)) {
                Relation::Eq
            } else {
                Relation::Ne
            };
            (Some(l), Some(r), rel)
        }
        _ => match as_applied_builtin(e)? {
            (Pred::Eq, [l, r]) => (Some(l), Some(r), Relation::Eq),
            (Pred::Ne, [l, r]) => (Some(l), Some(r), Relation::Ne),
            (Pred::Positive, [r]) => (None, Some(r), Relation::Lt),
            (Pred::NonNegative, [r]) => (None, Some(r), Relation::Le),
            (Pred::Negative, [l]) => (Some(l), None, Relation::Lt),
            (Pred::NonPositive, [l]) => (Some(l), None, Relation::Le),
            (Pred::Zero, [l]) => (Some(l), None, Relation::Eq),
            (Pred::NonZero, [l]) => (Some(l), None, Relation::Ne),
            _ => return None,
        },
    };
    Some(Comparison {
        left,
        right,
        relation,
    })
}

pub(super) fn zero() -> Form {
    Form(vec![rational(0); linear::VARIABLES], rational(0))
}

const BRANCHES: usize = 16;
type Branches = Vec<Vec<Linear>>;
type Sum = Vec<(usize, Q)>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Formula {
    Bool(bool),
    Atom(Linear, Relation),
    And(Vec<Self>),
    Or(Vec<Self>),
    Not(Box<Self>),
}

fn parse<'a>(e: &'a Expr, ad: &mut Admission<'a>, depth: usize) -> Option<Formula> {
    ad.remaining = ad.remaining.checked_sub(1)?;
    if depth > 12 {
        return None;
    }
    Some(match e.node() {
        Node::Special(Special::True) => Formula::Bool(true),
        Node::Special(Special::False) => Formula::Bool(false),
        Node::Compound(op @ (Compound::And | Compound::Or), children) => {
            let args = children
                .iter()
                .map(|arg| parse(arg, ad, depth + 1))
                .collect::<Option<Vec<_>>>()?;
            if *op == Compound::And {
                Formula::And(args)
            } else {
                Formula::Or(args)
            }
        }
        Node::Compound(Compound::Not, children) => {
            let [inner] = children.as_ref() else {
                return None;
            };
            Formula::Not(Box::new(parse(inner, ad, depth + 1)?))
        }
        _ => {
            let Comparison {
                left,
                right,
                relation,
            } = compare(e)?;
            let mut form = |e| match e {
                Some(e) => ad.form(e),
                None => Some(zero()),
            };
            Formula::Atom(
                form(left)?.compare(&form(right)?, relation == Relation::Lt),
                relation,
            )
        }
    })
}

fn parse_premises<'a>(premises: &[&'a Expr], ad: &mut Admission<'a>) -> Option<Formula> {
    if premises.len() > linear::PREMISES {
        return None;
    }
    Some(Formula::And(
        premises
            .iter()
            .map(|e| parse(e, ad, 0))
            .collect::<Option<_>>()?,
    ))
}

fn product(a: Branches, b: Branches) -> Option<Branches> {
    if a.len() * b.len() > BRANCHES {
        return None;
    }
    let mut result = Vec::new();
    for a in a {
        for b in &b {
            if a.len() + b.len() > linear::PREMISES {
                return None;
            }
            result.push(a.iter().chain(b).cloned().collect());
        }
    }
    Some(result)
}

impl Formula {
    fn truncate(&mut self, n: usize) {
        match self {
            Self::Bool(_) => {}
            Self::Atom(row, _) => row.coefficients.truncate(n),
            Self::And(args) | Self::Or(args) => args.iter_mut().for_each(|a| a.truncate(n)),
            Self::Not(inner) => inner.truncate(n),
        }
    }
    fn dnf(&self, want: bool) -> Option<Branches> {
        Some(match self {
            Self::Bool(v) => {
                if *v == want {
                    vec![vec![]]
                } else {
                    vec![]
                }
            }
            Self::Not(inner) => return inner.dnf(!want),
            Self::And(args) | Self::Or(args) => {
                let all = matches!(self, Self::And(_)) == want;
                let mut result = if all { vec![vec![]] } else { vec![] };
                for arg in args {
                    let other = arg.dnf(want)?;
                    if all {
                        result = product(result, other)?;
                    } else {
                        result.extend(other);
                        if result.len() > BRANCHES {
                            return None;
                        }
                    }
                }
                result
            }
            Self::Atom(row, rel) => match (rel, want) {
                (Relation::Lt | Relation::Le, _) => vec![vec![polarity(row, !want)]],
                (Relation::Eq, true) | (Relation::Ne, false) => {
                    let back = Linear {
                        strict: false,
                        ..polarity(row, true)
                    };
                    vec![vec![row.clone(), back]]
                }
                (Relation::Eq, false) | (Relation::Ne, true) => {
                    let forward = Linear {
                        strict: true,
                        ..row.clone()
                    };
                    vec![vec![forward], vec![polarity(row, true)]]
                }
            },
        })
    }
}

pub(super) fn premises<'a>(premises: &[&'a Expr], ad: &mut Admission<'a>) -> Option<Vec<Linear>> {
    let [rows]: [Vec<Linear>; 1] = parse_premises(premises, ad)?.dnf(true)?.try_into().ok()?;
    Some(rows)
}

pub(super) fn ask(proposition: &Expr, premises: &[Expr]) -> Option<Certificate> {
    proposition
        .context()
        .check_all(std::iter::once(proposition).chain(premises))
        .ok()?;
    let premise_refs = premises.iter().collect::<Vec<_>>();
    let mut ad = Admission {
        remaining: 384,
        forced_real: forced_real(&premise_refs),
        ..Admission::default()
    };
    let mut query = parse(proposition, &mut ad, 0)?;
    let mut facts = parse_premises(&premise_refs, &mut ad)?;
    let n = ad.binders.len();
    query.truncate(n);
    facts.truncate(n);
    let branches = facts.dnf(true)?;
    let (branch, model) = branches.iter().enumerate().find_map(|(i, rows)| {
        let model = linear::model(rows, n)?;
        validate_linear(rows, &zero_row(n), &model)?;
        Some((i, model))
    })?;
    for truth in [true, false] {
        let Some(counter) = query.dnf(!truth).and_then(|q| product(branches.clone(), q)) else {
            continue;
        };
        if let Some(sums) = counter
            .iter()
            .map(|rows| linear::refute(rows, n))
            .collect::<Option<Vec<_>>>()
        {
            return Certificate::checked(Trace::Affine(Proof {
                facts,
                query,
                branch,
                model,
                truth,
                sums,
            }));
        }
    }
    None
}

#[derive(Clone, Debug)]
pub(super) struct Proof {
    facts: Formula,
    query: Formula,
    branch: usize,
    model: Vec<Q>,
    truth: bool,
    sums: Vec<Sum>,
}

fn zero_row(n: usize) -> Linear {
    Linear {
        coefficients: vec![rational(0); n],
        constant: rational(0),
        strict: false,
    }
}

impl Proof {
    pub(super) fn replay(&self) -> Option<bool> {
        let n = self.model.len();
        let branches = self.facts.dnf(true)?;
        validate_linear(branches.get(self.branch)?, &zero_row(n), &self.model)?;
        let counter = product(branches, self.query.dnf(!self.truth)?)?;
        (self.sums.len() == counter.len()
            && counter
                .iter()
                .zip(&self.sums)
                .all(|(rows, sum)| linear::check_refutation(rows, n, sum)))
        .then_some(self.truth)
    }
}

#[cfg(test)]
#[path = "affine/tests.rs"]
mod tests;

/// A non-vacuity or minimality witness, bound to the exact normalized formula.
#[derive(Clone, Debug)]
pub(super) struct Model {
    formula: Formula,
    branch: usize,
    point: Vec<Q>,
}
impl Model {
    pub(super) fn replay_for(&self, anchor: &Expr, facts: &[Expr]) -> bool {
        model_formula(anchor, facts).is_some_and(|(expected, n)| {
            expected == self.formula && n == self.point.len() && self.replay()
        })
    }
    pub(super) fn replay(&self) -> bool {
        self.formula
            .dnf(true)
            .and_then(|branches| {
                validate_linear(
                    branches.get(self.branch)?,
                    &zero_row(self.point.len()),
                    &self.point,
                )
            })
            .is_some()
    }
}
fn model_formula(anchor: &Expr, facts: &[Expr]) -> Option<(Formula, usize)> {
    anchor
        .context()
        .check_all(std::iter::once(anchor).chain(facts))
        .ok()?;
    let mut ad = Admission {
        remaining: 384,
        ..Admission::default()
    };
    let mut formula = parse_premises(&facts.iter().collect::<Vec<_>>(), &mut ad)?;
    let n = ad.binders.len();
    formula.truncate(n);
    Some((formula, n))
}
pub(super) fn satisfiable(anchor: &Expr, facts: &[Expr]) -> Option<Model> {
    let (formula, n) = model_formula(anchor, facts)?;
    for (branch, rows) in formula.dnf(true)?.into_iter().enumerate() {
        if let Some(point) = linear::model(&rows, n) {
            let result = Model {
                formula,
                branch,
                point,
            };
            return result.replay().then_some(result);
        }
    }
    None
}

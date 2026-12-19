//! Admission and bounded search for order transfer through real exp.
use super::{Certificate, Linear, Q, Trace, bounded, function, linear, rational};
use bela_core::{
    Compound, Expr, Func, Node, Number,
    assume::Fact,
    predicate::{Pred, as_applied_builtin},
};

mod proof;
pub(super) use proof::Form;
pub(super) use proof::Proof;

pub(super) fn order(e: &Expr) -> Option<(&Expr, &Expr, bool)> {
    use Compound::*;
    match e.node() {
        Node::Compound(rel, args) => match (*rel, args.as_ref()) {
            (StrictLessThan, [a, b]) => Some((a, b, true)),
            (LessThan, [a, b]) => Some((a, b, false)),
            (StrictGreaterThan, [a, b]) => Some((b, a, true)),
            (GreaterThan, [a, b]) => Some((b, a, false)),
            _ => None,
        },
        _ => match as_applied_builtin(e)? {
            (Pred::Lt, [a, b]) => Some((a, b, true)),
            (Pred::Le, [a, b]) => Some((a, b, false)),
            (Pred::Gt, [a, b]) => Some((b, a, true)),
            (Pred::Ge, [a, b]) => Some((b, a, false)),
            _ => None,
        },
    }
}

pub(super) fn exact(e: &Expr) -> Option<Q> {
    match e.node() {
        Node::Number(n @ (Number::Integer(_) | Number::Rational(_))) => {
            n.to_big_rational().filter(bounded)
        }
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct Admission<'a> {
    pub(super) binders: Vec<&'a Expr>,
    pub(super) remaining: usize,
    /// Symbols that a top-level premise orders against a rational, so they
    /// are real in every model of the premises (an ordering never holds
    /// for a nonreal operand).
    pub(super) forced_real: Vec<&'a Expr>,
}

/// A finite real variable: declared real (real implies finite), or forced
/// real by the premises.
fn real_binder(e: &Expr, forced: &[&Expr]) -> bool {
    let Node::Symbol(s) = e.node() else {
        return false;
    };
    s.custom_assumptions().is_empty()
        && !s.is_wild()
        && !s.is_wild_function()
        && s.subclass().is_none()
        && (s.given() == [(Fact::Real, true)]
            || bela_core::assume::facts(e).real() == Some(true)
            || (forced.contains(&e)
                && bela_core::assume::facts(e).finite() == Some(true)
                && bela_core::assume::facts(e).real() != Some(false)))
}

/// Symbols that some top-level conjunct of `premises` orders directly
/// against an exact rational, such as `r > 0` or `2 <= r`.
pub(super) fn forced_real<'a>(premises: &[&'a Expr]) -> Vec<&'a Expr> {
    let mut work: Vec<&'a Expr> = premises.to_vec();
    let mut out = Vec::new();
    let mut fuel = 256usize;
    while let Some(e) = work.pop() {
        let Some(left) = fuel.checked_sub(1) else {
            break;
        };
        fuel = left;
        if let Node::Compound(Compound::And, args) = e.node() {
            work.extend(args.iter());
            continue;
        }
        let Some((a, b, _)) = order(e) else { continue };
        for (side, other) in [(a, b), (b, a)] {
            if matches!(side.node(), Node::Symbol(_))
                && exact(other).is_some()
                && !out.contains(&side)
            {
                out.push(side);
            }
        }
    }
    out
}

impl<'a> Admission<'a> {
    pub(super) fn form(&mut self, e: &'a Expr) -> Option<Form> {
        let mut form = Form(vec![rational(0); linear::VARIABLES], rational(0));
        self.accumulate(e, &rational(1), &mut form, 0)?;
        let valid = form.0.iter().chain([&form.1]).all(bounded);
        valid.then_some(form)
    }

    fn accumulate(&mut self, e: &'a Expr, scale: &Q, out: &mut Form, depth: usize) -> Option<()> {
        self.remaining = self.remaining.checked_sub(1)?;
        if depth > 16 || !bounded(scale) {
            return None;
        }
        if let Some(q) = exact(e) {
            out.1 += scale * q;
            return Some(());
        }
        match e.node() {
            Node::Symbol(_) if real_binder(e, &self.forced_real) => {
                let i = if let Some(i) = self.binders.iter().position(|x| *x == e) {
                    i
                } else {
                    if self.binders.len() == linear::VARIABLES {
                        return None;
                    }
                    self.binders.push(e);
                    self.binders.len() - 1
                };
                out.0[i] += scale;
            }
            Node::Add(args) => {
                for a in args.iter() {
                    self.accumulate(a, scale, out, depth + 1)?;
                }
            }
            Node::Mul(args) => {
                let mut factor = scale.clone();
                let mut term = None;
                for a in args.iter() {
                    // Charge each product operand against the input budget.
                    self.remaining = self.remaining.checked_sub(1)?;
                    if let Some(q) = exact(a) {
                        factor *= q;
                        if !bounded(&factor) {
                            return None;
                        }
                    } else if term.replace(a).is_some() {
                        return None;
                    }
                }
                if let Some(term) = term {
                    self.accumulate(term, &factor, out, depth + 1)?;
                } else {
                    out.1 += factor;
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn exp_arg(&mut self, e: &'a Expr) -> Option<Form> {
        if exact(e) == Some(rational(1)) {
            Some(Form(vec![rational(0); linear::VARIABLES], rational(0)))
        } else {
            self.form(function(e, Func::Exp)?)
        }
    }
}

/// A difference bound x_to - x_from <= c. Node 0 is the fixed zero binder.
fn endpoints(row: &Linear) -> Option<(usize, usize)> {
    let (mut from, mut to) = (0, 0);
    for (i, c) in row.coefficients.iter().enumerate() {
        if *c == rational(0) {
            continue;
        }
        if *c == rational(1) && to == 0 {
            to = i + 1;
        } else if *c == rational(-1) && from == 0 {
            from = i + 1;
        } else {
            return None;
        }
    }
    Some((from, to))
}

struct Edge {
    from: usize,
    to: usize,
    cost: Q,
}

/// Bounded exact Bellman–Ford on strict-adjusted graph edges. Replay checks
/// the returned point with the original strict bounds, not the adjustment.
fn relax(edges: &[Edge], dist: &mut [Option<(Q, Vec<usize>)>]) -> bool {
    for _ in 0..dist.len() {
        let mut changed = false;
        for (i, edge) in edges.iter().enumerate() {
            let Some((d, path)) = &dist[edge.from] else {
                continue;
            };
            let candidate = d + &edge.cost;
            if dist[edge.to].as_ref().is_none_or(|(d, _)| candidate < *d) {
                let mut path = path.clone();
                path.push(i);
                dist[edge.to] = Some((candidate, path));
                changed = true;
            }
        }
        if !changed {
            return true;
        }
    }
    false
}

pub(super) fn ask(proposition: &Expr, premises: &[Expr]) -> Option<Certificate> {
    if premises.len() > 24 {
        return None;
    }
    proposition
        .context()
        .check_all(std::iter::once(proposition).chain(premises))
        .ok()?;
    let (a, b, strict) = order(proposition)?;
    if function(a, Func::Exp).is_none() && function(b, Func::Exp).is_none() {
        return None;
    }
    let mut admission = Admission {
        remaining: 256,
        ..Admission::default()
    };
    let (mut left, mut right) = (admission.exp_arg(a)?, admission.exp_arg(b)?);
    let mut rows = Vec::with_capacity(premises.len());
    for p in premises {
        let (a, b, strict) = order(p)?;
        rows.push(admission.form(a)?.compare(&admission.form(b)?, strict));
    }
    let n = admission.binders.len();
    left.0.truncate(n);
    right.0.truncate(n);
    for row in &mut rows {
        row.coefficients.truncate(n);
    }
    let query = left.compare(&right, strict);
    let (from, to) = endpoints(&query)?;
    // All nonzero rational cycle sums have magnitude at least 1/product.
    // A simple cycle/path has at most n+1 edges, so this perturbation
    // distinguishes strict ties without reversing unequal weights.
    let denominator = rows.iter().fold(rational((n + 2) as i64), |d, row| {
        d * Q::from_integer(row.constant.denom().clone())
    });
    if !bounded(&denominator) {
        return None;
    }
    let epsilon = denominator.recip();
    let edges: Vec<_> = rows
        .iter()
        .map(|row| {
            let (from, to) = endpoints(row)?;
            let mut cost = -&row.constant;
            if row.strict {
                cost -= &epsilon;
            }
            Some(Edge { from, to, cost })
        })
        .collect::<Option<_>>()?;
    let mut point = vec![Some((rational(0), vec![])); n + 1];
    if !relax(&edges, &mut point) {
        return None;
    }
    let zero = &point[0].as_ref()?.0;
    let model: Vec<_> = point
        .iter()
        .skip(1)
        .map(|x| Some(&x.as_ref()?.0 - zero))
        .collect::<Option<_>>()?;
    for (start, end, negative) in [(from, to, false), (to, from, true)] {
        let mut paths = vec![None; n + 1];
        paths[start] = Some((rational(0), vec![]));
        if !relax(&edges, &mut paths) {
            return None;
        }
        if let Some((_, path)) = paths[end].take() {
            let proof = Proof {
                left: left.clone(),
                right: right.clone(),
                strict,
                negative,
                premises: rows.clone(),
                model: model.clone(),
                sum: path.into_iter().map(|i| (i, rational(1))).collect(),
            };
            if let Some(cert) = Certificate::checked(Trace::ExpOrder(proof)) {
                return Some(cert);
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "exp_order/tests.rs"]
mod tests;

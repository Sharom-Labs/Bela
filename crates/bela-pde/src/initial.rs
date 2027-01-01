//! Initial data: `ics={u(x, 0): g(x)}`, with `u` on a curve (a surface for
//! more variables), and for the second order also a derivative there.

use bela_core::{Compound, Context, Expr, Result};
use bela_ode::ode::util::*;

use crate::algebra::{antiderivative, is_even, isolate, tidy};
use crate::check::{Candidate, agrees, holds};
use crate::constant::Waves;
use crate::problem::Problem;

/// `u = value` where each variable is the entry of `place`, a function of
/// the `parameters`; `derivative` is the variable of a normal derivative.
#[derive(Clone, Debug)]
pub struct Data {
    pub place: Vec<Expr>,
    pub parameters: Vec<Expr>,
    pub derivative: Option<Expr>,
    pub value: Expr,
}

impl Data {
    /// The entries of `ics`; an error for another form.
    pub fn read(c: &Context, function: &Expr, ics: &[(Expr, Expr)]) -> Result<Vec<Data>> {
        ics.iter()
            .map(|(at, value)| Data::one(c, function, at, value))
            .collect()
    }

    fn one(c: &Context, function: &Expr, at: &Expr, value: &Expr) -> Result<Data> {
        let variables = function.args();
        let same = |e: &Expr| {
            is_applied_undef(e)
                && head(e).map(|h| h.id()) == head(function).map(|h| h.id())
                && e.args().len() == variables.len()
        };
        let form = "Enter initial data of the form ics={u(x, 0): g(x)}";
        let (place, derivative) = if same(at) {
            (at.args().to_vec(), None)
        } else if is_kind(at, Compound::Subs) {
            let a = at.args();
            let (body, old, new) = (&a[0], a[1].args(), a[2].args());
            if !is_derivative(body) || body.args()[0] != *function {
                return value_err(form);
            }
            let by = bela_ode::ode::util::variables(body);
            let ([by], [old], [new]) = (by.as_slice(), old, new) else {
                return value_err(form);
            };
            let place = variables
                .iter()
                .map(|v| if v == old { new.clone() } else { v.clone() })
                .collect();
            (place, Some(by.clone()))
        } else {
            return value_err(form);
        };
        let parameters: Vec<Expr> = variables
            .iter()
            .filter(|v| place.iter().any(|e| has(e, v)))
            .cloned()
            .collect();
        let known = c.free_symbols(value);
        let stray = variables
            .iter()
            .any(|v| known.contains(v) && !parameters.contains(v));
        if parameters.len() + 1 != variables.len() || stray {
            return value_err(form);
        }
        Ok(Data {
            place,
            parameters,
            derivative,
            value: value.clone(),
        })
    }

    /// An expression in the variables at the place of the data.
    fn at(&self, problem: &Problem, e: &Expr) -> Result<Expr> {
        let names: Vec<(Expr, Expr)> = problem
            .variables
            .iter()
            .cloned()
            .zip(self.place.iter().cloned())
            .collect();
        xreplace(e, &names)
    }

    /// The data as an equation, for a message.
    pub fn text(&self, c: &Context, problem: &Problem) -> Result<String> {
        let at = match head(&problem.function) {
            Some(f) => sstr(&apply(c, &f, &self.place)?),
            None => String::new(),
        };
        let value = sstr(&self.value);
        Ok(match &self.derivative {
            Some(by) => format!("{at} = {value} for the derivative by {}", sstr(by)),
            None => format!("{at} = {value}"),
        })
    }

    /// Whether the solution meets the data wherever these are defined.
    pub fn holds(&self, c: &Context, problem: &Problem, solution: &Candidate) -> Result<bool> {
        match solution {
            Candidate::Explicit(u) => {
                let u = match &self.derivative {
                    Some(v) => diff(c, u, v)?,
                    None => u.clone(),
                };
                agrees(c, &self.at(problem, &u)?, &self.value)
            }
            Candidate::Implicit(..) if self.derivative.is_some() => Ok(false),
            Candidate::Implicit(l, r) => {
                let side = |e: &Expr| self.at(problem, &subs(c, e, &problem.value, &self.value)?);
                agrees(c, &side(l)?, &side(r)?)
            }
        }
    }
}

/// The solution of a quasilinear equation through the data, from its first
/// integrals (in the variables and `u`).
pub fn through_curve(
    c: &Context,
    problem: &Problem,
    integrals: &[Expr],
    data: &Data,
) -> Result<Option<Candidate>> {
    if data.derivative.is_some() {
        return Ok(None);
    }
    let u = &problem.value;
    let new: Vec<Expr> = data.parameters.iter().map(|p| dummy(c, &sstr(p))).collect();
    let names: Vec<(Expr, Expr)> = data.parameters.iter().cloned().zip(new.clone()).collect();
    let on_curve = Data {
        place: data
            .place
            .iter()
            .map(|e| xreplace(e, &names))
            .collect::<Result<_>>()?,
        value: xreplace(&data.value, &names)?,
        ..data.clone()
    };
    let there: Vec<Expr> = integrals
        .iter()
        .map(|e| subs(c, &on_curve.at(problem, e)?, u, &on_curve.value))
        .collect::<Result<_>>()?;
    for last in 0..integrals.len() {
        let mut left: Vec<usize> = (0..integrals.len()).filter(|i| *i != last).collect();
        let mut solved: Vec<(Expr, Expr)> = vec![];
        let mut open = new.clone();
        // Each of the other integrals gives one parameter of the curve.
        while let Some((i, s, value)) = one_parameter(c, integrals, &there, &left, &open, &solved)?
        {
            left.retain(|k| *k != i);
            open.retain(|p| *p != s);
            for (_, e) in &mut solved {
                *e = subs(c, e, &s, &value)?;
            }
            solved.push((s, value));
        }
        if !open.is_empty() {
            continue;
        }
        let right = c.subs_dict(&there[last], &solved)?;
        let relation = Candidate::Implicit(integrals[last].clone(), right.clone());
        let zero = dummy(c, "o");
        let mut candidates = vec![];
        if let Some(value) = isolate(c, &sub(c, &integrals[last], &right), &zero, u)? {
            let value = tidy(c, &subs(c, &value, &zero, &c.zero())?);
            // `x` for `sqrt(x**2)`: the data tell which one is meant.
            let branch = tidy(c, &c.powdenest_opts(&value, true, false)?);
            candidates.push(Candidate::Explicit(value.clone()));
            if branch != value {
                candidates.push(Candidate::Explicit(branch));
            }
        } else if !is_even(c, &sub(c, &integrals[last], &right), u)? {
            // A relation for `u` and `-u`, or one with a branch that misses
            // the data, leaves open which one is the solution.
            candidates.push(relation);
        }
        for s in candidates {
            if holds(c, problem, &s)? && data.holds(c, problem, &s)? {
                return Ok(Some(s));
            }
        }
    }
    Ok(None)
}

/// One integral that fixes one of the open parameters.
fn one_parameter(
    c: &Context,
    integrals: &[Expr],
    there: &[Expr],
    left: &[usize],
    open: &[Expr],
    solved: &[(Expr, Expr)],
) -> Result<Option<(usize, Expr, Expr)>> {
    for &i in left {
        let e = c.subs_dict(&there[i], solved)?;
        for s in open {
            if !has(&e, s) {
                continue;
            }
            let name = dummy(c, "K");
            if let Some(value) = isolate(c, &e, &name, s)? {
                let value = subs(c, &value, &name, &integrals[i])?;
                return Ok(Some((i, s.clone(), value)));
            }
        }
    }
    Ok(None)
}

/// The solution with two arbitrary functions of linear arguments through `u`
/// and one derivative on a coordinate line (d'Alembert's).
pub fn two_waves(
    c: &Context,
    problem: &Problem,
    waves: &Waves,
    data: &[Data],
) -> Result<Option<Candidate>> {
    let [first, second] = waves.along.as_slice() else {
        return Ok(None);
    };
    let (Some(value), Some(slope)) = (
        data.iter().find(|d| d.derivative.is_none()),
        data.iter().find(|d| d.derivative.is_some()),
    ) else {
        return Ok(None);
    };
    let (2, Some(by), [s]) = (data.len(), &slope.derivative, value.parameters.as_slice()) else {
        return Ok(None);
    };
    if value.place != slope.place || by == s {
        return Ok(None);
    }
    let rest = &waves.particular;
    // f(a(s)) + g(b(s)) = h and a_n*f'(a) + b_n*g'(b) = k on the line
    let (a, b) = (value.at(problem, first)?, value.at(problem, second)?);
    let (a_s, b_s) = (diff(c, &a, s)?, diff(c, &b, s)?);
    let (a_n, b_n) = (diff(c, first, by)?, diff(c, second, by)?);
    let h = sub(c, &value.value, &value.at(problem, rest)?);
    let k = sub(c, &slope.value, &slope.at(problem, &diff(c, rest, by)?)?);
    let whole = sub(c, &m2(c, &a_n, &b_s), &m2(c, &b_n, &a_s));
    if whole.is_zero() || [&a_s, &b_s, &whole].iter().any(|e| has(e, s)) {
        return Ok(None);
    }
    // f'(a) = (k*b_s - h'*b_n)/whole, so
    // u = h(B) - a_s*b_n/whole*(h(A) - h(B)) + a_s*b_s/whole*Integral(k, B..A)
    // for the points A and B of the line on the two characteristics.
    let name = dummy(c, "K");
    let (Some(at_a), Some(at_b)) = (isolate(c, &a, &name, s)?, isolate(c, &b, &name, s)?) else {
        return Ok(None);
    };
    let at_a = expand(c, &subs(c, &at_a, &name, first)?)?;
    let at_b = expand(c, &subs(c, &at_b, &name, second)?)?;
    let (h_a, h_b) = (subs(c, &h, s, &at_a)?, subs(c, &h, s, &at_b)?);
    let share = tidy(c, &neg(c, &div(c, &m2(c, &a_s, &b_n), &whole)));
    let flow = tidy(c, &div(c, &m2(c, &a_s, &b_s), &whole));
    let k = expand(c, &k)?;
    let whole = antiderivative(c, &k, s, &[])?;
    let between = if k.is_zero() || !has_integral(&whole) {
        sub(c, &subs(c, &whole, s, &at_a)?, &subs(c, &whole, s, &at_b)?)
    } else {
        integral_lim(c, &k, s, Some(&at_b), Some(&at_a))?
    };
    let u = Candidate::Explicit(add(
        c,
        vec![
            m2(c, &share, &h_a),
            m2(c, &tidy(c, &sub(c, &c.one(), &share)), &h_b),
            expand(c, &m2(c, &flow, &between))?,
            rest.clone(),
        ],
    ));
    if !holds(c, problem, &u)? {
        return Ok(None);
    }
    for d in data {
        if !d.holds(c, problem, &u)? {
            return Ok(None);
        }
    }
    Ok(Some(u))
}

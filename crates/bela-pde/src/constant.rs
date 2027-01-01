//! Linear equations with constant coefficients whose operator is a product
//! of first-order factors `a*D_x + b*D_y + g`: each gives an arbitrary
//! function along its characteristics, and is inverted for the right side.

use bela_core::function::FunctionHead;
use bela_core::{Context, Expr, Result};
use bela_ode::ode::util::*;
use bela_polytools::prelude::*;

use crate::algebra::{antiderivative, degree, exponential, ratio, tidy};
use crate::check::{Candidate, holds};
use crate::initial::{Data, two_waves};
use crate::problem::Problem;
use crate::source::by_linear_forms;

/// `operator(D_x, D_y) u = right`.
#[derive(Clone, Debug)]
pub struct ConstantCoefficients {
    /// The operator as a polynomial in `symbols`.
    pub operator: Expr,
    pub symbols: [Expr; 2],
    pub right: Expr,
}

/// `a*D_x + b*D_y + g`.
#[derive(Clone, Debug, PartialEq)]
struct Factor {
    a: Expr,
    b: Expr,
    g: Expr,
}

impl ConstantCoefficients {
    /// `None` for an equation of another form.
    pub fn new(c: &Context, problem: &Problem) -> Result<Option<ConstantCoefficients>> {
        let [_, _] = problem.variables.as_slice() else {
            return Ok(None);
        };
        let positive = [(bela_core::assume::Fact::Positive, true)];
        let symbols = [
            c.dummy(Some("a"), &positive, None)?,
            c.dummy(Some("b"), &positive, None)?,
        ];
        let mut unknowns = vec![(problem.value.clone(), c.one())];
        for (by, name) in &problem.derivatives {
            let powers = by
                .iter()
                .map(|v| symbols[usize::from(*v != problem.variables[0])].clone())
                .collect();
            unknowns.push((name.clone(), mul(c, powers)));
        }
        let form = expand(c, &problem.form)?;
        let mut operator = vec![];
        let mut zeros = vec![];
        for (name, power) in unknowns {
            let k = diff(c, &form, &name)?;
            let constant = c
                .free_symbols(&k)
                .iter()
                .all(|s| !problem.variables.contains(s) && *s != problem.value)
                && problem.derivatives.iter().all(|(_, p)| !has(&k, p))
                && applied_undefs(&k).is_empty();
            if !constant {
                return Ok(None);
            }
            operator.push(m2(c, &k, &power));
            zeros.push((name, c.zero()));
        }
        Ok(Some(ConstantCoefficients {
            operator: add(c, operator),
            symbols,
            right: neg(c, &c.subs_dict(&form, &zeros)?),
        }))
    }

    /// The first-order factors, repeated by their multiplicity, without a
    /// constant factor, which is returned too; `None` when there are others.
    fn factors(&self, c: &Context) -> Result<Option<(Expr, Vec<Factor>)>> {
        let [x, y] = &self.symbols;
        let (mut constant, parts) = c.factor_list(&self.operator, &self.symbols)?;
        let mut out: Vec<Factor> = vec![];
        for (part, times) in parts {
            let times = times.expr(c).as_number().and_then(num_to_i64);
            let Some(times) = times.and_then(|k| usize::try_from(k).ok()) else {
                return Ok(None);
            };
            let mut linear = vec![];
            if let Some(f) = Factor::new(c, &part, x, y)? {
                linear.push(f);
            } else {
                let by = if has(&part, x) { x } else { y };
                let lead = expand(c, &part)?;
                let Some(degree) = degree(c, &lead, by) else {
                    return Ok(None);
                };
                let top = coeff(c, &lead, &powi(c, by, degree as i64));
                if has(&top, x) || has(&top, y) {
                    return Ok(None);
                }
                constant = m2(c, &constant, &powi(c, &top, times as i64));
                // The roots can be complex: solve for a symbol without a sign.
                let name = dummy(c, "r");
                let roots = solve_for(c, &subs(c, &lead, by, &name)?, &name, Default::default())?;
                let mut whole = top;
                for r in roots {
                    let r = expand(c, &tidy(c, &r))?;
                    let Some(f) = Factor::new(c, &sub(c, by, &r), x, y)? else {
                        return Ok(None);
                    };
                    whole = m2(c, &whole, &sub(c, by, &r));
                    linear.push(f);
                }
                if linear.len() != degree || !expand(c, &sub(c, &whole, &lead))?.is_zero() {
                    return Ok(None);
                }
            }
            for f in linear {
                out.extend(std::iter::repeat_n(f, times));
            }
        }
        Ok(Some((constant, out)))
    }
}

impl Factor {
    fn new(c: &Context, e: &Expr, x: &Expr, y: &Expr) -> Result<Option<Factor>> {
        let e = expand(c, e)?;
        let (a, b) = (diff(c, &e, x)?, diff(c, &e, y)?);
        let zero = c.zero();
        let g = subs(c, &subs(c, &e, x, &zero)?, y, &zero)?;
        if [&a, &b, &g].iter().any(|k| has(k, x) || has(k, y)) || a.is_zero() && b.is_zero() {
            return Ok(None);
        }
        Ok(Some(Factor { a, b, g }))
    }

    /// The quantity that is constant along the characteristics.
    fn along(&self, c: &Context, x: &Expr, y: &Expr) -> Result<Expr> {
        let e = expand(c, &sub(c, &m2(c, &self.a, y), &m2(c, &self.b, x)))?;
        let e = if self.a.is_zero() {
            x.clone()
        } else if self.b.is_zero() {
            y.clone()
        } else {
            e
        };
        Ok(if c.could_extract_minus_sign(&e) {
            expand(c, &neg(c, &e))?
        } else {
            e
        })
    }

    /// The variable along the characteristics and its coefficient.
    fn direction<'e>(&'e self, x: &'e Expr, y: &'e Expr) -> (&'e Expr, &'e Expr) {
        if self.a.is_zero() {
            (y, &self.b)
        } else {
            (x, &self.a)
        }
    }

    /// One solution of `factor(v) = right`.
    fn invert(&self, c: &Context, right: &Expr, x: &Expr, y: &Expr) -> Result<Expr> {
        let (s, k) = self.direction(x, y);
        let growth = m2(c, &ratio(c, &self.g, k)?, s);
        let name = dummy(c, "K");
        // On the characteristic y = K + b/a*x.
        let shift = m2(
            c,
            &ratio(c, &self.b, &self.a).unwrap_or_else(|_| c.zero()),
            x,
        );
        let straight = !self.a.is_zero() && !self.b.is_zero();
        let mut body = right.clone();
        if straight {
            body = subs(c, &body, y, &a2(c, &name, &shift))?;
        }
        let body = m2(c, &div(c, &body, k), &exponential(c, &growth)?);
        let body = powsimp(c, &expand(c, &body)?);
        let mut whole = antiderivative(c, &body, s, std::slice::from_ref(&name))?;
        if straight {
            whole = subs(c, &whole, &name, &sub(c, y, &shift))?;
        }
        let r = expand(
            c,
            &powsimp(
                c,
                &expand(c, &m2(c, &whole, &exponential(c, &neg(c, &growth))?))?,
            ),
        )?;
        Ok(tidy(c, &r))
    }
}

/// Solutions `F(along_1) + G(along_2) + ... + particular`.
#[derive(Clone, Debug)]
pub struct Waves {
    pub along: Vec<Expr>,
    pub particular: Expr,
}

/// Names for the arbitrary functions: `first`, then letters the equation
/// does not have.
pub fn arbitrary_functions(
    problem: &Problem,
    first: &FunctionHead,
    count: usize,
) -> Result<Vec<FunctionHead>> {
    let mut taken: Vec<String> = applied_undefs(&problem.equation)
        .iter()
        .filter_map(head)
        .map(|h| h.name().to_string())
        .collect();
    taken.push(first.name().to_string());
    let mut out = vec![first.clone()];
    for name in ["F", "G", "H", "K", "L", "M", "P", "Q", "R", "S"] {
        if out.len() >= count {
            break;
        }
        if !taken.iter().any(|t| t == name) {
            out.push(FunctionHead::undefined(name, &[])?);
        }
    }
    Ok(out)
}

/// The general solution, one arbitrary function for each factor.
pub fn solve_constant_coefficients(
    c: &Context,
    problem: &Problem,
    equation: &ConstantCoefficients,
    solvefun: &FunctionHead,
    data: &[Data],
) -> Result<Option<Candidate>> {
    let [x, y] = problem.variables.as_slice() else {
        return Ok(None);
    };
    let Some((constant, factors)) = equation.factors(c)? else {
        return Ok(None);
    };
    let functions = arbitrary_functions(problem, solvefun, factors.len())?;
    if functions.len() < factors.len() || factors.is_empty() {
        return Ok(None);
    }
    let mut terms = vec![];
    for (i, f) in factors.iter().enumerate() {
        let before = factors[..i].iter().filter(|e| *e == f).count();
        let (s, k) = f.direction(x, y);
        let along = f.along(c, x, y)?;
        let decay = exponential(c, &neg(c, &m2(c, &ratio(c, &f.g, k)?, s)))?;
        let value = apply(c, &functions[i], std::slice::from_ref(&along))?;
        terms.push(mul(c, vec![powi(c, s, before as i64), decay, value]));
    }
    let mut rest = c.zero();
    if !equation.right.is_zero() {
        let (operator, right) = (&equation.operator, &equation.right);
        let by_forms = if applied_undefs(right).is_empty() {
            None
        } else {
            by_linear_forms(c, operator, &equation.symbols, right, x, y)?
        };
        let holding = match by_forms {
            Some(e) if holds(c, problem, &Candidate::Explicit(e.clone()))? => Some(e),
            _ => None,
        };
        let particular = if let Some(e) = holding {
            e
        } else {
            let mut e = div(c, right, &constant);
            for f in &factors {
                e = f.invert(c, &e, x, y)?;
            }
            e
        };
        terms.push(particular.clone());
        rest = particular;
    }
    if !data.is_empty() {
        let simple = factors
            .iter()
            .enumerate()
            .all(|(i, f)| f.g.is_zero() && !factors[..i].contains(f));
        if !simple {
            return Ok(None);
        }
        let waves = Waves {
            along: factors
                .iter()
                .map(|f| f.along(c, x, y))
                .collect::<Result<_>>()?,
            particular: rest,
        };
        return two_waves(c, problem, &waves, data);
    }
    let candidate = Candidate::Explicit(add(c, terms));
    Ok(holds(c, problem, &candidate)?.then_some(candidate))
}

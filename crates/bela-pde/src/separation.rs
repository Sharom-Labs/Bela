//! Heat, wave, and Laplace equations on an interval with homogeneous
//! conditions at its two ends, by separation of variables: a sum of
//! eigenfunctions with the coefficients of the other data.

use bela_core::{Context, Expr, Func, Result};
use bela_ode::ode::util::*;

use crate::algebra::{degree, generic_arm, ratio, root, tidy};
use crate::check::{Candidate, holds, vanishes};
use crate::constant::ConstantCoefficients;
use crate::initial::Data;
use crate::pieces::{Piece, pieces};
use crate::problem::Problem;

/// `u` or its normal derivative where the variable is `at`.
struct Side<'a> {
    at: Expr,
    data: &'a Data,
}

/// The eigenfunctions of `X'' = -m**2*X` on `start + (0, length)`, for the
/// `m = k*pi/length` with whole `k`, or `k` half an odd number.
struct Eigenfunctions {
    x: Expr,
    start: Expr,
    length: Expr,
    shape: Func,
    halves: bool,
}

type Factor = Box<dyn Fn(&Context, &Expr) -> Result<Expr>>;

/// The other data: the function on one side and what multiplies its
/// coefficients, for `m` and for `m = 0`.
struct Part {
    given: Expr,
    factor: Factor,
    constant: Expr,
}

/// The solution, `None` for an equation or data of another form.
pub fn solve_separated(c: &Context, problem: &Problem, data: &[Data]) -> Result<Option<Candidate>> {
    let Some(q) = ConstantCoefficients::new(c, problem)? else {
        return Ok(None);
    };
    if !q.right.is_zero() || problem.order() != 2 {
        return Ok(None);
    }
    for i in 0..2 {
        let (x, t) = (&problem.variables[i], &problem.variables[1 - i]);
        let (Some(ends), Some(others)) = (sides(data, x), sides(data, t)) else {
            continue;
        };
        if ends.len() != 2
            || ends.len() + others.len() != data.len()
            || ends.iter().any(|s| !s.data.value.is_zero())
            || ends[0].at == ends[1].at
        {
            continue;
        }
        let Some((order, rate)) = rate(c, &q, i)? else {
            continue;
        };
        let Some(all) = eigenfunctions(c, x, &ends) else {
            continue;
        };
        let Some(parts) = parts(c, t, order, &rate, &others)? else {
            continue;
        };
        if let Some(u) = series(c, problem, &all, &parts, &ends)? {
            return Ok(Some(Candidate::Explicit(u)));
        }
    }
    Ok(None)
}

/// The data given on lines where `v` is constant.
fn sides<'a>(data: &'a [Data], v: &Expr) -> Option<Vec<Side<'a>>> {
    let mut out = vec![];
    for d in data {
        let [s] = d.parameters.as_slice() else {
            return None;
        };
        let at = d.place.iter().find(|e| *e != s)?;
        if s == v {
            continue;
        }
        let normal = d.derivative.as_ref().is_none_or(|by| by == v);
        if has(at, s) || !normal {
            return None;
        }
        out.push(Side {
            at: at.clone(),
            data: d,
        });
    }
    Some(out)
}

/// The order `n` and `k` of an equation `diff(u, t, n) = k*diff(u, x, 2)`.
fn rate(c: &Context, q: &ConstantCoefficients, x: usize) -> Result<Option<(usize, Expr)>> {
    let (x, t) = (&q.symbols[x], &q.symbols[1 - x]);
    let Some(order) = degree(c, &q.operator, t) else {
        return Ok(None);
    };
    let second = coeff(c, &q.operator, &powi(c, x, 2));
    let first = coeff(c, &q.operator, &powi(c, t, order as i64));
    let rest = sub(
        c,
        &q.operator,
        &a2(
            c,
            &m2(c, &second, &powi(c, x, 2)),
            &m2(c, &first, &powi(c, t, order as i64)),
        ),
    );
    if order == 0 || second.is_zero() || first.is_zero() || !expand(c, &rest)?.is_zero() {
        return Ok(None);
    }
    Ok(Some((order, neg(c, &ratio(c, &second, &first)?))))
}

fn eigenfunctions(c: &Context, x: &Expr, ends: &[Side]) -> Option<Eigenfunctions> {
    let (mut low, mut high) = (&ends[0], &ends[1]);
    let length = sub(c, &high.at, &low.at);
    let backward = is_positive(&neg(c, &length)) == Some(true)
        || is_positive(&length) != Some(true) && c.could_extract_minus_sign(&length);
    if backward {
        (low, high) = (high, low);
    }
    let free_low = low.data.derivative.is_some();
    Some(Eigenfunctions {
        x: x.clone(),
        start: low.at.clone(),
        length: sub(c, &high.at, &low.at),
        shape: if free_low { Func::Cos } else { Func::Sin },
        halves: free_low != high.data.derivative.is_some(),
    })
}

/// How the data by `t` enter.
fn parts(
    c: &Context,
    t: &Expr,
    order: usize,
    k: &Expr,
    data: &[Side],
) -> Result<Option<Vec<Part>>> {
    let known = is_positive(k);
    let value = data.iter().find(|s| s.data.derivative.is_none());
    let slope = data.iter().find(|s| s.data.derivative.is_some());
    match (order, data, value, slope) {
        // Forward in time only: a sum for the other direction diverges.
        (1, [_], Some(v), None) if known != Some(false) => {
            let (k, since) = (k.clone(), sub(c, t, &v.at));
            Ok(Some(vec![Part {
                given: v.data.value.clone(),
                factor: Box::new(move |c, m| {
                    exp(
                        c,
                        &neg(c, &mul(c, vec![k.clone(), powi(c, m, 2), since.clone()])),
                    )
                }),
                constant: c.one(),
            }]))
        }
        (2, [_, _], Some(v), Some(s)) if v.at == s.at && known != Some(false) => {
            let since = sub(c, t, &v.at);
            let speed = root(c, k);
            let (w, along) = (speed.clone(), since.clone());
            Ok(Some(vec![
                Part {
                    given: v.data.value.clone(),
                    factor: Box::new(move |c, m| {
                        f1(
                            c,
                            Func::Cos,
                            &mul(c, vec![w.clone(), m.clone(), along.clone()]),
                        )
                    }),
                    constant: c.one(),
                },
                Part {
                    given: s.data.value.clone(),
                    constant: since.clone(),
                    factor: Box::new(move |c, m| {
                        let w = m2(c, &speed, m);
                        Ok(div(c, &f1(c, Func::Sin, &m2(c, &w, &since))?, &w))
                    }),
                },
            ]))
        }
        (2, [a, b], _, None) if is_positive(&neg(c, k)) == Some(true) && a.at != b.at => {
            let speed = root(c, &neg(c, k));
            let part = |here: &Side, there: &Side| {
                let (from, to) = (sub(c, t, &there.at), sub(c, &here.at, &there.at));
                let (from, to) = if c.could_extract_minus_sign(&to) {
                    (neg(c, &from), neg(c, &to))
                } else {
                    (from, to)
                };
                let speed = speed.clone();
                Part {
                    given: here.data.value.clone(),
                    constant: div(c, &from, &to),
                    factor: Box::new(move |c, m| {
                        let w = m2(c, &speed, m);
                        let up = f1(c, Func::Sinh, &m2(c, &w, &from))?;
                        Ok(div(c, &up, &f1(c, Func::Sinh, &m2(c, &w, &to))?))
                    }),
                }
            };
            Ok(Some(vec![part(a, b), part(b, a)]))
        }
        _ => Ok(None),
    }
}

fn is_positive(e: &Expr) -> Option<bool> {
    bela_core::assume::facts(e).positive()
}

impl Eigenfunctions {
    /// `m` for the number `k` of the eigenfunction, from 1 (0 is the constant).
    fn frequency(&self, c: &Context, k: &Expr) -> Expr {
        let k = if self.halves {
            sub(c, k, &rat(c, 1, 2))
        } else {
            k.clone()
        };
        div(c, &m2(c, &together_or(c, &k), &c.pi()), &self.length)
    }

    fn at(&self, c: &Context, m: &Expr) -> Result<Expr> {
        f1(c, self.shape, &m2(c, m, &sub(c, &self.x, &self.start)))
    }

    /// `f` as a finite sum: the numbers of the eigenfunctions with their
    /// coefficients.
    fn finite(&self, c: &Context, f: &Expr) -> Result<Option<Vec<(i64, Expr)>>> {
        let mut out = vec![];
        for term in c.make_add_args(&expand(c, f)?) {
            let (k, body) = as_independent(c, &term, std::slice::from_ref(&self.x), Some(false));
            if term.is_zero() {
                continue;
            }
            if body.is_one() {
                if self.shape != Func::Cos || self.halves {
                    return Ok(None);
                }
                out.push((0, k));
                continue;
            }
            if !is_func(&body, self.shape) {
                return Ok(None);
            }
            let rate = diff(c, &body.args()[0], &self.x)?;
            let number = tidy(c, &div(c, &m2(c, &rate, &self.length), &c.pi()));
            let number = if self.halves {
                a2(c, &number, &rat(c, 1, 2))
            } else {
                number
            };
            let Some(i) = number.as_number().and_then(num_to_i64).filter(|i| *i > 0) else {
                return Ok(None);
            };
            let same = self.at(c, &self.frequency(c, &int(c, i)))?;
            if !vanishes(c, &sub(c, &same, &body))? {
                return Ok(None);
            }
            out.push((i, k));
        }
        Ok(Some(out))
    }

    /// The interval, in parts where `f` has corners or jumps.
    fn parts(&self, c: &Context, f: &Expr) -> Result<Vec<Piece>> {
        if let Some(all) = pieces(c, f, &self.x, &self.start, &self.length)? {
            return Ok(all);
        }
        Ok(vec![Piece {
            from: self.start.clone(),
            to: a2(c, &self.start, &self.length),
            body: f.clone(),
        }])
    }

    /// `2/length*Integral(f*X_n)`.
    fn coefficient(&self, c: &Context, f: &Expr, n: &Expr) -> Result<Option<Expr>> {
        let mut sum = vec![];
        for part in self.parts(c, f)? {
            let Some(k) = self.coefficient_on(c, &part, n)? else {
                return Ok(None);
            };
            sum.push(k);
        }
        Ok(Some(match sum.as_slice() {
            [k] => k.clone(),
            _ => c.factor_terms(&expand(c, &add(c, sum))?, false, false, true),
        }))
    }

    /// The same over a part; its value is compared for the first `n`.
    fn coefficient_on(&self, c: &Context, part: &Piece, n: &Expr) -> Result<Option<Expr>> {
        let m = self.frequency(c, n);
        let (from, to, f) = (part.from.clone(), part.to.clone(), &part.body);
        let front = div(c, &int(c, 2), &self.length);
        let body = m2(c, f, &self.at(c, &m)?);
        let open = m2(
            c,
            &front,
            &integral_lim(c, &body, &self.x, Some(&from), Some(&to))?,
        );
        if !applied_undefs(f).is_empty() {
            return Ok(Some(open));
        }
        let whole = match integrate(c, &expand(c, &body)?, &self.x) {
            Ok(r) => generic_arm(&r)?,
            Err(bela_core::Error::NotImplemented(_)) => return Ok(Some(open)),
            Err(e) => return Err(e),
        };
        if has_integral(&whole) {
            return Ok(Some(open));
        }
        let value = sub(
            c,
            &subs(c, &whole, &self.x, &to)?,
            &subs(c, &whole, &self.x, &from)?,
        );
        let value = c.factor_terms(&expand(c, &m2(c, &front, &value))?, false, false, true);
        // Generic in n: a term of `f` can be one of the eigenfunctions.
        let below = numer_denom(c, &value).1;
        for i in 1..100 {
            if subs(c, &below, n, &int(c, i))?.is_zero() {
                return Ok(Some(open));
            }
        }
        for i in 1..5 {
            let i = int(c, i);
            let rest = sub(c, &subs(c, &value, n, &i)?, &subs(c, &open, n, &i)?);
            if !vanishes(c, &rest)? {
                return Ok(Some(open));
            }
        }
        Ok(Some(value))
    }

    fn mean(&self, c: &Context, f: &Expr) -> Result<Expr> {
        let mut sum = vec![];
        for part in self.parts(c, f)? {
            sum.push(self.mean_on(c, &part)?);
        }
        expand(c, &add(c, sum))
    }

    fn mean_on(&self, c: &Context, part: &Piece) -> Result<Expr> {
        let (from, to, f) = (part.from.clone(), part.to.clone(), &part.body);
        let open = integral_lim(c, f, &self.x, Some(&from), Some(&to))?;
        let value = if applied_undefs(f).is_empty() {
            match integrate(c, f, &self.x) {
                Ok(r) if !has_integral(&r) => sub(
                    c,
                    &subs(c, &generic_arm(&r)?, &self.x, &to)?,
                    &subs(c, &generic_arm(&r)?, &self.x, &from)?,
                ),
                _ => open.clone(),
            }
        } else {
            open.clone()
        };
        let value = if vanishes(c, &sub(c, &value, &open))? {
            value
        } else {
            open
        };
        expand(c, &div(c, &value, &self.length))
    }
}

fn together_or(c: &Context, e: &Expr) -> Expr {
    together(c, e).unwrap_or_else(|_| e.clone())
}

fn series(
    c: &Context,
    problem: &Problem,
    all: &Eigenfunctions,
    parts: &[Part],
    ends: &[Side],
) -> Result<Option<Expr>> {
    let known = c.free_symbols(&problem.equation);
    let name = ["n", "m", "k", "j"]
        .into_iter()
        .map(|s| {
            c.symbol_with(
                s,
                &[
                    (bela_core::assume::Fact::Integer, true),
                    (bela_core::assume::Fact::Positive, true),
                ],
            )
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .find(|n| {
            let taken = |e: &Expr| c.free_symbols(e).iter().any(|s| sstr(s) == sstr(n));
            !known.iter().any(|s| sstr(s) == sstr(n))
                && !parts.iter().any(|p| taken(&p.given))
                && !taken(&all.length)
        });
    let Some(n) = name else {
        return Ok(None);
    };
    let mut finite = vec![];
    let mut general = vec![];
    for p in parts {
        if let Some(found) = all.finite(c, &p.given)? {
            for (i, k) in found {
                finite.push(if i == 0 {
                    m2(c, &k, &p.constant)
                } else {
                    let m = all.frequency(c, &int(c, i));
                    mul(c, vec![k, (p.factor)(c, &m)?, all.at(c, &m)?])
                });
            }
            continue;
        }
        if all.shape == Func::Cos && !all.halves {
            finite.push(m2(c, &all.mean(c, &p.given)?, &p.constant));
        }
        let Some(k) = all.coefficient(c, &p.given, &n)? else {
            return Ok(None);
        };
        general.push(m2(c, &k, &(p.factor)(c, &all.frequency(c, &n))?));
    }
    let sum = m2(c, &add(c, general), &all.at(c, &all.frequency(c, &n))?);
    // Each term on its own solves the equation and vanishes at the ends.
    let mut tests = vec![add(c, finite.clone())];
    for i in 1..4 {
        tests.push(subs(c, &sum, &n, &int(c, i))?);
    }
    for u in tests.iter().filter(|u| !u.is_zero()) {
        if !holds(c, problem, &Candidate::Explicit(u.clone()))? {
            return Ok(None);
        }
        for end in ends {
            let u = match &end.data.derivative {
                Some(v) => diff(c, u, v)?,
                None => u.clone(),
            };
            if !vanishes(c, &subs(c, &u, &all.x, &end.at)?)? {
                return Ok(None);
            }
        }
    }
    if !sum.is_zero() {
        finite.push(c.sum1(&sum, &n, &c.one(), &c.oo())?);
    }
    Ok(Some(add(c, finite)))
}

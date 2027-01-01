//! Antiderivatives, inverses, and linear algebra for the methods here.

use bela_core::ext::solve::SolveFlags;
use bela_core::hash::{ExprMap, ExprSet};
use bela_core::{Compound, Context, Error, Expr, Func, Node, Result};
use bela_eval::Complex64;
use bela_ode::ode::util::*;

use crate::check::{agrees, concrete};
use crate::numbers::Values;
use crate::work::within;

/// The parts of a sum.
pub fn terms(c: &Context, e: &Expr) -> Vec<Expr> {
    c.make_add_args(e)
}

/// The shorter one of `e` and its simplified form.
pub fn tidy(c: &Context, e: &Expr) -> Expr {
    const LARGE: i64 = 80;
    if c.count_ops(e) > LARGE || has_integral(e) {
        return e.clone();
    }
    match simplify(c, e) {
        Ok(s) if c.count_ops(&s) <= c.count_ops(e) => s,
        _ => e.clone(),
    }
}

/// A square root, `a` for `a**2` of any sign: only even functions of it are
/// used, or both signs.
pub fn root(c: &Context, k: &Expr) -> Expr {
    let half = |e: &Expr| match e.node() {
        Node::Pow([b, p]) => match p.as_number().and_then(num_to_i64) {
            Some(n) if n % 2 == 0 => powi(c, b, n / 2),
            _ => sqrt(c, e),
        },
        _ => sqrt(c, e),
    };
    mul(c, c.make_mul_args(k).iter().map(half).collect())
}

/// A ratio in lowest terms.
pub fn ratio(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    let r = div(c, a, b);
    if is_number(&r) || is_symbol(&r) {
        return Ok(r);
    }
    let short = cancel(c, &r).unwrap_or_else(|_| r.clone());
    Ok(if c.count_ops(&short) <= c.count_ops(&r) + 2 {
        short
    } else {
        r
    })
}

/// An antiderivative of `f` by `x` for general values of the parameters; an
/// unevaluated integral when none is found. An integral that also has one of
/// the `constants`, which later become expressions in `x`, gets its own
/// variable of integration.
pub fn antiderivative(c: &Context, f: &Expr, x: &Expr, constants: &[Expr]) -> Result<Expr> {
    if f.is_zero() {
        return Ok(c.zero());
    }
    let (outer, inner) = as_independent(c, f, std::slice::from_ref(x), Some(false));
    let expanded = expand(c, &inner)?;
    let parts = terms(c, &expanded);
    let mut out = vec![];
    for candidate in [&expanded, &inner] {
        let whole = match closed_form(c, candidate, x)? {
            Some(r) => r,
            None => continue,
        };
        if !has_integral(&whole) {
            return Ok(m2(c, &outer, &whole));
        }
        if expanded == inner {
            break;
        }
    }
    for t in &parts {
        let r = match closed_form(c, t, x)? {
            Some(r) => r,
            None => integral(c, t, x)?,
        };
        out.push(if has_integral(&r) {
            let (k, body) = as_independent(c, t, std::slice::from_ref(x), Some(false));
            m2(c, &k, &own_variable(c, &body, x, constants)?)
        } else {
            r
        });
    }
    Ok(m2(c, &outer, &add(c, out)))
}

/// What `integrate` gives for general parameters, within a limit of work.
/// For a symbolic power of a function its derivative has to be `f` for `x` of
/// either sign: some forms hold on one side of zero only. A hypergeometric
/// form of such a power is of no use for the steps that follow.
fn closed_form(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    const WORK: u64 = 1_000_000;
    let whole = match within(WORK, || integrate(c, f, x))? {
        Some(Ok(r)) => match generic_arm(&r) {
            Ok(r) => r,
            Err(Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
        },
        None | Some(Err(Error::NotImplemented(_))) => return Ok(None),
        Some(Err(e)) => return Err(e),
    };
    let risky = has_where(
        f,
        |e| matches!(e.node(), Node::Pow([b, p]) if b != x && has(b, x) && !is_number(p)),
    );
    let heavy = [Func::Hyper, Func::Meijerg, Func::Lerchphi, Func::Appellf1];
    if risky && heavy.iter().any(|h| has_func(&whole, *h)) {
        return Ok(None);
    }
    if risky && !has_integral(&whole) && !agrees(c, &diff(c, &whole, x)?, f)? {
        return Ok(None);
    }
    Ok(Some(whole))
}

fn own_variable(c: &Context, body: &Expr, x: &Expr, constants: &[Expr]) -> Result<Expr> {
    if !constants.iter().any(|k| has(body, k)) {
        return integral(c, body, x);
    }
    let taken = c.free_symbols(body);
    let name = ["xi", "eta", "zeta", "tau", "sigma"]
        .iter()
        .map(|n| symbol(c, n))
        .find(|s| !taken.contains(s))
        .unwrap_or_else(|| dummy(c, "xi"));
    integral_lim(c, &subs(c, body, x, &name)?, &name, None, Some(x))
}

/// The value for general parameters of a piecewise result.
pub fn generic_arm(e: &Expr) -> Result<Expr> {
    let mut e = e.clone();
    for _ in 0..8 {
        let found = atoms_where(&e, |n| is_func(n, Func::Piecewise));
        let Some(p) = found.first() else {
            break;
        };
        let arms = p.args();
        let general = arms.iter().find(|a| {
            let condition = &a.args()[1];
            is_true(condition) || is_kind(condition, Compound::Unequality) || general_and(condition)
        });
        let Some(arm) = general else {
            return not_impl("a piecewise antiderivative");
        };
        e = xreplace(&e, &[(p.clone(), arm.args()[0].clone())])?;
    }
    Ok(e)
}

fn general_and(condition: &Expr) -> bool {
    matches!(condition.node(), Node::Compound(Compound::And | Compound::Or, a)
        if a.iter().all(|x| is_kind(x, Compound::Unequality)))
}

/// A first integral without its logarithms: `log(a) + 2*log(b) + d` is
/// constant where `a*b**2*exp(d)` is. The first logarithm that has `of`
/// gets the power one.
pub fn without_logarithms(c: &Context, e: &Expr, of: Option<&Expr>) -> Result<Expr> {
    let expanded = c.expand_mul_(e);
    let mut logs = vec![];
    let mut rest = vec![];
    for t in terms(c, &expanded) {
        let factors = c.make_mul_args(&t);
        let at: Vec<usize> = (0..factors.len())
            .filter(|&i| is_func(&factors[i], Func::Log))
            .collect();
        if let [i] = at.as_slice() {
            let coefficient = mul(
                c,
                factors
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| j != i)
                    .map(|(_, f)| f.clone())
                    .collect(),
            );
            logs.push((coefficient, factors[*i].args()[0].clone()));
        } else {
            rest.push(t);
        }
    }
    let first = logs.iter().find(|(_, a)| of.is_none_or(|v| has(a, v)));
    let Some((unit, _)) = first.cloned() else {
        return Ok(e.clone());
    };
    if of.is_some_and(|v| has(&unit, v)) {
        return Ok(e.clone());
    }
    let mut factors = vec![];
    for (k, a) in logs {
        factors.push(pow(c, &a, &ratio(c, &k, &unit)?));
    }
    if !rest.is_empty() {
        factors.push(exponential(c, &div(c, &add(c, rest), &unit))?);
    }
    Ok(mul(c, factors))
}

/// `exp(e)` with powers for the logarithms in the sum `e`.
pub fn exponential(c: &Context, e: &Expr) -> Result<Expr> {
    let mut factors = vec![];
    let mut rest = vec![];
    for t in terms(c, &expand(c, e)?) {
        let parts = c.make_mul_args(&t);
        let logs: Vec<&Expr> = parts.iter().filter(|p| is_func(p, Func::Log)).collect();
        if let [l] = logs.as_slice() {
            let k = mul(c, parts.iter().filter(|p| p != l).cloned().collect());
            factors.push(pow(c, &l.args()[0], &k));
        } else {
            rest.push(t);
        }
    }
    factors.push(exp(c, &add(c, rest))?);
    Ok(mul(c, factors))
}

/// `v` from `e = target`. The branch is the one where all symbols are
/// positive; it is tested at numbers.
pub fn isolate(c: &Context, e: &Expr, target: &Expr, v: &Expr) -> Result<Option<Expr>> {
    if let Some(r) = unwrap(c, e, target, v)?
        && inverts(c, e, target, v, &r)?
    {
        return Ok(Some(r));
    }
    let flags = SolveFlags {
        generic_affine: true,
        check: false,
        simplify: Some(false),
        ..SolveFlags::default()
    };
    for r in solve_for(c, &sub(c, e, target), v, flags).unwrap_or_default() {
        if !has(&r, v) && inverts(c, e, target, v, &r)? {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

fn unwrap(c: &Context, e: &Expr, target: &Expr, v: &Expr) -> Result<Option<Expr>> {
    let mut e = e.clone();
    let mut target = target.clone();
    for _ in 0..24 {
        if e == *v {
            return Ok(Some(target));
        }
        if !has(&e, v) {
            return Ok(None);
        }
        match e.node() {
            Node::Add(_) | Node::Mul(_) => {
                let sum = is_add(&e);
                let (outer, inner) = as_independent(c, &e, std::slice::from_ref(v), Some(sum));
                if sum {
                    target = sub(c, &target, &outer);
                } else {
                    target = div(c, &target, &outer);
                }
                if inner == e {
                    // Linear in `v`, perhaps over a denominator with `v`.
                    let (n, d) = numer_denom(c, &together(c, &e)?);
                    let whole = c.expand_mul_(&sub(c, &n, &m2(c, &target, &d)));
                    let slope = cancel(c, &diff(c, &whole, v)?)?;
                    if has(&slope, v) || slope.is_zero() {
                        return Ok(None);
                    }
                    let rest = subs(c, &whole, v, &c.zero())?;
                    return Ok(Some(ratio(c, &neg(c, &rest), &slope)?));
                }
                e = inner;
            }
            Node::Pow([b, p]) => {
                let (b, p) = (b.clone(), p.clone());
                if !has(&p, v) {
                    target = pow(c, &target, &powi(c, &p, -1));
                    e = b;
                } else if !has(&b, v) {
                    target = div(c, &log(c, &target)?, &log(c, &b)?);
                    e = p;
                } else {
                    return Ok(None);
                }
            }
            Node::Func(f, a) if a.len() == 1 => {
                target = match f {
                    Func::Log => exp(c, &target)?,
                    Func::Exp => log(c, &target)?,
                    Func::Sin => f1(c, Func::Asin, &target)?,
                    Func::Cos => f1(c, Func::Acos, &target)?,
                    Func::Tan => f1(c, Func::Atan, &target)?,
                    Func::Asin => f1(c, Func::Sin, &target)?,
                    Func::Acos => f1(c, Func::Cos, &target)?,
                    Func::Atan => f1(c, Func::Tan, &target)?,
                    Func::Sinh => f1(c, Func::Asinh, &target)?,
                    Func::Asinh => f1(c, Func::Sinh, &target)?,
                    Func::Tanh => f1(c, Func::Atanh, &target)?,
                    Func::Atanh => f1(c, Func::Tanh, &target)?,
                    _ => return Ok(None),
                };
                e = a[0].clone();
            }
            _ => return Ok(None),
        }
    }
    Ok(None)
}

/// Positive numbers for the free symbols of some expressions.
struct Numbers {
    symbols: Vec<Expr>,
}

impl Numbers {
    fn new(c: &Context, all: &[&Expr]) -> Numbers {
        let mut symbols = ExprSet::default();
        for e in all {
            symbols.extend(free(c, e));
        }
        let mut symbols: Vec<Expr> = symbols.into_iter().collect();
        bela_core::order::ordered(&mut symbols);
        Numbers { symbols }
    }

    fn at(&self, round: usize) -> Vec<Complex64> {
        const VALUES: [f64; 9] = [0.71, 1.37, 0.53, 1.19, 0.89, 0.43, 1.61, 0.67, 1.03];
        (0..self.symbols.len())
            .map(|i| {
                let v = VALUES[(2 * i + 5 * round) % 9] + 0.013 * (i / 9) as f64;
                let whole = bela_core::assume::facts(&self.symbols[i]).integer() == Some(true);
                Complex64::new(if whole { (2.0 * v).ceil() } else { v }, 0.0)
            })
            .collect()
    }
}

/// Whether `r` gives `v` back when `target` is the value of `e`.
fn inverts(c: &Context, e: &Expr, target: &Expr, v: &Expr, r: &Expr) -> Result<bool> {
    let (e, r) = (concrete(c, e)?, concrete(c, r)?);
    let numbers = Numbers::new(c, &[&e, &r, target, v]);
    let Some(place) = numbers.symbols.iter().position(|s| s == target) else {
        return Ok(false);
    };
    let compile = |x: &Expr| Values::compile(c, &numbers.symbols, std::slice::from_ref(x));
    let (Some(value), Some(back), Some(own)) = (compile(&e)?, compile(&r)?, compile(v)?) else {
        return Ok(false);
    };
    let mut good = 0;
    for round in 0..6 {
        let mut at = numbers.at(round);
        let Some(k) = value.at(&at) else {
            continue;
        };
        at[place] = k[0];
        let (Some(x), Some(y)) = (back.at(&at), own.at(&at)) else {
            continue;
        };
        if (x[0] - y[0]).norm() > 1e-7 * (1.0 + y[0].norm()) {
            return Ok(false);
        }
        good += 1;
    }
    Ok(good >= 2)
}

/// The rank of the derivatives of `functions` by `variables` at a point.
pub fn rank(c: &Context, functions: &[Expr], variables: &[Expr]) -> Result<usize> {
    let mut entries = vec![];
    for f in functions {
        let f = concrete(c, f)?;
        for v in variables {
            entries.push(diff(c, &f, v)?);
        }
    }
    let all: Vec<&Expr> = entries.iter().chain(variables).collect();
    let numbers = Numbers::new(c, &all);
    let Some(program) = Values::compile(c, &numbers.symbols, &entries)? else {
        return Ok(0);
    };
    let mut best = 0;
    for round in 0..4 {
        let Some(values) = program.at(&numbers.at(round)) else {
            continue;
        };
        let mut rows: Vec<Vec<Complex64>> = values
            .chunks(variables.len())
            .map(|r| {
                let size = r.iter().map(|z| z.norm()).fold(0.0, f64::max);
                // Below that it is what rounding leaves of zero.
                let size = if size < 1e-10 { f64::INFINITY } else { size };
                r.iter().map(|z| z / size).collect()
            })
            .collect();
        best = best.max(numeric_rank(&mut rows));
    }
    Ok(best)
}

fn numeric_rank(rows: &mut [Vec<Complex64>]) -> usize {
    let width = rows.first().map_or(0, Vec::len);
    let mut done = 0;
    for j in 0..width {
        let Some(p) = (done..rows.len())
            .max_by(|&a, &b| rows[a][j].norm().total_cmp(&rows[b][j].norm()))
            .filter(|&p| rows[p][j].norm() > 1e-8)
        else {
            continue;
        };
        rows.swap(done, p);
        let pivot = rows[done].clone();
        for row in &mut rows[done + 1..] {
            let k = row[j] / pivot[j];
            for (x, y) in row.iter_mut().zip(&pivot) {
                *x -= k * y;
            }
        }
        done += 1;
    }
    done
}

/// A basis of the constants `k` with `sum(k[j]*columns[j]) = 0`, for
/// expressions that are independent when they differ in the `variables`.
pub fn relations(c: &Context, columns: &[Expr], variables: &[Expr]) -> Result<Vec<Vec<Expr>>> {
    let mut index: ExprMap<usize> = ExprMap::default();
    let mut rows: Vec<Vec<Expr>> = vec![];
    let n = columns.len();
    for (j, e) in columns.iter().enumerate() {
        for t in terms(c, &expand(c, e)?) {
            let (k, key) = as_independent(c, &t, variables, Some(false));
            let next = rows.len();
            let i = *index.entry(key).or_insert(next);
            if i == next {
                rows.push(vec![c.zero(); n]);
            }
            rows[i][j] = a2(c, &rows[i][j], &k);
        }
    }
    let mut pivots = vec![];
    let mut done = 0;
    for j in 0..n {
        let Some(p) = (done..rows.len()).find(|&i| !rows[i][j].is_zero()) else {
            continue;
        };
        rows.swap(done, p);
        let k = rows[done][j].clone();
        for x in &mut rows[done] {
            *x = ratio(c, x, &k)?;
        }
        let pivot = rows[done].clone();
        for (i, row) in rows.iter_mut().enumerate() {
            if i == done || row[j].is_zero() {
                continue;
            }
            let k = row[j].clone();
            for (x, y) in row.iter_mut().zip(&pivot) {
                if !y.is_zero() {
                    *x = cancel(c, &sub(c, x, &m2(c, &k, y)))?;
                }
            }
        }
        pivots.push(j);
        done += 1;
    }
    let mut out = vec![];
    for j in (0..n).filter(|j| !pivots.contains(j)) {
        let mut k = vec![c.zero(); n];
        k[j] = c.one();
        for (i, &p) in pivots.iter().enumerate() {
            k[p] = neg(c, &rows[i][j]);
        }
        out.push(k);
    }
    Ok(out)
}

/// The degree of an expanded polynomial in `x`.
pub fn degree(c: &Context, e: &Expr, x: &Expr) -> Option<usize> {
    let mut most = 0;
    for t in terms(c, e) {
        let part = as_independent(c, &t, std::slice::from_ref(x), Some(false)).1;
        if part.is_one() {
            continue;
        }
        let (base, k) = base_exp(c, &part);
        let k = k.as_number().and_then(num_to_i64)?;
        if base != *x || k < 1 {
            return None;
        }
        most = most.max(usize::try_from(k).ok()?);
    }
    Some(most)
}

/// The same first integral without factors that are constant, and with the
/// sign SymPy prefers.
pub fn plain_integral(c: &Context, e: &Expr, variables: &[Expr]) -> Result<Expr> {
    let e = if is_add(e) {
        let (n, d) = numer_denom(c, &together(c, e)?);
        let whole = variables.iter().any(|v| has(&d, v));
        let n = if whole { e.clone() } else { n };
        c.factor_terms(&n, true, false, false)
    } else {
        e.clone()
    };
    let e = as_independent(c, &e, variables, Some(false)).1;
    Ok(if c.could_extract_minus_sign(&e) {
        neg(c, &e)
    } else {
        e
    })
}

/// Whether `e` is even in `v`.
pub fn is_even(c: &Context, e: &Expr, v: &Expr) -> Result<bool> {
    let other = subs(c, e, v, &neg(c, v))?;
    Ok(other == *e || expand(c, &sub(c, e, &other))?.is_zero())
}

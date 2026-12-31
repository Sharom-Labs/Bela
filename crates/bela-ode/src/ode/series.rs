//! The power-series hints of `sympy/solvers/ode/ode.py`:
//! `1st_power_series`, `2nd_power_series_ordinary` and
//! `2nd_power_series_regular` (Frobenius), with `classify_ode`'s matching.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::problem::{constant_exclusions, numbered_symbols};
use super::util::*;
use crate::build::asymptotic::Logx;
use crate::expr::{Context, Expr, Func, Node};
use crate::function::FunctionHead;
use crate::hash::ExprSet;
use crate::solve::SolveFlags;
use crate::{Error, Result};

/// A series recurrence index must be an actual integer, not an unknown
/// symbolic exponent silently replaced by zero.
fn recurrence_index(value: &Expr) -> Result<i64> {
    let Some(crate::Number::Integer(integer)) = value.as_number() else {
        return Err(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            crate::order::class_name(value)
        )));
    };
    integer
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))
}

/// The match of `1st_power_series`: `-d/e` in terms of the dummy `y`.
#[derive(Clone, Debug)]
pub struct PowerSeries1 {
    pub d: Expr,
    pub e: Expr,
    pub y: Expr,
    pub terms: usize,
    pub f0: Expr,
    pub f0val: Expr,
}

/// The match of `2nd_power_series_ordinary`: `a3*f'' + b3*f' + c3*f`.
#[derive(Clone, Debug)]
pub struct PowerSeriesOrdinary {
    pub a3: Expr,
    pub b3: Expr,
    pub c3: Expr,
    pub x0: Expr,
    pub terms: usize,
}

/// The match of `2nd_power_series_regular`.
#[derive(Clone, Debug)]
pub struct PowerSeriesRegular {
    pub p: Expr,
    pub q: Expr,
    pub x0: Expr,
    pub terms: usize,
}

pub enum SecondOrder {
    Ordinary(PowerSeriesOrdinary),
    Regular(PowerSeriesRegular),
}

/// `classify_ode`'s first order match of `1st_power_series`.
#[allow(clippy::too_many_arguments)]
pub fn match_first_order(
    c: &Context,
    eq: &Expr,
    fx: &Expr,
    x: &Expr,
    y: &Expr,
    f0: Option<Expr>,
    f0val: Option<Expr>,
    terms: usize,
) -> Result<Option<PowerSeries1>> {
    let df = diff(c, fx, x)?;
    let d = wild(c, "d", &[df.clone(), diffn(c, fx, x, 2)?])?;
    let e = wild(c, "e", std::slice::from_ref(&df))?;
    let col = collect(c, eq, std::slice::from_ref(&df), Some(true))?;
    let Some(r) = mtch(c, &col, &a2(c, &d, &m2(c, &e, &df)))? else {
        return Ok(None);
    };
    let rd = subs(c, &get0(c, &r, &d), fx, y)?;
    let re = subs(c, &get0(c, &r, &e), fx, y)?;
    let point = f0.unwrap_or_else(|| c.zero());
    let value = f0val.unwrap_or_else(|| c.symbol("C1"));
    let check = cancel(c, &div(c, &rd, &re))?;
    // A Taylor series needs a slope analytic in x; Abs, sign, Heaviside and
    // the like are not (and their derivatives at the point are meaningless).
    if preorder(&check)
        .iter()
        .any(|n| has_free(c, n, x) && non_smooth_head(n))
    {
        return Ok(None);
    }
    let reps = [(x.clone(), point.clone()), (y.clone(), value.clone())];
    // `f/x` is not analytic at `x = 0`, also for `f(0) = 0`.
    let (_, below) = numer_denom(c, &check);
    if subs_dict(c, &below, &reps)?.is_zero() {
        return Ok(None);
    }
    let check1 = subs_dict(c, &check, &reps)?;
    if has_infinity(&check1) {
        return Ok(None);
    }
    let check2 = subs_dict(c, &diff(c, &check1, x)?, &reps)?;
    if has_infinity(&check2) {
        return Ok(None);
    }
    Ok(Some(PowerSeries1 {
        d: rd,
        e: re,
        y: y.clone(),
        terms,
        f0: point,
        f0val: value,
    }))
}

/// `e.is_polynomial()`: polynomial in all its free symbols.
pub(crate) fn is_polynomial_all(c: &Context, e: &Expr) -> bool {
    c.is_expr_kind(e, &[], crate::build::predicates::ExprKind::Polynomial) == Some(true)
}

/// `classify_ode`'s second order matches.
pub fn match_second_order(
    c: &Context,
    reduced_eq: &Expr,
    fx: &Expr,
    x: &Expr,
    point: &Expr,
    terms: usize,
) -> Result<Option<SecondOrder>> {
    let df = diff(c, fx, x)?;
    let d2f = diffn(c, fx, x, 2)?;
    let ex = [fx.clone(), df.clone(), d2f.clone()];
    let a3 = wild(c, "a3", &ex)?;
    let b3 = wild(c, "b3", &ex)?;
    let c3 = wild(c, "c3", &ex)?;
    let deq = add(c, vec![m2(c, &a3, &d2f), m2(c, &b3, &df), m2(c, &c3, fx)]);
    let gens = [d2f.clone(), df.clone(), fx.clone()];
    let mut r = mtch(c, &collect(c, reduced_eq, &gens, None)?, &deq)?;
    if let Some(m) = &r {
        if !m.0.iter().all(|(_, v)| is_polynomial_all(c, v)) {
            let (n, _) = numer_denom(c, reduced_eq);
            let reduced = expand(c, &n)?;
            r = mtch(c, &collect(c, &reduced, &gens, None)?, &deq)?;
        }
    }
    let Some(r) = r else { return Ok(None) };
    let (ra3, rb3, rc3) = (get0(c, &r, &a3), get0(c, &r, &b3), get0(c, &r, &c3));
    if ra3.is_zero() {
        return Ok(None);
    }
    let p = cancel(c, &div(c, &rb3, &ra3))?;
    let q = cancel(c, &div(c, &rc3, &ra3))?;
    if !has_infinity(&subs(c, &p, x, point)?) && !has_infinity(&subs(c, &q, x, point)?) {
        return Ok(Some(SecondOrder::Ordinary(PowerSeriesOrdinary {
            a3: ra3,
            b3: rb3,
            c3: rc3,
            x0: point.clone(),
            terms,
        })));
    }
    let xp = sub(c, x, point);
    let p = cancel(c, &m2(c, &xp, &p))?;
    if !has_infinity(&subs(c, &p, x, point)?) {
        let q = cancel(c, &m2(c, &powi(c, &xp, 2), &q))?;
        if !has_infinity(&subs(c, &q, x, point)?) {
            return Ok(Some(SecondOrder::Regular(PowerSeriesRegular {
                p,
                q,
                x0: point.clone(),
                terms,
            })));
        }
    }
    Ok(None)
}

/// Whether `e` applies a function that is not analytic on its domain.
fn non_smooth_head(e: &Expr) -> bool {
    [
        Func::Piecewise,
        Func::Abs,
        Func::Sign,
        Func::Heaviside,
        Func::DiracDelta,
        Func::Max,
        Func::Min,
        Func::Re,
        Func::Im,
        Func::Arg,
        Func::Conjugate,
        Func::Floor,
        Func::Ceiling,
        Func::Frac,
    ]
    .iter()
    .any(|f| is_func(e, *f))
}

fn has_inf3(e: &Expr) -> bool {
    has_infinity(e)
}

/// `ode_1st_power_series(eq, func, order, match)`.
pub fn first_order_solution(
    c: &Context,
    _eq: &Expr,
    func: &Expr,
    m: &PowerSeries1,
) -> Result<Expr> {
    let x = &func.args()[0];
    let y = &m.y;
    let h = div(c, &neg(c, &m.d), &m.e);
    let point = &m.f0;
    let value = &m.f0val;
    let terms = m.terms;
    let mut ff = h.clone();
    if h.is_zero() {
        return eq(c, func, value);
    }
    let mut series = value.clone();
    let reps = [(x.clone(), point.clone()), (y.clone(), value.clone())];
    if terms > 1 {
        let hc = subs_dict(c, &h, &reps)?;
        if has_inf3(&hc) {
            // The slope is singular at the point: there is no power series
            // there. `f(x) = oo` (SymPy's answer) is not a solution.
            return Err(Error::NotImplemented(
                "1st_power_series: the slope is not analytic at the point".into(),
            ));
        } else if !hc.is_zero() {
            series = a2(c, &series, &m2(c, &hc, &sub(c, x, point)));
        }
    }
    for factcount in 2..terms {
        let fnew = a2(c, &diff(c, &ff, x)?, &m2(c, &diff(c, &ff, y)?, &h));
        let fnewc = subs_dict(c, &fnew, &reps)?;
        if has_inf3(&fnewc) {
            return Err(Error::NotImplemented(
                "1st_power_series: the slope is not analytic at the point".into(),
            ));
        }
        let fact = f1(c, Func::Factorial, &int(c, factcount as i64))?;
        series = a2(
            c,
            &series,
            &div(
                c,
                &m2(c, &fnewc, &powi(c, &sub(c, x, point), factcount as i64)),
                &fact,
            ),
        );
        ff = fnew;
    }
    let z = sub(c, x, point);
    let o = c.order(
        &powi(c, &z, terms as i64),
        Some(&[(x.clone(), point.clone())]),
    )?;
    eq(c, func, &a2(c, &series, &o))
}

/// `max(seq, key=lambda f: f.args[0])` (and `min`) over applications
/// `r(n + k)`, comparing the shifts.
fn extreme_by_arg(c: &Context, fs: &[Expr], max: bool) -> Expr {
    let mut best = fs[0].clone();
    for f in &fs[1..] {
        let d = sub(c, &f.args()[0], &best.args()[0]);
        let pos = crate::assume::facts(&d).positive() == Some(true);
        let neg_ = crate::assume::facts(&d).negative() == Some(true);
        if (max && pos) || (!max && neg_) {
            best = f.clone();
        }
    }
    best
}

/// `ode_2nd_power_series_ordinary(eq, func, order, match)`.
pub(super) fn ordinary_solution_legacy(
    c: &Context,
    eq_: &Expr,
    func: &Expr,
    _order: usize,
    m: &PowerSeriesOrdinary,
) -> Result<Expr> {
    let x = &func.args()[0];
    let cs = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(eq_)),
        2,
    );
    let (c0, c1) = (cs[0].clone(), cs[1].clone());
    let n = c.dummy(Some("n"), &[(crate::assume::Fact::Integer, true)], None)?;
    let s = wild(c, "s", &[])?;
    let k = wild(c, "k", std::slice::from_ref(x))?;
    let x0 = &m.x0;
    let terms = m.terms;
    let (p, q, r) = (&m.a3, &m.b3, &m.c3);
    let recurr = FunctionHead::undefined("r", &[])?;
    let rn = apply(c, &recurr, std::slice::from_ref(&n))?;
    let mut seriesdict: Vec<(Expr, i64)> = vec![];
    let set = |d: &mut Vec<(Expr, i64)>, t: Expr, v: i64| match d.iter_mut().find(|(k, _)| *k == t)
    {
        Some(e) => e.1 = v,
        None => d.push((t, v)),
    };
    let coefflist = [
        (rn.clone(), r.clone()),
        (m2(c, &n, &rn), q.clone()),
        (
            mul(c, vec![n.clone(), sub(c, &n, &c.one()), rn.clone()]),
            p.clone(),
        ),
    ];
    for (index, (cf0, cf1)) in coefflist.iter().enumerate() {
        if cf1.is_zero() {
            continue;
        }
        let shifted = m2(
            c,
            cf1,
            &pow(c, &sub(c, x, x0), &sub(c, &n, &int(c, index as i64))),
        );
        let f2 = powsimp(c, &expand(c, &subs(c, &shifted, x, &a2(c, x, x0))?)?);
        for arg in add_args(c, &f2) {
            let Some(powm) = mtch(c, &arg, &m2(c, &s, &pow(c, x, &k)))? else {
                return Err(Error::Type("'NoneType' object is not subscriptable".into()));
            };
            let pk = get0(c, &powm, &k);
            let mut term = m2(c, cf0, &get0(c, &powm, &s));
            if !is_symbol(&pk) {
                let shift = as_independent(c, &pk, std::slice::from_ref(&n), None).0;
                term = subs(c, &term, &n, &sub(c, &n, &shift))?;
            }
            let startind = subs(c, &pk, &n, &int(c, index as i64))?;
            if !startind.is_zero() {
                let st = recurrence_index(&startind)?;
                for i in (0..st).rev() {
                    if subs(c, &term, &n, &int(c, i))?.is_zero() {
                        set(&mut seriesdict, term.clone(), i);
                    } else {
                        set(&mut seriesdict, term.clone(), i + 1);
                        break;
                    }
                }
            } else {
                set(&mut seriesdict, term, 0);
            }
        }
    }
    let mut teq = c.zero();
    let req = add(c, seriesdict.iter().map(|(t, _)| t.clone()).collect());
    if seriesdict.iter().any(|(_, v)| *v != 0) {
        let maxval = seriesdict.iter().map(|(_, v)| *v).max().unwrap();
        for (term, val) in &seriesdict {
            if *val != maxval {
                for _ in *val..maxval {
                    teq = a2(c, &teq, &subs(c, term, &n, &int(c, *val))?);
                }
            }
        }
    }
    let mut finaldict: Vec<(Expr, Expr)> = vec![];
    let fset =
        |d: &mut Vec<(Expr, Expr)>, k: Expr, v: Expr| match d.iter_mut().find(|(a, _)| *a == k) {
            Some(e) => e.1 = v,
            None => d.push((k, v)),
        };
    let is_r = |e: &Expr| matches!(e.node(), Node::Apply(h, _) if h.id() == recurr.id());
    if !teq.is_zero() {
        let fargs = atoms_where(&teq, is_r);
        if fargs.len() == 1 {
            fset(&mut finaldict, fargs[0].clone(), c.zero());
        } else {
            let maxf = extreme_by_arg(c, &fargs, true);
            let sol = solve_list(c, &teq, &maxf, SolveFlags::default())?;
            let v = sol
                .first()
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()))?;
            fset(&mut finaldict, maxf, v);
        }
    }
    let fargs = atoms_where(&req, is_r);
    let maxf = extreme_by_arg(c, &fargs, true);
    let minf = extreme_by_arg(c, &fargs, false);
    let startiter: i64 = if is_symbol(&minf.args()[0]) {
        0
    } else {
        let k = as_independent(c, &minf.args()[0], std::slice::from_ref(&n), None).0;
        recurrence_index(&k)?
            .checked_neg()
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?
    };
    let lhs_ = maxf.clone();
    let rhs_ = solve_list(c, &req, &maxf, SolveFlags::default())?
        .first()
        .cloned()
        .ok_or_else(|| Error::Index("list index out of range".into()))?;
    let tcounter = finaldict.iter().filter(|(_, v)| !v.is_zero()).count();
    for (_, startiter) in (tcounter..terms.saturating_sub(3).max(tcounter)).zip(startiter..) {
        let check = subs(c, &rhs_, &n, &int(c, startiter))?;
        let nlhs = subs(c, &lhs_, &n, &int(c, startiter))?;
        let nrhs = subs_dict(c, &check, &finaldict)?;
        fset(&mut finaldict, nlhs, nrhs);
    }
    let mut series = a2(c, &c0, &m2(c, &c1, &sub(c, x, x0)));
    let r0 = apply(c, &recurr, &[c.zero()])?;
    let r1 = apply(c, &recurr, &[c.one()])?;
    for (term, val) in &finaldict {
        if !val.is_zero() {
            let fact = &term.args()[0];
            let v = subs_seq(
                c,
                val,
                &[(r0.clone(), c0.clone()), (r1.clone(), c1.clone())],
            )?;
            series = a2(c, &series, &m2(c, &v, &pow(c, &sub(c, x, x0), fact)));
        }
    }
    let series = collect(c, &expand_mul(c, &series), &[c0, c1], None)?;
    let o = c.order(&powi(c, x, terms as i64), None)?;
    eq(c, func, &a2(c, &series, &o))
}

fn taylor_coefficients(
    c: &Context,
    e: &Expr,
    x: &Expr,
    point: &Expr,
    n: usize,
) -> Result<Vec<Expr>> {
    let mut out = Vec::with_capacity(n);
    let mut derivative = e.clone();
    let mut fact = c.one();
    for j in 0..n {
        out.push(div(c, &subs(c, &derivative, x, point)?, &fact));
        if j + 1 < n {
            derivative = diff(c, &derivative, x)?;
            fact = m2(c, &fact, &int(c, (j + 1) as i64));
        }
    }
    Ok(out)
}

fn rational_polynomial(e: &Expr, x: &Expr) -> bool {
    e == x
        || is_rational_lit(e)
        || match e.node() {
            Node::Add(items) | Node::Mul(items) => items.iter().all(|a| rational_polynomial(a, x)),
            Node::Pow([base, exp]) => {
                base == x && recurrence_index(exp).is_ok_and(|n| (0..=24).contains(&n))
            }
            _ => false,
        }
}
// Certify a locally analytic expression before differentiating it.
// Negative integer powers and tangent are allowed only when their
// denominators are proved nonzero at the expansion centre.
pub(super) fn analytic_coefficient(
    c: &Context,
    e: &Expr,
    x: &Expr,
    point: &Expr,
    constants: &[Expr],
) -> Result<bool> {
    if constants.contains(e) || rational_polynomial(e, x) {
        return Ok(true);
    }
    let nonzero_at_point = |term: &Expr| -> Result<bool> {
        let value = subs(c, term, x, point)?;
        Ok(is_rational_lit(&value) && !value.is_zero())
    };
    match e.node() {
        Node::Add(items) | Node::Mul(items) => {
            for item in items {
                if !analytic_coefficient(c, item, x, point, constants)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Node::Pow([base, exp]) => {
            if !analytic_coefficient(c, base, x, point, constants)? {
                return Ok(false);
            }
            if let Ok(n @ -24..=24) = recurrence_index(exp) {
                return Ok(n >= 0 || nonzero_at_point(base)?);
            }
            // The principal square root is analytic near a strictly
            // positive exact anchor. No claim at a zero or on its cut.
            if exp == &rat(c, 1, 2) {
                let value = subs(c, base, x, point)?;
                return Ok(is_rational_lit(&value)
                    && value.as_number().is_some_and(|number| number.is_positive()));
            }
            Ok(false)
        }
        Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Tan | Func::Sec, args) => {
            let [arg] = args.as_ref() else {
                return Ok(false);
            };
            if !rational_polynomial(arg, x) {
                return Ok(false);
            }
            if matches!(e.node(), Node::Func(Func::Tan | Func::Sec, _)) {
                // A real rational angle cannot equal an odd multiple of pi/2.
                return Ok(is_rational_lit(&subs(c, arg, x, point)?)
                    || nonzero_at_point(&f1(c, Func::Cos, arg)?)?);
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Adopt the pinned ordinary-series correction only for unanchored,
/// bounded polynomial or entire-coefficient equations, whose parameters stay
/// symbols. The
/// original constant labels and initial coefficients must agree; a distinct
/// resulting polynomial has a nonzero residual below the tail cutoff, by
/// uniqueness of the coefficient recurrence.
pub(super) fn reviewed_ordinary_solution(
    c: &Context,
    eq_: &Expr,
    f: &Expr,
    order: usize,
    m: &PowerSeriesOrdinary,
) -> Result<Expr> {
    let old = ordinary_solution_legacy(c, eq_, f, order, m)?;
    if !m.x0.is_zero() || !(4..=24).contains(&m.terms) {
        return Ok(old);
    }
    let x = &f.args()[0];
    let mut parameters = ExprSet::default();
    for coefficient in [&m.a3, &m.b3, &m.c3] {
        let fixed = atoms_where(coefficient, |e| !has(e, x));
        if !analytic_coefficient(c, coefficient, x, &m.x0, &fixed)? {
            return Ok(old);
        }
        parameters.extend(free(c, coefficient));
    }
    let leading = subs(c, &m.a3, x, &m.x0)?;
    if !is_rational_lit(&leading) {
        return Ok(old);
    }
    let original = c.remove_o(&rhs(&old));
    let constants = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(eq_)),
        2,
    );
    if free(c, &original)
        .iter()
        .any(|v| v != x && !constants.contains(v) && !parameters.contains(v))
    {
        return Ok(old);
    }
    let initial = [
        expand(c, &subs(c, &original, x, &m.x0)?)?,
        expand(c, &subs(c, &diff(c, &original, x)?, x, &m.x0)?)?,
    ];
    if initial.as_slice() != constants.as_slice() {
        // A legacy basis can mix the initial slope with the initial
        // value (notably when there is no y term). Keep its parameter
        // map, but require an exact nonsingular rational change of basis.
        let mut rows = Vec::new();
        for value in &initial {
            let a = coeff(c, value, &constants[0]);
            let b = coeff(c, value, &constants[1]);
            if !is_rational_lit(&a)
                || !is_rational_lit(&b)
                || *value != a2(c, &m2(c, &a, &constants[0]), &m2(c, &b, &constants[1]))
            {
                return ordinary_solution_from_legacy(c, f, m, old, &constants);
            }
            rows.push((a, b));
        }
        if sub(
            c,
            &m2(c, &rows[0].0, &rows[1].1),
            &m2(c, &rows[0].1, &rows[1].0),
        )
        .is_zero()
        {
            // The legacy jet has lost a solution.
            return ordinary_solution_from_legacy(c, f, m, old, &constants);
        }
    }
    let n = m.terms;
    let polynomial = c.is_expr_kind(
        &original,
        std::slice::from_ref(x),
        crate::build::predicates::ExprKind::Polynomial,
    ) == Some(true);
    if polynomial && expand(c, &diffn(c, &original, x, n)?)?.is_zero() {
        return ordinary_solution_from_legacy(c, f, m, old, &initial);
    }
    if !polynomial && !analytic_coefficient(c, &original, x, &m.x0, &constants)? {
        return Ok(old);
    }
    let tail = c.order(&powi(c, x, n as i64), Some(&[(x.clone(), m.x0.clone())]))?;
    if c.get_o(&rhs(&old)).as_ref() != Some(&tail) {
        return Ok(old);
    }
    let corrected = ordinary_solution_from_legacy(c, f, m, old.clone(), &initial)?;
    if corrected == old {
        return Ok(old);
    }
    // Analytic terms within a legacy jet need not be printed as polynomials.
    // Compare their Taylor coefficients, not their expression shapes. A
    // certified difference with the same initial values refutes the jet.
    let delta = sub(c, &original, &c.remove_o(&rhs(&corrected)));
    let coeffs = taylor_coefficients(c, &delta, x, &m.x0, n)?;
    for coefficient in coeffs {
        for (a, b) in [(1, 0), (0, 1)] {
            let value = expand(
                c,
                &xreplace(
                    &coefficient,
                    &[
                        (constants[0].clone(), int(c, a)),
                        (constants[1].clone(), int(c, b)),
                    ],
                )?,
            )?;
            // `corrected` is right in any case. With parameters a difference
            // needn't be a number to refute the other jet.
            if !value.is_zero() && (is_rational_lit(&value) || !parameters.is_empty()) {
                return Ok(corrected);
            }
        }
    }
    Ok(old)
}

/// Whether the coefficients have symbols besides the variable.
pub(super) fn has_parameters(c: &Context, f: &Expr, m: &PowerSeriesOrdinary) -> bool {
    [&m.a3, &m.b3, &m.c3]
        .iter()
        .any(|e| free(c, e).iter().any(|s| *s != f.args()[0]))
}

/// Compute a Taylor jet from the triangular coefficient equations. Keep the
/// upstream representation if its jet is already identical through degree n-1.
pub fn ordinary_solution(
    c: &Context,
    eq_: &Expr,
    f: &Expr,
    order: usize,
    m: &PowerSeriesOrdinary,
) -> Result<Expr> {
    let old = ordinary_solution_legacy(c, eq_, f, order, m)?;
    let constants = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(eq_)),
        2,
    );
    ordinary_solution_from_legacy(c, f, m, old, &constants)
}

fn ordinary_solution_from_legacy(
    c: &Context,
    f: &Expr,
    m: &PowerSeriesOrdinary,
    old: Expr,
    constants: &[Expr],
) -> Result<Expr> {
    if !(2..=24).contains(&m.terms) {
        return Ok(old);
    }
    let x = &f.args()[0];
    let n = m.terms;
    let coeffs = |a: &Expr| taylor_coefficients(c, a, x, &m.x0, n);
    let p = coeffs(&m.a3)?;
    let (p, q, r) = if p[0].is_zero() && !m.a3.is_zero() {
        // A common vanishing scale does not make the normalized equation
        // singular. Work on the punctured chart only when both ratios have
        // certified analytic Taylor coefficients at the original centre.
        let normalized = |a: &Expr| {
            let ratio = cancel(c, &div(c, a, &m.a3))?;
            analytic_quotient_coefficients(c, &ratio, x, &m.x0, n)
        };
        let (Some(q), Some(r)) = (normalized(&m.b3)?, normalized(&m.c3)?) else {
            return Ok(old);
        };
        let mut monic = vec![c.zero(); n];
        monic[0] = c.one();
        (monic, q, r)
    } else if crate::assume::facts(&p[0]).nonzero() == Some(true) {
        (p, coeffs(&m.b3)?, coeffs(&m.c3)?)
    } else {
        return Ok(old);
    };
    if p.iter().chain(&q).chain(&r).any(has_infinity) {
        return Ok(old);
    }
    let a = ordinary_coefficients(c, &p, &q, &r, constants)?;
    let z = sub(c, x, &m.x0);
    let polynomial = add(
        c,
        a.into_iter()
            .enumerate()
            .map(|(i, ai)| m2(c, &ai, &powi(c, &z, i as i64)))
            .collect(),
    );
    let order_term = c.order(&powi(c, &z, n as i64), Some(&[(x.clone(), m.x0.clone())]))?;
    let corrected = a2(c, &polynomial, &order_term);
    // Preserve the old ordering and constant labels when they differ only
    // syntactically. The legacy constants can be swapped by odesimp later.
    if m.x0.is_zero() && expand(c, &sub(c, &c.remove_o(&rhs(&old)), &polynomial))?.is_zero() {
        return Ok(old);
    }
    eq(c, f, &corrected)
}

fn ordinary_coefficients(
    c: &Context,
    p: &[Expr],
    q: &[Expr],
    r: &[Expr],
    seeds: &[Expr],
) -> Result<Vec<Expr>> {
    let n = p.len();
    let mut a = seeds.to_vec();
    for k in 0..n - 2 {
        let mut terms = Vec::new();
        for j in 0..=k {
            let i = k - j;
            terms.push(m2(c, &r[j], &a[i]));
            terms.push(mul(
                c,
                vec![q[j].clone(), int(c, (i + 1) as i64), a[i + 1].clone()],
            ));
            if j != 0 {
                terms.push(mul(
                    c,
                    vec![
                        p[j].clone(),
                        int(c, ((i + 2) * (i + 1)) as i64),
                        a[i + 2].clone(),
                    ],
                ));
            }
        }
        a.push(cancel(
            c,
            &div(
                c,
                &neg(c, &add(c, terms)),
                &m2(c, &p[0], &int(c, ((k + 2) * (k + 1)) as i64)),
            ),
        )?);
    }
    Ok(a)
}

/// Construct a new jet at the actual IVP anchor. In particular, never
/// constrain a polynomial at a point outside its known Taylor jet.
pub(super) fn anchored_ordinary_solution(
    c: &Context,
    f: &Expr,
    coefficients: &[Expr; 3],
    point: &Expr,
    seeds: &[Expr; 2],
    n: usize,
) -> Result<Option<Expr>> {
    let x = &f.args()[0];
    for coefficient in coefficients {
        if !analytic_coefficient(c, coefficient, x, point, &[])? {
            return Ok(None);
        }
    }
    let [p, q, r] = coefficients;
    let p = taylor_coefficients(c, p, x, point, n)?;
    let q = taylor_coefficients(c, q, x, point, n)?;
    let r = taylor_coefficients(c, r, x, point, n)?;
    if !is_rational_lit(&p[0]) || p[0].is_zero() || p.iter().chain(&q).chain(&r).any(has_infinity) {
        return Ok(None);
    }
    let z = sub(c, x, point);
    let polynomial = add(
        c,
        ordinary_coefficients(c, &p, &q, &r, seeds)?
            .into_iter()
            .enumerate()
            .map(|(k, a)| m2(c, &a, &powi(c, &z, k as i64)))
            .collect(),
    );
    let o = c.order(&powi(c, &z, n as i64), Some(&[(x.clone(), point.clone())]))?;
    Ok(Some(eq(c, f, &a2(c, &polynomial, &o))?))
}

/// The leading constant of `term`'s series at `x0` (`indicial` of
/// `ode_2nd_power_series_regular`).
fn indicial_term(c: &Context, term: &Expr, x: &Expr, x0: &Expr) -> Result<Expr> {
    if !has(term, x) {
        return Ok(term.clone());
    }
    let s = c.series(term, Some(x), x0, 1, "+", Logx::None, &c.one())?;
    if is_kind(&s, crate::expr::Compound::Order) {
        return Ok(c.zero());
    }
    for a in args(&s) {
        if !has(&a, x) {
            return Ok(a);
        }
    }
    Err(Error::InvalidArgument("no constant term".into()))
}

/// `ode_2nd_power_series_regular(eq, func, order, match)`.
pub fn regular_solution(
    c: &Context,
    eq_: &Expr,
    func: &Expr,
    m: &PowerSeriesRegular,
) -> Result<Option<Expr>> {
    let x = &func.args()[0];
    let cs = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(eq_)),
        2,
    );
    let (c0, c1) = (cs[0].clone(), cs[1].clone());
    let mm = dummy(c, "m");
    let x0 = &m.x0;
    let terms = m.terms as i64;
    let (p, q) = (&m.p, &m.q);
    let p0 = indicial_term(c, p, x, x0)?;
    let q0 = indicial_term(c, q, x, x0)?;
    let ind = add(
        c,
        vec![
            m2(c, &mm, &sub(c, &mm, &c.one())),
            m2(c, &mm, &p0),
            q0.clone(),
        ],
    );
    let mut sollist = solve_list(c, &ind, &mm, SolveFlags::default())?;
    if sollist.is_empty()
        || !sollist
            .iter()
            .all(|s| crate::assume::facts(s).real() == Some(true))
    {
        return Ok(None);
    }
    let xx0 = sub(c, x, x0);
    let (m1, m2_, serdict1, serdict2);
    if sollist.len() == 1 {
        let r = sollist.pop().unwrap();
        m1 = r.clone();
        m2_ = r;
        let t = sub(c, &sub(c, &int(c, terms), &m1), &c.one());
        if crate::assume::facts(&t).nonpositive() == Some(true) {
            return Ok(Some(eq(c, func, &c.order(&int(c, terms), None)?)?));
        }
        serdict1 = frobenius(c, &t, &m1, &p0, &q0, p, q, x0, x, &c0, None)?;
        serdict2 = None;
    } else {
        let (mut a, mut b) = (sollist[0].clone(), sollist[1].clone());
        if crate::assume::facts(&sub(c, &a, &b)).negative() == Some(true) {
            std::mem::swap(&mut a, &mut b);
        }
        m1 = a;
        m2_ = b;
        let t1 = sub(c, &sub(c, &int(c, terms), &m1), &c.one());
        serdict1 = frobenius(c, &t1, &m1, &p0, &q0, p, q, x0, x, &c0, None)?;
        let t2 = sub(c, &sub(c, &int(c, terms), &m2_), &c.one());
        let diffm = sub(c, &m1, &m2_);
        serdict2 = if crate::assume::facts(&diffm).integer() != Some(true) {
            frobenius(c, &t2, &m2_, &p0, &q0, p, q, x0, x, &c1, None)?
        } else {
            frobenius(c, &t2, &m2_, &p0, &q0, p, q, x0, x, &c1, Some(&m1))?
        };
    }
    let Some(sd1) = serdict1.filter(|d| !d.is_empty()) else {
        return Ok(None);
    };
    let mut fs1 = c0.clone();
    for (key, v) in &sd1 {
        fs1 = a2(c, &fs1, &m2(c, v, &powi(c, &xx0, *key as i64)));
    }
    let fs1 = m2(c, &pow(c, &xx0, &m1), &fs1);
    let mut fs2 = c.zero();
    if let Some(sd2) = serdict2.filter(|d| !d.is_empty()) {
        for (key, v) in &sd2 {
            fs2 = a2(c, &fs2, &m2(c, v, &powi(c, &xx0, *key as i64)));
        }
        fs2 = a2(c, &fs2, &c1);
        fs2 = m2(c, &pow(c, &xx0, &m2_), &fs2);
    }
    let col = collect(c, &a2(c, &fs1, &fs2), &[c0, c1], None)?;
    let o = c.order(&powi(c, &xx0, terms), Some(&[(x.clone(), x0.clone())]))?;
    Ok(Some(eq(c, func, &a2(c, &col, &o))?))
}

/// `_frobenius(n, m, p0, q0, p, q, x0, x, c, check)`: the coefficients
/// `C1, ..., Cn` by power, or `None` (`False`).
#[allow(clippy::too_many_arguments)]
fn frobenius(
    c: &Context,
    n: &Expr,
    m: &Expr,
    p0: &Expr,
    q0: &Expr,
    p: &Expr,
    q: &Expr,
    x0: &Expr,
    x: &Expr,
    cc: &Expr,
    check: Option<&Expr>,
) -> Result<Option<Vec<(usize, Expr)>>> {
    // Include exactly the exponents m + i < terms. The caller supplies
    // terms - m - 1, so the inclusive last index is its ceiling.
    let nf = f1(c, Func::Ceiling, n)?;
    let Ok(nf) = recurrence_index(&nf) else {
        return Ok(None);
    };
    if nf > 32 {
        return Ok(None);
    }
    let n = nf.max(0) as usize;
    let d = dummy(c, "d");
    let ps = taylor_coefficients(c, p, x, x0, n + 1)?;
    let qs = taylor_coefficients(c, q, x, x0, n + 1)?;
    if ps.iter().chain(&qs).any(has_infinity) {
        return Ok(None);
    }
    let indicial = add(
        c,
        vec![m2(c, &d, &sub(c, &d, &c.one())), m2(c, &d, p0), q0.clone()],
    );
    let mut frob: Vec<(usize, Expr)> = vec![];
    for i in 1..=n {
        let mut num = m2(c, cc, &a2(c, &m2(c, m, &ps[i]), &qs[i]));
        for j in 1..i {
            let fj = frob
                .iter()
                .find(|(k, _)| *k == j)
                .map(|(_, v)| v.clone())
                .unwrap();
            num = a2(
                c,
                &num,
                &m2(
                    c,
                    &fj,
                    &a2(
                        c,
                        &m2(c, &a2(c, m, &int(c, j as i64)), &ps[i - j]),
                        &qs[i - j],
                    ),
                ),
            );
        }
        if let Some(m2v) = check {
            if sub(c, m2v, m) == int(c, i as i64) {
                if !num.is_zero() {
                    return Ok(None);
                }
                frob.push((i, c.zero()));
                continue;
            }
        }
        let den = subs(c, &indicial, &d, &a2(c, m, &int(c, i as i64)))?;
        frob.push((i, div(c, &neg(c, &num), &den)));
    }
    Ok(Some(frob))
}

/// Solve the two nonresonant indicial recurrences, including complex
/// powers on the right local chart. At a double root, differentiate the
/// recurrence in the exponent to obtain the independent logarithmic mode.
fn exceptional_frobenius_basis(
    c: &Context,
    z: &Expr,
    p: &[Expr],
    q: &[Expr],
    constants: &[Expr],
) -> Result<Option<Expr>> {
    use crate::assume::facts;
    let b = sub(c, &p[0], &c.one());
    let disc = cancel(c, &sub(c, &powi(c, &b, 2), &m2(c, &int(c, 4), &q[0])))?;
    let repeated = disc.is_zero();
    let complex = facts(&disc).negative() == Some(true);
    let gap = sqrt(c, &disc);
    if !is_rational_lit(&disc) || (!repeated && !complex && recurrence_index(&gap).is_ok()) {
        return Ok(None);
    }
    let mid = div(c, &neg(c, &b), &int(c, 2));
    let half_gap = div(c, &gap, &int(c, 2));
    // The smallest real part must exceed -7 so the omitted terms are
    // strictly beyond the advertised order, even with a logarithm.
    let room = sub(c, &int(c, 14), &b);
    if facts(&room).positive() != Some(true)
        || (!complex && facts(&sub(c, &powi(c, &room, 2), &disc)).positive() != Some(true))
    {
        return Ok(None);
    }
    let branch = |root: &Expr, h: &Expr| -> Result<Option<(Expr, Expr)>> {
        let mut a = vec![c.one()];
        let mut da = vec![c.zero()];
        for k in 1..p.len() {
            let k_ = int(c, k as i64);
            // Rationalize 1/(k*(k+h)) in the same quadratic extension
            // as the indicial roots, avoiding nested radical denominators.
            let norm = sub(c, &powi(c, &k_, 2), &disc);
            if norm.is_zero() && !repeated {
                return Ok(None);
            }
            let inverse = div(c, &sub(c, &k_, h), &m2(c, &k_, &norm));
            let mut sum = c.zero();
            let mut sum_d = c.zero();
            for j in 0..k {
                let e = a2(c, root, &int(c, j as i64));
                let factor = a2(c, &m2(c, &e, &p[k - j]), &q[k - j]);
                sum = a2(c, &sum, &m2(c, &a[j], &factor));
                if repeated {
                    sum_d = add(
                        c,
                        vec![sum_d, m2(c, &da[j], &factor), m2(c, &a[j], &p[k - j])],
                    );
                }
            }
            a.push(cancel(c, &expand(c, &m2(c, &neg(c, &sum), &inverse))?)?);
            if repeated {
                let derivative = a2(c, &m2(c, &int(c, 2), &k_), h);
                da.push(cancel(
                    c,
                    &m2(
                        c,
                        &neg(c, &a2(c, &sum_d, &m2(c, &derivative, &a[k]))),
                        &inverse,
                    ),
                )?);
            }
        }
        let poly = |v: Vec<Expr>| {
            add(
                c,
                v.into_iter()
                    .enumerate()
                    .map(|(k, a)| m2(c, &a, &powi(c, z, k as i64)))
                    .collect(),
            )
        };
        let power = pow(c, z, root);
        let a = poly(a);
        let regular = m2(c, &power, &a);
        let logarithmic = if repeated {
            m2(c, &power, &a2(c, &poly(da), &m2(c, &a, &log(c, z)?)))
        } else {
            c.zero()
        };
        Ok(Some((regular, logarithmic)))
    };
    let Some((first, log_branch)) = branch(&a2(c, &mid, &half_gap), &gap)? else {
        return Ok(None);
    };
    let second = if repeated {
        log_branch
    } else {
        let Some((second, _)) = branch(&sub(c, &mid, &half_gap), &neg(c, &gap))? else {
            return Ok(None);
        };
        second
    };
    Ok(Some(a2(
        c,
        &m2(c, &constants[0], &first),
        &m2(c, &constants[1], &second),
    )))
}

/// At an integer-separated indicial pair the lower recurrence can be
/// obstructed. Add L times the upper mode times log(z); its nonlogarithmic
/// image under the Euler operator is L*(2*theta + p - 1)*upper.
fn resonant_frobenius_basis(
    c: &Context,
    z: &Expr,
    p: &[Expr],
    q: &[Expr],
    constants: &[Expr],
) -> Result<Option<Expr>> {
    use crate::assume::facts;
    let b = cancel(c, &sub(c, &p[0], &c.one()))?;
    let disc = cancel(c, &sub(c, &powi(c, &b, 2), &m2(c, &int(c, 4), &q[0])))?;
    if facts(&b).real() != Some(true) || facts(&disc).positive() != Some(true) {
        return Ok(None);
    }
    let gap = sqrt(c, &disc);
    let Ok(d) = recurrence_index(&gap) else {
        return Ok(None);
    };
    if d <= 0 || d as usize >= p.len() {
        return Ok(None);
    }
    let d = d as usize;
    let lower = div(c, &neg(c, &a2(c, &b, &gap)), &int(c, 2));
    if facts(&a2(c, &lower, &int(c, 7))).positive() != Some(true) {
        return Ok(None);
    }
    let upper = a2(c, &lower, &gap);
    let correction = |a: &[Expr], k: usize, root: &Expr| {
        add(
            c,
            (0..k)
                .map(|j| {
                    let exponent = a2(c, root, &int(c, j as i64));
                    m2(c, &a[j], &a2(c, &m2(c, &exponent, &p[k - j]), &q[k - j]))
                })
                .collect(),
        )
    };
    let mut high = vec![c.one()];
    for k in 1..p.len() {
        let divisor = int(c, (k * (k + d)) as i64);
        high.push(cancel(
            c,
            &div(c, &neg(c, &correction(&high, k, &upper)), &divisor),
        )?);
    }
    let mut low = vec![c.one()];
    let mut log_weight = c.zero();
    for k in 1..p.len() {
        let mut sum = correction(&low, k, &lower);
        if k == d {
            log_weight = cancel(c, &div(c, &neg(c, &sum), &gap))?;
            low.push(c.zero()); // fix the freedom to add the upper mode
            continue;
        }
        if k > d && !log_weight.is_zero() {
            let j = k - d;
            let image = a2(
                c,
                &m2(c, &int(c, (d + 2 * j) as i64), &high[j]),
                &add(c, (0..j).map(|i| m2(c, &p[j - i], &high[i])).collect()),
            );
            sum = a2(c, &sum, &m2(c, &log_weight, &image));
        }
        let divisor = int(c, k as i64 * (k as i64 - d as i64));
        low.push(cancel(c, &div(c, &neg(c, &sum), &divisor))?);
    }
    let mode = |root: &Expr, coeffs: Vec<Expr>| {
        m2(
            c,
            &pow(c, z, root),
            &add(
                c,
                coeffs
                    .into_iter()
                    .enumerate()
                    .map(|(k, a)| m2(c, &a, &powi(c, z, k as i64)))
                    .collect(),
            ),
        )
    };
    let high = mode(&upper, high);
    let low = a2(
        c,
        &mode(&lower, low),
        &mul(c, vec![log_weight, high.clone(), log(c, z)?]),
    );
    Ok(Some(a2(
        c,
        &m2(c, &constants[0], &low),
        &m2(c, &constants[1], &high),
    )))
}

/// Expand a quotient of entire functions at a removable singularity.
/// Certify the denominator valuation and require every preceding numerator
/// coefficient to vanish exactly; a true pole never enters the recurrence.
fn analytic_quotient_coefficients(
    c: &Context,
    e: &Expr,
    x: &Expr,
    point: &Expr,
    n: usize,
) -> Result<Option<Vec<Expr>>> {
    let (num, den) = numer_denom(c, e);
    let mut vars = vec![x.clone()];
    let mut replacements = Vec::new();
    let polynomial = |e: &Expr, vars: &[Expr]| {
        c.is_expr_kind(e, vars, crate::build::predicates::ExprKind::Polynomial) == Some(true)
    };
    for term in atoms_where(e, |v| {
        matches!(v.node(), Node::Func(Func::Exp | Func::Sin | Func::Cos, _))
    }) {
        if polynomial(&term.args()[0], std::slice::from_ref(x)) {
            let v = dummy(c, "entire_coefficient");
            vars.push(v.clone());
            replacements.push((term, v));
        }
    }
    if !polynomial(&xreplace(&num, &replacements)?, &vars)
        || !polynomial(&xreplace(&den, &replacements)?, &vars)
    {
        return Ok(None);
    }
    let mut valuation = 0;
    let mut derivative = den.clone();
    loop {
        let value = cancel(c, &subs(c, &derivative, x, point)?)?;
        if !value.is_zero() {
            if has_infinity(&value) || crate::assume::facts(&value).nonzero() != Some(true) {
                return Ok(None);
            }
            break;
        }
        if valuation == 4 {
            return Ok(None);
        }
        valuation += 1;
        derivative = diff(c, &derivative, x)?;
    }
    let numerator = taylor_coefficients(c, &num, x, point, n + valuation)?;
    let denominator = taylor_coefficients(c, &den, x, point, n + valuation)?;
    if numerator[..valuation].iter().any(|a| !a.is_zero())
        || numerator.iter().chain(&denominator).any(has_infinity)
    {
        return Ok(None);
    }
    let den = &denominator[valuation..];
    let mut out = Vec::with_capacity(n);
    for (k, a) in numerator[valuation..].iter().enumerate() {
        let correction = add(c, (0..k).map(|j| m2(c, &out[j], &den[k - j])).collect());
        out.push(cancel(c, &div(c, &sub(c, a, &correction), &den[0]))?);
    }
    Ok(Some(out))
}

/// Treat normalized undefined coefficients as formal Taylor series, without
/// asserting analyticity of any concrete substitution. Split only indicial
/// collisions that affect the requested jet, including the repeated root.
fn symbolic_frobenius_jet(
    c: &Context,
    p: &Expr,
    q: &Expr,
    x: &Expr,
    point: &Expr,
    n: usize,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    if n > 6
        || ![p, q]
            .iter()
            .all(|a| is_applied_undef(a) && a.args() == [x.clone()])
    {
        return Ok(None);
    }
    let pc = taylor_coefficients(c, p, x, point, n + 1)?;
    let qc = taylor_coefficients(c, q, x, point, n + 1)?;
    let z = sub(c, x, point);
    let log_z = log(c, &z)?;
    let b = sub(c, &pc[0], &c.one());
    let disc = sub(c, &powi(c, &b, 2), &m2(c, &int(c, 4), &qc[0]));
    let tail = c.order(&powi(c, &z, n as i64), Some(&[(x.clone(), point.clone())]))?;
    let mode = |delta: Expr, collision: Option<usize>, logarithmic: bool, constant: &Expr| {
        let root = div(c, &sub(c, &delta, &b), &int(c, 2));
        let mut a = vec![if logarithmic { c.zero() } else { c.one() }];
        let mut h = vec![if logarithmic { c.one() } else { c.zero() }];
        for k in 1..=n {
            let k_expr = int(c, k as i64);
            let d = m2(c, &k_expr, &a2(c, &k_expr, &delta));
            let e = a2(c, &int(c, 2 * k as i64), &delta);
            let mut plain = Vec::new();
            let mut logs = Vec::new();
            for j in 0..k {
                let factor = a2(
                    c,
                    &m2(c, &a2(c, &root, &int(c, j as i64)), &pc[k - j]),
                    &qc[k - j],
                );
                plain.push(a2(c, &m2(c, &a[j], &factor), &m2(c, &h[j], &pc[k - j])));
                logs.push(m2(c, &h[j], &factor));
            }
            let plain = neg(c, &add(c, plain));
            if collision == Some(k) {
                // No log precedes the first (and only) positive collision.
                h.push(div(c, &plain, &e));
                a.push(c.zero());
            } else {
                h.push(div(c, &neg(c, &add(c, logs)), &d));
                a.push(div(c, &sub(c, &plain, &m2(c, &e, &h[k])), &d));
            }
        }
        let mut terms = (0..=n)
            .map(|k| {
                let amplitude = a2(c, &a[k], &m2(c, &h[k], &log_z));
                m2(c, &powi(c, &z, k as i64), &amplitude)
            })
            .collect::<Vec<_>>();
        // Keep the order term inside the relative amplitude. Evaluated
        // addition tries to compare every term against it via asymptotics.
        terms.push(tail.clone());
        mul(
            c,
            vec![constant.clone(), pow(c, &z, &root), c.raw_add(terms)],
        )
    };
    let pair = |gap: Expr, collision: Option<usize>, repeated: bool| {
        a2(
            c,
            &mode(gap.clone(), None, false, &constants[0]),
            &mode(neg(c, &gap), collision, repeated, &constants[1]),
        )
    };
    let mut cases = vec![(pair(c.zero(), None, true), eq(c, &disc, &c.zero())?)];
    for k in 1..=n {
        cases.push((
            pair(int(c, k as i64), Some(k), false),
            eq(c, &disc, &int(c, (k * k) as i64))?,
        ));
    }
    cases.push((pair(sqrt(c, &disc), None, false), c.boolean(true)));
    Ok(Some(c.piecewise(cases, false)))
}

/// Two distinct exponential scales of an irregular homogeneous equation.
/// Use w = z^(1/r) (r = 1 or 2), and write the Euler operator as
/// theta^2 + b(w)*theta + q(w), where theta = w*d/dw. A Laurent
/// logarithmic derivative beta of the gauge is chosen to cancel all terms
/// through degree -m in q + b*beta + beta^2 + theta(beta). Multiplying
/// the remaining operator by w^m leaves a triangular recurrence, with
/// pivot k*(b[-m] + 2*beta[-m]) at degree k.
#[allow(clippy::too_many_arguments)] // Operator coefficients, expansion point, and jet data.
fn irregular_homogeneous_jet(
    c: &Context,
    p: &Expr,
    q: &Expr,
    x: &Expr,
    point: &Expr,
    z: &Expr,
    n: usize,
    constants: &[Expr],
) -> Result<Option<Expr>> {
    use crate::assume::facts;
    let b = sub(c, p, &c.one());
    let coefficients = |expr: &Expr| -> Result<Option<(usize, Vec<Expr>)>> {
        for k in 0..=2 {
            let scaled = cancel(c, &m2(c, expr, &powi(c, z, k as i64)))?;
            if let Some(a) = analytic_quotient_coefficients(c, &scaled, x, point, n + 5)? {
                return Ok(Some((k, a)));
            }
        }
        Ok(None)
    };
    let (Some((bp, bc)), Some((qp, qc))) = (coefficients(&b)?, coefficients(q)?) else {
        return Ok(None);
    };
    if bp == 0 && qp == 0 {
        return Ok(None);
    }
    let ramification = if qp > 2 * bp && qp % 2 != 0 { 2 } else { 1 };
    let m = (ramification * bp).max(ramification * qp / 2) as i64;
    let r = ramification as i64;
    let coefficient = |k: i64, pole: usize, coeffs: &[Expr], factor: i64| {
        let index = k + pole as i64 * r;
        if index < 0 || index % r != 0 {
            c.zero()
        } else {
            m2(c, &int(c, factor), &coeffs[(index / r) as usize])
        }
    };
    let b = |k| coefficient(k, bp, &bc, r);
    let q = |k| coefficient(k, qp, &qc, r * r);
    let b0 = b(-m);
    let discriminant = cancel(c, &sub(c, &powi(c, &b0, 2), &m2(c, &int(c, 4), &q(-2 * m))))?;
    if !is_rational_lit(&discriminant) || discriminant.is_zero() {
        return Ok(None);
    }
    let gap = sqrt(c, &discriminant);
    let power = |k| pow(c, z, &div(c, &int(c, k), &int(c, r)));
    let order = c.order(&powi(c, z, n as i64), Some(&[(x.clone(), point.clone())]))?;
    let mut branches = Vec::new();
    for (constant, pivot) in constants.iter().zip([gap.clone(), neg(c, &gap)]) {
        let inverse = div(c, &pivot, &discriminant);
        let mut beta = vec![div(c, &sub(c, &pivot, &b0), &int(c, 2))];
        let gauged_q = |k: i64, beta: &[Expr]| -> Result<Expr> {
            let mut sum = q(k);
            for (i, v) in beta.iter().enumerate() {
                let i = i as i64 - m;
                sum = a2(c, &sum, &m2(c, v, &b(k - i)));
                if i == k {
                    sum = a2(c, &sum, &m2(c, &int(c, i), v));
                }
                let j = k - i + m;
                if let Some(other) = beta.get(j as usize) {
                    sum = a2(c, &sum, &m2(c, v, other));
                }
            }
            cancel(c, &expand(c, &sum)?)
        };
        for l in 1..=m {
            let value = gauged_q(-2 * m + l, &beta)?;
            beta.push(cancel(c, &expand(c, &m2(c, &neg(c, &value), &inverse))?)?);
        }
        if (-2 * m..=-m).any(|k| !gauged_q(k, &beta).is_ok_and(|v| v.is_zero())) {
            return Ok(None);
        }
        let mut coeffs = vec![c.one()];
        let depth = ramification * n;
        let aa = (1..depth)
            .map(|i| {
                let k = i as i64 - m;
                let correction = beta.get(i).cloned().unwrap_or_else(|| c.zero());
                a2(c, &b(k), &m2(c, &int(c, 2), &correction))
            })
            .collect::<Vec<_>>();
        let bb = (1..depth)
            .map(|i| gauged_q(i as i64 - m, &beta))
            .collect::<Result<Vec<_>>>()?;
        for k in 1..depth {
            let mut sum = c.zero();
            if k >= m as usize {
                let j = k - m as usize;
                sum = m2(c, &int(c, (j * j) as i64), &coeffs[j]);
            }
            for (j, value) in coeffs.iter().enumerate() {
                let i = k - j - 1;
                let factor = a2(c, &m2(c, &int(c, j as i64), &aa[i]), &bb[i]);
                sum = a2(c, &sum, &m2(c, value, &factor));
            }
            let a = div(c, &m2(c, &neg(c, &sum), &inverse), &int(c, k as i64));
            coeffs.push(cancel(c, &expand(c, &a)?)?);
        }
        let phase = add(
            c,
            (0..m)
                .map(|i| {
                    let k = i - m;
                    m2(c, &div(c, &beta[i as usize], &int(c, k)), &power(k))
                })
                .collect(),
        );
        let exponent = div(c, &beta[m as usize], &int(c, r));
        if has_infinity(&exponent) || facts(&exponent).real() != Some(true) {
            return Ok(None);
        }
        let mut terms = coeffs
            .into_iter()
            .enumerate()
            .map(|(k, a)| m2(c, &a, &power(k as i64)))
            .collect::<Vec<_>>();
        terms.push(order.clone());
        branches.push(mul(
            c,
            vec![
                constant.clone(),
                exp(c, &phase)?,
                pow(c, z, &exponent),
                add(c, terms),
            ],
        ));
    }
    Ok(Some(add(c, branches)))
}

/// Native-only inhomogeneous Frobenius request. Construct the analytic
/// particular jet of the regularized equation, rejecting forced resonances
/// (which would require logarithms). At ordinary points the same recurrence
/// leaves the first two coefficients free or sets them from same-centre data.
#[doc(hidden)]
pub fn forced_second_order_jet(
    c: &Context,
    equation: &Expr,
    f: Option<&Expr>,
    opts: &super::dsolve::OdeOpts,
) -> Result<Option<Expr>> {
    native_second_order_jet(c, equation, f, opts, false)
}

#[doc(hidden)]
pub fn exceptional_homogeneous_jet(
    c: &Context,
    equation: &Expr,
    f: Option<&Expr>,
    opts: &super::dsolve::OdeOpts,
) -> Result<Option<Expr>> {
    native_second_order_jet(c, equation, f, opts, true)
}

fn native_second_order_jet(
    c: &Context,
    equation: &Expr,
    f: Option<&Expr>,
    opts: &super::dsolve::OdeOpts,
    homogeneous: bool,
) -> Result<Option<Expr>> {
    use super::deutils::{ode_order, preprocess};
    use super::problem::linear_coefficients;

    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (residual, f) = preprocess(c, &residual, f)?;
    if f.args().len() != 1 || !is_symbol(&f.args()[0]) || ode_order(&residual, &f) != 2 {
        return Ok(None);
    }
    let n = opts.n.unwrap_or(6);
    if !(3..=12).contains(&n) {
        return Ok(None);
    }
    let x = &f.args()[0];
    let point = opts.x0.clone().unwrap_or_else(|| c.zero());
    if has(&point, x) {
        return Ok(None);
    }
    let z = sub(c, x, &point);
    let Some(coef) = linear_coefficients(c, &residual, &f, 2)? else {
        return Ok(None);
    };
    let [a0, a1, a2coef] = coef.terms.as_slice() else {
        return Ok(None);
    };
    if a2coef.is_zero() || (coef.rhs.is_zero() != homogeneous) {
        return Ok(None);
    }
    let mut ordinary = crate::assume::facts(&subs(c, a2coef, x, &point)?).nonzero() == Some(true);
    if ordinary {
        // Monic equations can still have poles in the lower coefficients.
        for lower in [a0, a1] {
            if has_infinity(&subs(c, lower, x, &point)?) {
                ordinary = false;
                break;
            }
        }
    }
    if !ordinary && opts.hint() == "2nd_power_series_ordinary" {
        return Ok(None);
    }
    let p = cancel(c, &div(c, &m2(c, &z, a1), a2coef))?;
    let q = cancel(c, &div(c, &m2(c, &powi(c, &z, 2), a0), a2coef))?;
    let forcing = cancel(
        c,
        &div(c, &m2(c, &powi(c, &z, 2), &neg(c, &coef.rhs)), a2coef),
    )?;
    if homogeneous && !ordinary {
        if !opts.ics.is_empty() || opts.hint() != "2nd_power_series_regular" {
            return Ok(None);
        }
        let constants = numbered_symbols(
            c,
            "C",
            1,
            &constant_exclusions(c, std::slice::from_ref(&residual)),
            2,
        );
        let (Some(pc), Some(qc)) = (
            analytic_quotient_coefficients(c, &p, x, &point, n + 7)?,
            analytic_quotient_coefficients(c, &q, x, &point, n + 7)?,
        ) else {
            if let Some(body) = symbolic_frobenius_jet(c, &p, &q, x, &point, n, &constants)? {
                return Ok(Some(eq(c, &f, &body)?));
            }
            return irregular_homogeneous_jet(c, &p, &q, x, &point, &z, n, &constants)?
                .map(|body| eq(c, &f, &body))
                .transpose();
        };
        let basis = match exceptional_frobenius_basis(c, &z, &pc, &qc, &constants)? {
            Some(basis) => basis,
            None => {
                let Some(basis) = resonant_frobenius_basis(c, &z, &pc, &qc, &constants)? else {
                    return Ok(None);
                };
                basis
            }
        };
        let tail = c.order(&powi(c, &z, n as i64), Some(&[(x.clone(), point)]))?;
        return Ok(Some(eq(c, &f, &a2(c, &basis, &tail))?));
    }
    let coeff = |expr: &Expr| analytic_quotient_coefficients(c, expr, x, &point, n);
    let (Some(pc), Some(qc), Some(rc)) = (coeff(&p)?, coeff(&q)?, coeff(&forcing)?) else {
        return Ok(None);
    };
    if ordinary
        && [&pc[0], &qc[0], &qc[1], &rc[0], &rc[1]]
            .iter()
            .any(|a| !a.is_zero())
    {
        return Ok(None);
    }
    let mut constants = numbered_symbols(
        c,
        "C",
        1,
        &constant_exclusions(c, std::slice::from_ref(&residual)),
        2,
    );
    if !opts.ics.is_empty() && !ordinary {
        return Ok(None);
    }
    let mut prescribed = [false; 2];
    for (condition, value) in &opts.ics {
        let k = if is_applied_undef(condition)
            && head(condition) == head(&f)
            && condition.args() == std::slice::from_ref(&point)
        {
            0
        } else if is_kind(condition, crate::expr::Compound::Subs) {
            let a = condition.args();
            if a[1].args() != std::slice::from_ref(x)
                || a[2].args() != std::slice::from_ref(&point)
                || a[0] != diff(c, &f, x)?
            {
                return Ok(None);
            }
            1
        } else {
            return Ok(None);
        };
        if prescribed[k] {
            return Ok(None);
        }
        prescribed[k] = true;
        constants[k] = value.clone();
    }
    let mut a = Vec::<Expr>::with_capacity(n);
    for (k, r) in rc.iter().enumerate() {
        let ik = int(c, k as i64);
        let divisor = cancel(
            c,
            &add(
                c,
                vec![
                    int(c, k as i64 * (k as i64 - 1)),
                    m2(c, &ik, &pc[0]),
                    qc[0].clone(),
                ],
            ),
        )?;
        let contribution = add(
            c,
            a.iter()
                .enumerate()
                .map(|(j, v)| {
                    m2(
                        c,
                        v,
                        &a2(c, &m2(c, &int(c, j as i64), &pc[k - j]), &qc[k - j]),
                    )
                })
                .collect(),
        );
        let next = cancel(c, &sub(c, r, &contribution))?;
        if divisor.is_zero() && next.is_zero() {
            a.push(if ordinary && k < 2 {
                constants[k].clone()
            } else {
                c.zero()
            });
        } else if crate::assume::facts(&divisor).nonzero() == Some(true) {
            a.push(cancel(c, &div(c, &next, &divisor))?);
        } else {
            return Ok(None);
        }
    }
    let particular = add(
        c,
        a.into_iter()
            .enumerate()
            .map(|(k, a)| m2(c, &a, &powi(c, &z, k as i64)))
            .collect(),
    );
    let result = if ordinary {
        let o = c.order(&powi(c, &z, n as i64), Some(&[(x.clone(), point)]))?;
        a2(c, &particular, &o)
    } else {
        // Keep the homogeneous Frobenius branch(es) and their declared tail.
        let (Some(pc), Some(qc)) = (
            analytic_quotient_coefficients(c, &p, x, &point, n + 7)?,
            analytic_quotient_coefficients(c, &q, x, &point, n + 7)?,
        ) else {
            return Ok(None);
        };
        let basis = match exceptional_frobenius_basis(c, &z, &pc, &qc, &constants)? {
            Some(basis) => Some(basis),
            None => resonant_frobenius_basis(c, &z, &pc, &qc, &constants)?,
        };
        if let Some(basis) = basis {
            let o = c.order(&powi(c, &z, n as i64), Some(&[(x.clone(), point)]))?;
            return Ok(Some(eq(c, &f, &add(c, vec![particular, basis, o]))?));
        }
        let match_ = PowerSeriesRegular {
            p,
            q,
            x0: point,
            terms: n,
        };
        let Some(homogeneous) = regular_solution(c, &residual, &f, &match_)? else {
            return Ok(None);
        };
        // The existing real-root recurrence may return only one branch;
        // do not advertise that as the general inhomogeneous family.
        let body = rhs(&homogeneous);
        if !constants.iter().all(|constant| has(&body, constant)) {
            return Ok(None);
        }
        a2(c, &particular, &body)
    };
    Ok(Some(eq(c, &f, &result)?))
}

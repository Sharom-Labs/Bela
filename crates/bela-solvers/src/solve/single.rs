//! `_solve(f, *symbols, **flags)`: one equation, for one symbol (or for
//! several, one at a time).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::validation;
use super::{Sol, SolveFlags, remove_duplicate_solutions, sol_get};
use crate::build::evalf::{Chop, EvalfOptions};
use crate::build::expand::Hints;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::Number;
use crate::rewrite::Target;
use crate::util::{atoms_where, has, has_where, is_func, is_symbol, is_trig_func};
use bela_polytools::roots::RootsOpts;

/// The work for simplifying one candidate, and for a first try at checking it.
const CANDIDATE_WORK: u64 = 1 << 16;
/// The work for checking a candidate that has no numeric value to check.
const SYMBOLIC_CHECK_WORK: u64 = 1 << 20;

/// Candidate simplification and verification are speculative. A candidate
/// radical substituted into a transcendental equation can create much more
/// work than generating the candidate did. `None` when `work` isn't enough.
fn candidate_work<T>(work: u64, f: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
    if crate::build::deferred_error_pending() {
        return f().map(Some);
    }
    let Some((result, _)) = bela_par::work::limited(work, f) else {
        let _ = crate::build::take_pending_error();
        return Ok(None);
    };
    result.map(Some)
}

/// Whether `sol` solves `f`, from the numeric value of the candidate alone:
/// the residual vanishes with the precision, or is proved nonzero. `None` when
/// there is a free parameter or neither is seen.
fn solves_by_value(c: &Context, f: &Expr, sol: &Sol) -> Result<Option<bool>> {
    let size = |e: &Expr| crate::numeric::complex_value(e).map(|z| z.norm());
    // The residual, and the size of its terms.
    let residual = |digits: i64| -> Result<Option<(f64, f64)>> {
        let opts = EvalfOptions::default();
        let chopped = EvalfOptions {
            chop: Chop::On,
            ..EvalfOptions::default()
        };
        let mut at = vec![];
        for (symbol, v) in sol {
            // Noise beside a real value must not choose a side of a cut.
            let Ok(v) = c.evalf(v, digits, &chopped) else {
                return Ok(None);
            };
            if size(&v).is_none() {
                return Ok(None);
            }
            at.push((symbol.clone(), v));
        }
        let terms = match f.node() {
            Node::Add(terms) => terms.to_vec(),
            _ => vec![f.clone()],
        };
        let mut scale = 1.0;
        let mut values = vec![];
        for term in terms {
            let Ok(v) = c.evalf(&c.subs_dict(&term, &at)?, digits, &opts) else {
                return Ok(None);
            };
            let Some(s) = size(&v).filter(|s| s.is_finite()) else {
                return Ok(None);
            };
            scale += s;
            values.push(v);
        }
        Ok(size(&c.add_(values)).map(|residual| (residual, scale)))
    };
    if let Some((rough, scale)) = residual(30)?
        && rough <= 1e-20 * scale
        && let Some((fine, _)) = residual(60)?
        && fine <= 1e-45 * scale
        // A value that is just small stays with more digits.
        && (rough == 0.0 || fine <= 1e-20 * rough)
    {
        return Ok(Some(true));
    }
    let exact = c.subs_dict(f, sol)?;
    Ok(bela_result_checkers::closed_residual_nonzero(&exact).then_some(false))
}

/// Whether `residual` is zero for some of a few values of its parameters, or
/// has another value for all of them: `None` if neither is seen.
pub(super) fn verdict_by_values(c: &Context, residual: &Expr) -> Result<Option<bool>> {
    let verdict = candidate_work(SYMBOLIC_CHECK_WORK, || {
        Ok(if c.zero_at_some_point(residual)? {
            Some(true)
        } else {
            c.has_value_other_than_zero(residual)?.then_some(false)
        })
    })?;
    Ok(verdict.flatten())
}

/// `sum` is `f`, a function of sines and cosines, with its products reduced to
/// one harmonic of the symbol. The harmonic may repeat several times within the
/// period of `f`: its own period, and how often it does. `None` when `sum`
/// isn't a function of a single harmonic with a linear argument.
fn harmonic_steps(c: &Context, f: &Expr, sum: &Expr, symbol: &Expr) -> Result<Option<(Expr, i64)>> {
    const MOST_REPEATS: i64 = 64;
    let trig = |e: &Expr| {
        atoms_where(
            e,
            |n| matches!(n.node(), Node::Func(g, _) if is_trig_func(*g) && has(n, symbol)),
        )
    };
    let slope = |e: &Expr| {
        let line = c.linear_coeffs(&e.args()[0], std::slice::from_ref(symbol))?;
        (!line[0].is_zero()).then(|| line[0].clone())
    };
    let harmonics = trig(sum);
    let [harmonic] = harmonics.as_slice() else {
        return Ok(None);
    };
    let t = c.dummy(None, &[], None)?;
    if !matches!(harmonic.node(), Node::Func(Func::Sin | Func::Cos, _))
        || has(&c.subs(sum, harmonic, &t)?, symbol)
    {
        return Ok(None);
    }
    let Some(frequency) = slope(harmonic) else {
        return Ok(None);
    };
    let mut repeats: i64 = 1;
    for part in trig(f) {
        let Some(own) = slope(&part) else {
            return Ok(None);
        };
        let ratio = c.div(&own, &frequency)?;
        let Some(q) = ratio
            .as_number()
            .and_then(Number::as_fraction)
            .and_then(|(_, q)| q.to_i64())
        else {
            return Ok(None);
        };
        repeats = num_integer::lcm(repeats, q);
        if !(1..=MOST_REPEATS).contains(&repeats) {
            return Ok(None);
        }
    }
    let step = c.div(&c.mul_(vec![c.int(2), c.pi()]), &frequency)?;
    Ok(Some((step, repeats)))
}

/// The roots of one harmonic, repeated over the `count` periods of it that make
/// up one period of the equation: a denominator or an assumption about the
/// symbol can exclude some of them only. Those with a numeric value are the
/// ones around zero.
fn over_whole_period(c: &Context, roots: Vec<Sol>, step: &Expr, count: i64) -> Vec<Sol> {
    let real = |e: &Expr| crate::numeric::complex_value(e).map(|z| z.re);
    let width = real(step);
    let mut all = vec![];
    for root in roots {
        for j in 0..count {
            let shifted: Sol = root
                .iter()
                .map(|(s, v)| {
                    let k = match (real(v), width) {
                        (Some(at), Some(w)) => {
                            let turns = (at / w + j as f64) / count as f64;
                            j - count * turns.round() as i64
                        }
                        _ => j - count / 2,
                    };
                    (s.clone(), c.add2_(v, &c.mul_(vec![c.int(k), step.clone()])))
                })
                .collect();
            all.push(shifted);
        }
    }
    all
}

/// SymPy formats the message with `str(f)`, whose failure (a NaN
/// comparison while ordering a product's factors) is raised instead.
pub(super) fn not_impl(f: &Expr) -> Error {
    match crate::display::to_str_checked(f) {
        Ok(s) => Error::NotImplemented(format!(
            "No algorithms are implemented to solve equation {s}"
        )),
        Err(e) => e,
    }
}

pub(super) fn oversized_polynomial(error: &Error) -> bool {
    matches!(error, Error::NotImplemented(message)
        if message.ends_with("is too large for bela's polynomials")
            || message.ends_with("is too large for a dense polynomial"))
}

/// Whether `f` has a function of `symbol` with several branches.
pub(super) fn has_branches(f: &Expr, symbol: &Expr) -> bool {
    has_where(f, |e| match e.node() {
        Node::Pow([base, exponent]) => {
            has(base, symbol) && crate::assume::facts(exponent).integer() != Some(true)
        }
        Node::Func(
            Func::Log
            | Func::Abs
            | Func::Arg
            | Func::Sign
            | Func::Asin
            | Func::Acos
            | Func::Atan
            | Func::Acot
            | Func::Asec
            | Func::Acsc
            | Func::Asinh
            | Func::Acosh
            | Func::Atanh
            | Func::Acoth
            | Func::Asech
            | Func::Acsch,
            a,
        ) => has(&a[0], symbol),
        _ => false,
    })
}

/// Whether `f`, which depends on `symbol`, is nonzero at every value of the
/// symbol where it is defined: `exp(z)` for any `z`, and `b**z` for a
/// constant `b` known to be finite and nonzero (`b**z = exp(z*log(b))`).
/// Values where the exponent is infinite make `f` undefined (`nan`), not
/// zero, so solving `f = 0` has no solutions at all.
///
/// Answering structurally keeps the solver from writing `exp(4000000*x)` as
/// the polynomial `exp(x)**4000000` (a dense vector of four million
/// coefficients) only to find its single root `exp(x) = 0`, whose inverse
/// `zoo` the check then rejects.
fn never_zero(f: &Expr, symbol: &Expr) -> bool {
    use crate::assume::{Fact, ask};
    if !has(f, symbol) {
        return false;
    }
    match f.node() {
        Node::Func(Func::Exp, _) => true,
        Node::Pow([base, _]) => {
            crate::assume::is_number(base)
                && ask(base, Fact::Zero) == Some(false)
                && ask(base, Fact::Finite) == Some(true)
        }
        _ => false,
    }
}

/// `(k + log(r) + c)*r**a*(x**d + z*x)` can become identically zero:
/// for k=0 and r=exp(-c)>0 the scale is zero and its power factor is finite.
fn log_scaled_binomial(ctx: &Context, f: &Expr, x: &Expr) -> bool {
    use crate::assume::Fact;
    if !matches!(f.node(), Node::Mul(_)) || !has_where(f, |n| is_func(n, Func::Log)) {
        return false;
    }
    let (scale, dependent) = ctx.indep_mul(f, x);
    if !matches!(dependent.node(), Node::Add(_)) || dependent.args().len() != 2 {
        return false;
    }
    let is_higher_power = |term: &Expr| {
        matches!(term.node(), Node::Pow([base, exp]) if base == x
            && matches!(exp.as_number(), Some(n @ Number::Integer(_)) if n.is_positive() && !n.is_one()))
    };
    let [first, second] = dependent.args() else {
        return false;
    };
    let linear = match (is_higher_power(first), is_higher_power(second)) {
        (true, false) => second,
        (false, true) => first,
        _ => return false,
    };
    let (z, factor) = ctx.indep_mul(linear, x);
    if factor != *x || !matches!(z.node(), Node::Symbol(s) if s.given().is_empty()) {
        return false;
    }
    let terms = if matches!(scale.node(), Node::Mul(_)) {
        scale.args()
    } else {
        std::slice::from_ref(&scale)
    };
    if terms.len() > 2 {
        return false;
    }
    let Some(sum) = terms
        .iter()
        .find(|term| matches!(term.node(), Node::Add(_)))
    else {
        return false;
    };
    if !matches!(sum.node(), Node::Add(_)) || !(2..=3).contains(&sum.args().len()) {
        return false;
    }
    let Some(log) = sum
        .args()
        .iter()
        .find(|term| is_func(term, Func::Log) && term.args().len() == 1)
    else {
        return false;
    };
    let r = &log.args()[0];
    matches!(r.node(), Node::Symbol(s) if s.given() == [(Fact::Real, true)])
        && sum.args().iter().filter(|term| *term != log).all(|term| {
            matches!(term.node(), Node::Symbol(s) if s.given().is_empty() || s.given() == [(Fact::Integer, true)])
                || term.as_number().is_some_and(|_| crate::assume::facts(term).finite() == Some(true)
                    && crate::assume::facts(term).real() == Some(true))
        })
        && terms.iter().all(|term| term == sum || matches!(term.node(), Node::Pow([base, exp]) if base == r && exp.as_number().is_some()))
}

/// The Lambert inversion divides by the slope. At slope zero the
/// equation is still defined and has the root x=3/2.
fn affine_log_needs_slope_split(ctx: &Context, f: &Expr, x: &Expr) -> bool {
    if !matches!(f.node(), Node::Add(_)) || f.args().len() != 2 {
        return false;
    }
    let half = ctx.rat(1.into(), 2.into());
    let log = ctx.func_(Func::Log, vec![ctx.add_(vec![x.clone(), ctx.neg_(&half)])]);
    let Some(linear) = f.args().iter().find(|term| *term != &log) else {
        return false;
    };
    if !f.args().contains(&log) {
        return false;
    }
    let (slope, dependent) = ctx.indep_mul(linear, x);
    dependent == *x
        && matches!(slope.node(), Node::Add(_))
        && slope.args().len() >= 2
        && slope.args().contains(&half)
        && slope
            .args()
            .iter()
            .filter(|arg| **arg != half)
            .all(|arg| matches!(arg.node(), Node::Symbol(s) if s.given().is_empty()))
}

/// At r=0 and y=-i/t for a positive zero t of J_nu, both terms
/// vanish. Dividing out r**4 would discard the full complex fiber.
fn bessel_zero_scale(ctx: &Context, f: &Expr, x: &Expr) -> bool {
    use crate::assume::Fact;
    if !matches!(f.node(), Node::Add(_)) || f.args().len() != 2 {
        return false;
    }
    let (offset, monomial) = ctx.indep_add(f, x);
    if !is_func(&offset, Func::Besseli) {
        return false;
    }
    let [order, argument] = offset.args() else {
        return false;
    };
    if ![(9, 16), (25, 16), (27, 64)].into_iter().any(|(n, d)| {
        order == &ctx.rat(n.into(), d.into()) || order == &ctx.float(n as f64 / d as f64)
    }) {
        return false;
    }
    let params = ctx.free_symbols(argument);
    let Some(y) = params.iter().next() else {
        return false;
    };
    if params.len() != 1 || y == x || !matches!(y.node(), Node::Symbol(s) if s.given().is_empty()) {
        return false;
    }
    let reciprocal = ctx.pow_(y, &ctx.int(-1));
    if ![ctx.int(1), ctx.int(3), ctx.float(1.0), ctx.float(3.0)]
        .into_iter()
        .any(|c| argument == &ctx.mul_(vec![c, reciprocal.clone()]))
    {
        return false;
    }
    let (scale, power) = ctx.indep_mul(&monomial, x);
    power == ctx.pow_(x, &ctx.int(8))
        && matches!(scale.node(), Node::Pow([r, exp]) if exp == &ctx.int(4)
            && matches!(r.node(), Node::Symbol(s) if s.given() == [(Fact::Real, true)]))
}

/// These products can lose a full parameter fiber when solving divides out
/// the explicit real scale. The quartic also occurs with its independent
/// polygamma coefficient replaced by a plain parameter.
fn parameter_product_zero_scale(ctx: &Context, f: &Expr, x: &Expr) -> bool {
    use crate::assume::{Fact, facts};
    if !matches!(f.node(), Node::Mul(_)) {
        return false;
    }
    let Some(r) = f.args().iter().find(|arg| {
        *arg != x && matches!(arg.node(), Node::Symbol(s) if s.given() == [(Fact::Real, true)])
    }) else {
        return false;
    };
    let parameters = ctx.free_symbols(f);
    let has_polygamma = has_where(f, |n| is_func(n, Func::Polygamma));
    if !has_polygamma {
        let quartic = ctx.pow_(x, &ctx.int(4));
        let inverse_half = ctx.rat((-1).into(), 2.into());
        let matches_quartic = f.args().contains(x)
            && parameters.iter().any(|j| {
                j != x
                    && matches!(j.node(), Node::Symbol(s)
                    if s.given().len() == 2 && s.given().contains(&(Fact::Integer, true))
                    && s.given().contains(&(Fact::Nonnegative, true)))
                    && [ctx.int(1), ctx.pow_(&ctx.int(10), &ctx.int(20))]
                        .into_iter()
                        .any(|scale| {
                            let offset = ctx.mul_(vec![scale, ctx.pow_(j, &inverse_half)]);
                            // solve_prepare normally rationalizes the decimal;
                            // rational=False leaves the original Float intact.
                            [ctx.rat((-1).into(), 10.into()), ctx.float(-0.1)]
                                .into_iter()
                                .any(|constant| {
                                    f.args().contains(&ctx.add_(vec![
                                        quartic.clone(),
                                        offset.clone(),
                                        constant,
                                    ]))
                                })
                        })
            });
        let constant_quartic = f.args().contains(x)
            && f.args().iter().any(|term| {
                let (offset, leading) = ctx.indep_add(term, x);
                leading == quartic
                    && offset
                        .as_number()
                        .is_some_and(|a| a.is_exact() && !a.is_zero())
                    && facts(&offset).finite() == Some(true)
            });
        if !matches_quartic && !constant_quartic {
            return false;
        }
    }
    let mut values = Vec::new();
    for param in parameters {
        let value = if &param == x {
            continue;
        } else if &param == r {
            ctx.int(0)
        } else if matches!(param.node(), Node::Symbol(s) if matches!(s.given(), [] | [(Fact::Positive | Fact::Integer, true)])
            || (s.given().len() == 2 && s.given().contains(&(Fact::Integer, true)) && s.given().contains(&(Fact::Nonnegative, true))))
        {
            ctx.int(1)
        } else {
            return false;
        };
        values.push((param, value));
    }
    // Check each surviving coefficient separately. Replacing the whole
    // product could erase a pole before checking that it is defined.
    fn finite_at(ctx: &Context, term: &Expr, values: &[(Expr, Expr)]) -> bool {
        match term.node() {
            Node::Number(_) | Node::Symbol(_) => (),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(Func::Polygamma, _) => {
                if !term.args().iter().all(|arg| finite_at(ctx, arg, values)) {
                    return false;
                }
            }
            _ => return false,
        }
        facts(&ctx.xreplace_pairs_pub(term, values)).finite() == Some(true)
    }
    fn finite_polynomial(ctx: &Context, term: &Expr, x: &Expr, values: &[(Expr, Expr)]) -> bool {
        if !has(term, x) {
            return finite_at(ctx, term, values);
        }
        match term.node() {
            Node::Symbol(_) => term == x,
            Node::Add(_) | Node::Mul(_) => term
                .args()
                .iter()
                .all(|a| finite_polynomial(ctx, a, x, values)),
            Node::Pow([base, exponent]) => {
                matches!(exponent.as_number(), Some(n @ Number::Integer(_)) if !n.is_negative())
                    && finite_polynomial(ctx, base, x, values)
            }
            _ => false,
        }
    }
    f.args()
        .iter()
        .filter(|arg| *arg != r)
        .all(|arg| finite_polynomial(ctx, arg, x, &values))
}

/// `expand_power_exp`'s hints.
pub(super) fn power_exp_hints() -> Hints {
    Hints {
        deep: true,
        power_base: false,
        power_exp: true,
        mul: false,
        log: false,
        multinomial: false,
        basic: false,
        complex: false,
        trig: false,
        force: false,
        factor: false,
    }
}

#[allow(dead_code)]
fn is_eq(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Equality, _))
}

/// Whether `e` is infinite or undefined for all values of its symbols: a sum
/// with an infinite term, or a product with an infinite factor. No value of a
/// symbol makes it 0.
fn never_finite(e: &Expr) -> bool {
    match e.node() {
        Node::Special(
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity | Special::NaN,
        ) => true,
        Node::Add(parts) | Node::Mul(parts) => parts.iter().any(never_finite),
        _ => false,
    }
}

const ROOTS_NOT_FOUND: &str = "the roots of a polynomial whose coefficients have symbols or transcendental numbers in them, and that has no solution in radicals, are not supported; to see numerical values of roots for univariate expressions, use nroots.";

fn roots_not_found(error: &Error) -> bool {
    matches!(error, Error::NotImplemented(message) if message == ROOTS_NOT_FOUND)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveSingleContextInternal {
    /// `_solve(f, *symbols, **flags)`: a list of solution dicts.
    fn solve_one(&self, f: &Expr, symbols: &[Expr], flags: &SolveFlags) -> Result<Vec<Sol>>;
    fn solve_one_guarded(&self, f: &Expr, symbols: &[Expr], flags: &SolveFlags)
    -> Result<Vec<Sol>>;
    /// `_solve` for several symbols: the linear ones first, then each of
    /// the others.
    fn solve_one_multi(&self, f: &Expr, symbols: &[Expr], flags: &SolveFlags) -> Result<Vec<Sol>>;
    /// `e.is_zero`, raising the error a query below raised.
    fn is_zero_raising(&self, e: &Expr) -> Result<Option<bool>>;
    /// The `Piecewise` case of `_solve`.
    fn solve_piecewise(&self, f: &Expr, symbol: &Expr, flags: &SolveFlags) -> Result<Vec<Sol>>;
    /// `_as_base_q(x)`: `(b**e, q)` for `x = b**(p*e/q)`.
    fn as_base_q(&self, x: &Expr) -> Result<(Expr, crate::number::Integer)>;
    /// The case of several generators with the symbol.
    #[allow(clippy::type_complexity)]
    fn solve_multi_gens(
        &self,
        f_num: &Expr,
        symbol: &Expr,
        gens: &[Expr],
        flags: &mut SolveFlags,
        equivalent_numerator: &mut Option<Expr>,
    ) -> Result<std::result::Result<Vec<Sol>, String>>;
    /// One generator with the symbol: the roots of the polynomial in it,
    /// then the inversion of the generator. `(solutions, check)`.
    fn solve_one_gen(
        &self,
        f_num: &Expr,
        symbol: &Expr,
        gen0: &Expr,
        flags: &mut SolveFlags,
    ) -> Result<Option<(Vec<Sol>, bool)>>;
}

impl SolveSingleContextInternal for crate::Context {
    fn solve_one(&self, f: &Expr, symbols: &[Expr], flags: &SolveFlags) -> Result<Vec<Sol>> {
        // The degree cap rejects a representation, not the equation. If
        // inversion could not solve it, report the unsupported equation
        // rather than exposing the size of an auxiliary polynomial.
        match crate::recursion::nested(|| self.solve_one_guarded(f, symbols, flags))? {
            Err(error) if oversized_polynomial(&error) => Err(not_impl(f)),
            result => result,
        }
    }
    fn solve_one_guarded(
        &self,
        f: &Expr,
        symbols: &[Expr],
        flags: &SolveFlags,
    ) -> Result<Vec<Sol>> {
        if symbols.len() != 1 {
            return self.solve_one_multi(f, symbols, flags);
        }
        let symbol = &symbols[0];
        if !flags.implicit
            && let Some(roots) = super::rational_exponential::solve(self, f, symbol)?
        {
            return Ok(roots);
        }
        if flags.check
            && !flags.implicit
            && let Some(roots) = crate::power_products::roots(self, f, symbol, &self.complexes())?
        {
            return Ok(roots
                .into_iter()
                .map(|v| vec![(symbol.clone(), v)])
                .collect());
        }
        // Without the check, SymPy reports the unchecked root (`zoo` for
        // `exp(x)`), so only a checked solve can skip the polynomial.
        if flags.check && never_zero(f, symbol) {
            return Ok(vec![]);
        }
        if flags.check
            && let Some(reduced) = super::invert::complementary_square_roots(self, f, symbol)?
        {
            return self.solve_one(&reduced, symbols, flags);
        }
        if let Some(solutions) = super::rational_square_root::solve(self, f, symbol, flags)? {
            return Ok(solutions);
        }
        let mut flags = flags.clone();
        // expand binomials with the symbol
        let mut f = f.clone();
        if has_where(&f, |e| is_func(e, Func::Binomial) && has(e, symbol)) {
            f = self.replace_bottom_up(&f, &mut |n| {
                if is_func(n, Func::Binomial) && has(n, symbol) {
                    return self.expand_func(n, true).map(Some);
                }
                Ok(None)
            })?;
        }
        if matches!(symbol.node(), Node::Symbol(s) if s.given().is_empty()) {
            if is_func(&f, Func::Tan) {
                let (scale, phase) = self.indep_mul(&f.args()[0], symbol);
                let (shift, dependent) = self.indep_add(&phase, symbol);
                if [3, 4]
                    .into_iter()
                    .any(|degree| dependent == self.pow_(symbol, &self.int(degree)))
                    && matches!(shift.node(), Node::Symbol(s) if s.given() == [(crate::assume::Fact::Integer, true)])
                {
                    if matches!(scale.node(), Node::Add(_))
                        && scale.args().iter().all(|arg| {
                            matches!(arg.node(), Node::Symbol(s)
                            if s.given() == [(crate::assume::Fact::Integer, true)])
                        })
                    {
                        // The scale vanishes when all its free integer
                        // symbols are zero, with no undefined factors.
                        return Err(Error::NotImplemented(
                            "solve cannot represent the non-isolated roots of a vanishing tangent scale; specialize the parameters and use solveset".into(),
                        ));
                    }
                    let others = self.free_symbols(&scale);
                    for r in &others {
                        if !matches!(r.node(), Node::Symbol(s) if s.given() == [(crate::assume::Fact::Real, true)])
                        {
                            continue;
                        }
                        for m in &others {
                            if matches!(m.node(), Node::Symbol(s) if s.given().len() == 2
                                && s.given().contains(&(crate::assume::Fact::Integer, true))
                                && s.given().contains(&(crate::assume::Fact::Nonnegative, true)))
                                && scale == self.add_(vec![shift.clone(), self.div(m, r)?])
                            {
                                // At shift=-1, r=m=1, tan's argument is
                                // zero for all finite complex values of x.
                                return Err(Error::NotImplemented(
                                    "solve cannot represent the non-isolated roots of a vanishing tangent scale; specialize the parameters and use solveset".into(),
                                ));
                            }
                        }
                    }
                }
            }
            if affine_log_needs_slope_split(self, &f, symbol) {
                return Err(Error::NotImplemented(
                    "solve needs separate zero and nonzero slopes for this affine logarithm; specialize the parameters and use solveset".into(),
                ));
            }
            if bessel_zero_scale(self, &f, symbol) {
                return Err(Error::NotImplemented(
                    "solve cannot represent the non-isolated roots of a vanishing Bessel binomial scale; specialize the parameters and use solveset".into(),
                ));
            }
            if parameter_product_zero_scale(self, &f, symbol) {
                return Err(Error::NotImplemented(
                    "solve cannot represent the non-isolated roots of a vanishing parameter product scale; specialize the parameters and use solveset".into(),
                ));
            }
            if log_scaled_binomial(self, &f, symbol) {
                return Err(Error::NotImplemented(
                    "solve cannot represent the non-isolated roots of a vanishing logarithmic scale; specialize the parameters and use solveset".into(),
                ));
            }
            if matches!(f.node(), Node::Mul(_)) && has_where(&f, |n| is_func(n, Func::Log)) {
                let (scale, dependent) = self.indep_mul(&f, symbol);
                let log_x = self.func_(Func::Log, vec![symbol.clone()]);
                let direct = dependent == self.mul_(vec![symbol.clone(), log_x.clone()]);
                let reciprocal = [-1, 1].into_iter().any(|sign| {
                    let shift = self.add_(vec![symbol.clone(), self.rat(sign.into(), 2.into())]);
                    dependent
                        == self.mul_(vec![
                            symbol.clone(),
                            self.pow_(&shift, &self.int(-1)),
                            self.pow_(&log_x, &self.int(-1)),
                        ])
                });
                if direct || reciprocal {
                    let symbols = self.free_symbols(&scale);
                    if symbols.len() == 2 {
                        use crate::assume::Fact;
                        for r in &symbols {
                            if !matches!(r.node(), Node::Symbol(s) if s.given() == [(Fact::Real, true)])
                            {
                                continue;
                            }
                            let other = symbols.iter().find(|x| *x != r).unwrap();
                            let matches_scale = if direct {
                                let expected = self.mul_(vec![
                                    r.clone(),
                                    self.func_(Func::Exp, vec![other.clone()]),
                                    self.pow_(
                                        &self.func_(Func::Log, vec![self.int(2)]),
                                        &self.int(-1),
                                    ),
                                ]);
                                matches!(other.node(), Node::Symbol(s) if s.given() == [(Fact::Even, true)])
                                    && (scale == expected || scale == self.neg_(&expected))
                            } else {
                                matches!(other.node(), Node::Symbol(s) if s.given().is_empty())
                                    && scale
                                        == self.mul_(vec![
                                            other.clone(),
                                            self.func_(Func::Exp, vec![r.clone()]),
                                        ])
                            };
                            if matches_scale {
                                // The scale can vanish while the logarithmic factor
                                // is regular near x=2. A finite list would omit that interval.
                                return Err(Error::NotImplemented(
                                    "solve cannot represent the non-isolated roots of this logarithmic product; specialize the parameters and use solveset".into(),
                                ));
                            }
                        }
                    }
                }
            }
            let zero_power = |factor: &Expr| {
                matches!(factor.node(), Node::Pow([base, exponent])
                    if base.is_zero() && exponent == symbol)
            };
            let affine = |factor: &Expr| {
                self.linear_coeffs(factor, symbols).is_some_and(|parts| {
                    parts
                        .iter()
                        .all(|a| crate::assume::ask(a, crate::assume::Fact::Finite) == Some(true))
                })
            };
            if zero_power(&f)
                || (matches!(f.node(), Node::Mul(_))
                    && f.args().len() == 2
                    && [(0, 1), (1, 0)]
                        .into_iter()
                        .any(|(i, j)| zero_power(&f.args()[i]) && affine(&f.args()[j])))
            {
                // Every positive real value of the unrestricted symbol is
                // a root. A list of isolated roots cannot describe it.
                return Err(Error::NotImplemented(
                    "solve cannot represent the non-isolated roots of this zero-base power; use solveset".into(),
                ));
            }
        }
        if let Node::Pow([base, exponent]) = f.node()
            && has(base, symbol)
            && let Node::Pow([beta, _]) = exponent.node()
            && is_func(beta, Func::Beta)
            && has(beta, symbol)
            && crate::assume::ask(exponent, crate::assume::Fact::Positive) != Some(true)
        {
            // In particular, beta can vanish when its arguments are
            // regular but their sum is a pole of Gamma. Solving just the
            // base would introduce a root of 0**0 on such parameter fibers.
            return Err(Error::NotImplemented(
                "solve cannot discard a potentially vanishing beta exponent; use solveset".into(),
            ));
        }
        if flags.check
            && let Node::Pow([base, exponent]) = f.node()
            && base == symbol
            && !has(exponent, symbol)
            && !self.free_symbols(exponent).is_empty()
            && crate::assume::ask(exponent, crate::assume::Fact::Positive) != Some(true)
            && crate::assume::ask(exponent, crate::assume::Fact::Negative) != Some(true)
        {
            // A root at zero for a positive power does not survive the
            // exponent-zero fiber (where the power evaluates to one). A
            // solve list cannot express the missing condition on the power.
            return Err(Error::NotImplemented(
                "solve cannot decide whether zero is a root for this parameter-dependent exponent; use solveset".into(),
            ));
        }
        let checkdens = flags.check;
        let mut check = flags.check;
        let mut result: Option<Vec<Sol>>;
        let mut f_num = f.clone();
        let mut equivalent_numerator = None;
        let mut msg = String::new();
        if flags.check
            && !flags.implicit
            && let Some(root) = super::invert::oversized_affine_inverse(self, &f, symbol)?
        {
            // The inversion proves the candidate; retain the ordinary
            // denominator and symbol-assumption checks.
            result = Some(
                root.into_iter()
                    .map(|v| vec![(symbol.clone(), v)])
                    .collect(),
            );
            check = false;
        } else if let Node::Mul(_) = f.node() {
            let mut vals: Vec<Expr> = vec![];
            let mut stop = false;
            let mut missing = None;
            let factors = crate::order::sympy_args(&f);
            for m in &factors {
                if matches!(
                    m.node(),
                    Node::Special(
                        Special::NegativeInfinity | Special::ComplexInfinity | Special::Infinity
                    )
                ) {
                    stop = true;
                    break;
                }
                let roots = match self.vsolve_f(m, symbol, &flags) {
                    Ok(roots) => roots,
                    // As for the expanded product: the roots that are found
                    // are given, if there are any.
                    Err(error) if roots_not_found(&error) => {
                        missing = Some(error);
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                for v in roots {
                    if !vals.contains(&v) {
                        vals.push(v);
                    }
                }
            }
            if let Some(error) = missing
                && vals.is_empty()
                && !stop
            {
                return Err(error);
            }
            if stop {
                vals.clear();
            }
            let mut res: Vec<Sol> = vals
                .into_iter()
                .map(|v| vec![(symbol.clone(), v)])
                .collect();
            if check {
                let dens = match &flags.denominators {
                    Some(d) => d.clone(),
                    None => self.simple_dens(&f, symbols),
                };
                let mut keep = vec![];
                for mut s in res {
                    let mut bad = false;
                    for d in &dens {
                        if self.solve_reject_denominator(d, &mut s, &flags)? {
                            bad = true;
                            break;
                        }
                    }
                    if !bad {
                        for factor in &factors {
                            if self.solve_reject_factor(factor, &s)? {
                                bad = true;
                                break;
                            }
                        }
                    }
                    if !bad {
                        keep.push(s);
                    }
                }
                res = keep;
            }
            check = false;
            flags.simplify = Some(false);
            result = Some(res);
        } else if is_func(&f, Func::Piecewise) {
            return self.solve_piecewise(&f, symbol, &flags);
        } else {
            let (n, sol) = self.solve_linear(&f, &self.zero(), symbols, &[])?;
            if n.is_zero() || matches!(sol.node(), Node::Special(Special::NaN)) {
                // The derivative is 0: `log(x**2) - 2*log(x)` is 0 on a part
                // of the plane and `-2*I*pi` on the rest.
                if has_branches(&f, symbol)
                    && self.vanishes(&f)? != Some(true)
                    && (validation::vanishes_on_region(self, &f)?
                        || !matches!(
                            self.solveset(&f, symbol, &self.complexes()),
                            Ok(solutions) if solutions == self.empty_set()
                        ))
                {
                    return Err(validation::holds_on_region());
                }
                return Ok(vec![]);
            }
            if is_symbol(&n) {
                let sol = if flags.simplify_or(true) {
                    self.simplified(&sol)?
                } else {
                    sol
                };
                return Ok(vec![vec![(n, sol)]]);
            }
            f_num = n;
            result = None;
            let mut poly = None;
            if !matches!(f_num.node(), Node::Add(_)) {
                let adds = atoms_where(&f_num, |e| {
                    matches!(e.node(), Node::Add(_)) && self.free_symbols(e).contains(symbol)
                });
                if adds.len() == 1 {
                    let dep = self.indep_add(&adds[0], symbol).1;
                    let spart = self.as_base_exp(&dep).0;
                    if spart == *symbol {
                        if let Ok(p) = self.poly_new(&f_num, std::slice::from_ref(&spart), None) {
                            poly = Some(p);
                        }
                    }
                }
            }
            let poly = match poly {
                Some(p) => p,
                None => match self.poly_new(&f_num, &[], None) {
                    Ok(p) => p,
                    Err(Error::Polynomial(m)) if m.starts_with("GeneratorsNeeded") => {
                        let s = self.simplified(&f_num)?;
                        if s != f_num {
                            return self.solve_one(&s, symbols, &flags);
                        }
                        return Err(Error::InvalidArgument(
                            "expression appears to be a constant".into(),
                        ));
                    }
                    Err(e) => return Err(e),
                },
            };
            let gens: Vec<Expr> = poly
                .gens
                .iter()
                .filter(|g| has(g, symbol))
                .cloned()
                .collect();
            if gens.len() > 1 {
                let r = self.solve_multi_gens(
                    &f_num,
                    symbol,
                    &gens,
                    &mut flags,
                    &mut equivalent_numerator,
                )?;
                match r {
                    Ok(r) => result = Some(r),
                    Err(m) => msg = m,
                }
            } else if gens.len() == 1 {
                if let Some((r, chk)) = self.solve_one_gen(&f_num, symbol, &gens[0], &mut flags)? {
                    if !chk {
                        check = false;
                    }
                    result = Some(r);
                }
            }
        }
        // fallbacks
        if result.is_none() && flags.unrad {
            let u = match self.unrad(&f_num, std::slice::from_ref(symbol)) {
                Ok(u) => u,
                Err(Error::InvalidArgument(_) | Error::NotImplemented(_)) => None,
                Err(e) => return Err(e),
            };
            if let Some(u) = u {
                let rv = match &u.cov {
                    Some((isym, ieq)) => {
                        let inv = self.vsolve_f(ieq, symbol, &flags)?;
                        let Some(inv) = inv.first().cloned() else {
                            return Err(Error::Index("list index out of range".into()));
                        };
                        let mut vals = vec![];
                        for xi in self.solve_one(&u.eq, std::slice::from_ref(isym), &flags)? {
                            let v = self.put_back_dict(&inv, &xi)?;
                            if !vals.contains(&v) {
                                vals.push(v);
                            }
                        }
                        Some(vals)
                    }
                    None => match self.vsolve_f(&u.eq, symbol, &flags) {
                        Ok(v) => {
                            let mut vals = vec![];
                            for x in v {
                                if !vals.contains(&x) {
                                    vals.push(x);
                                }
                            }
                            Some(vals)
                        }
                        Err(Error::NotImplemented(_)) => None,
                        Err(e) => return Err(e),
                    },
                };
                if rv.as_ref().is_none_or(Vec::is_empty)
                    && self.vanishes(&u.eq)? == Some(true)
                    && self.vanishes(&f_num)? != Some(true)
                {
                    // Every value of the symbol solves it on some branch.
                    return Err(validation::holds_on_region());
                }
                if let Some(rv) = rv {
                    result = Some(rv.into_iter().map(|v| vec![(symbol.clone(), v)]).collect());
                    flags.simplify = Some(flags.simplify.unwrap_or(false));
                }
            }
        }
        if result.is_none() {
            flags.tsolve = false;
            match self.tsolve(&f_num, symbol, &flags) {
                Ok(Some(soln)) => {
                    result = Some(
                        soln.into_iter()
                            .map(|v| vec![(symbol.clone(), v)])
                            .collect(),
                    );
                }
                Ok(None) => {}
                Err(Error::Polynomial(_)) => {}
                Err(e) => return Err(e),
            }
        }
        let Some(result) = result else {
            if never_finite(&f) {
                return Ok(vec![]);
            }
            let mut m = msg;
            if !m.is_empty() {
                m.push('\n');
            } else {
                m = "\n".into();
            }
            return Err(Error::NotImplemented(format!(
                "{}No algorithms are implemented to solve equation {}",
                m,
                crate::display::to_str_checked(&f)?
            )));
        };
        let mut result = remove_duplicate_solutions(result);
        if checkdens {
            // Inverting a reciprocal at zero can produce zoo times a
            // parameter. It is undefined or infinite on every fiber;
            // do not simplify it or substitute it into the equation.
            result.retain(|r| !r.iter().any(|(_, value)| never_finite(value)));
        }
        if flags.simplify_or(true) {
            for d in result.iter_mut() {
                for (_, v) in d.iter_mut() {
                    if let Some(simplified) = candidate_work(CANDIDATE_WORK, || self.simplified(v))?
                    {
                        *v = simplified;
                    }
                }
            }
            result = remove_duplicate_solutions(result);
            flags.simplify = Some(false);
        }
        if checkdens {
            let dens = self.simple_dens(&f, symbols);
            let mut keep = vec![];
            for mut r in result {
                let mut bad = false;
                for d in &dens {
                    if self.solve_reject_denominator(d, &mut r, &flags)? {
                        bad = true;
                        break;
                    }
                }
                if !bad {
                    keep.push(r);
                }
            }
            result = keep;
        }
        if check {
            let numerator = equivalent_numerator.as_ref().unwrap_or(&f_num);
            let mut keep = vec![];
            for mut r in result {
                let checked = |work, r: &mut Sol| {
                    candidate_work(work, || {
                        self.check_candidate(
                            numerator,
                            r,
                            flags.check_opts(),
                            !flags.implicit,
                            &mut None,
                        )
                    })
                };
                let mut verdict = checked(CANDIDATE_WORK, &mut r)?;
                if verdict.is_none() {
                    // Its exact form is too large to prove a zero with.
                    verdict = match solves_by_value(self, numerator, &r)? {
                        Some(zero) => Some(Some(zero)),
                        // The symbol wasn't isolated.
                        None if r.iter().any(|(s, v)| has(v, s)) => None,
                        None => checked(SYMBOLIC_CHECK_WORK, &mut r)?,
                    };
                }
                if verdict.is_none() {
                    // With parameters, values of them decide: the root can
                    // belong to one branch of a radical only.
                    let residual = self.subs_dict(&f_num, &r)?;
                    if !self.free_symbols(&residual).contains(symbol) {
                        verdict = verdict_by_values(self, &residual)?.map(Some);
                    }
                }
                let Some(zero) = verdict else {
                    return Err(not_impl(&f));
                };
                if zero != Some(false) {
                    keep.push(r);
                } else if validation::vanishes_on_region(self, &self.subs_dict(&f_num, &r)?)? {
                    return Err(validation::holds_on_region());
                }
            }
            result = keep;
        }
        Ok(result)
    }
    fn solve_one_multi(&self, f: &Expr, symbols: &[Expr], flags: &SolveFlags) -> Result<Vec<Sol>> {
        let mut nonlin = vec![];
        let mut got_s: Vec<Expr> = vec![];
        let mut result: Vec<Sol> = vec![];
        for s in symbols {
            let (xi, v) = self.solve_linear(f, &self.zero(), std::slice::from_ref(s), &[])?;
            if xi == *s {
                let v = if flags.simplify_or(true) {
                    self.simplified(&v)?
                } else {
                    v
                };
                let vfree = self.free_symbols(&v);
                if got_s.iter().any(|g| vfree.contains(g)) {
                    continue;
                }
                got_s.push(xi.clone());
                result.push(vec![(xi, v)]);
            } else if !xi.is_zero() {
                nonlin.push(s.clone());
            }
        }
        if nonlin.is_empty() {
            return Ok(result);
        }
        for s in &nonlin {
            match self.solve_one(f, std::slice::from_ref(s), flags) {
                Ok(soln) => {
                    for sol in soln {
                        let fs = self.free_symbols(&sol_get(&sol, s));
                        if got_s.iter().any(|g| fs.contains(g)) {
                            continue;
                        }
                        got_s.push(s.clone());
                        result.push(sol);
                    }
                }
                Err(Error::NotImplemented(_)) => continue,
                Err(e) => return Err(e),
            }
        }
        if got_s.is_empty() {
            return Err(not_impl(f));
        }
        Ok(result)
    }
    fn is_zero_raising(&self, e: &Expr) -> Result<Option<bool>> {
        let pending =
            || crate::build::deferred_error_pending() || crate::build::func::eval_error_pending();
        let was_pending = pending();
        let zero = crate::assume::facts(e).zero();
        if !was_pending
            && pending()
            && let Some(error) = crate::build::take_pending_error()
        {
            return Err(error);
        }
        Ok(zero)
    }
    fn solve_piecewise(&self, f: &Expr, symbol: &Expr, flags: &SolveFlags) -> Result<Vec<Sol>> {
        let mut f = f.clone();
        // `any(e.is_zero for e, c in f.args)`: assumption queries, which
        // raise what a numerical sign probe raises (mpmath's fresnelc(nan)).
        let mut any_zero = false;
        for p in f.args().iter() {
            if self.is_zero_raising(&p.args()[0])? == Some(true) {
                any_zero = true;
                break;
            }
        }
        if any_zero {
            f = self.simplified(&f)?;
        }
        let mut result: Vec<Expr> = vec![];
        let mut neg = self.boolean(true);
        let pairs: Vec<(Expr, Expr)> = match f.node() {
            Node::Func(Func::Piecewise, a) => a
                .iter()
                .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
                .collect(),
            // Simplification left no pieces.
            _ if crate::order::sympy_args(&f).is_empty() && f != *symbol => return Ok(vec![]),
            _ => return self.solve_one(&f, std::slice::from_ref(symbol), flags),
        };
        for (expr, cnd) in pairs {
            let cond = self.and_or(true, vec![neg.clone(), cnd])?;
            neg = self.and_or(true, vec![neg, self.not(&cond)?])?;
            if self.is_zero_raising(&expr)? == Some(true) {
                let cs = self.simplified(&cond)?;
                if !crate::set_node::is_false(&cs) {
                    return Err(Error::NotImplemented(crate::error_text::filldedent(
                        &format!(
                            "An expression is already zero when {}. This means that in this *region* the solution is zero but solve can only represent discrete, not interval, solutions. If this is a spurious interval it might be resolved with simplification of the Piecewise conditions.",
                            crate::display::to_str(&cond)
                        ),
                    )));
                }
            }
            let candidates = self.vsolve_f(&expr, symbol, flags)?;
            // A product-nonzero guard generated by rational solving does
            // not need global simplification after substituting a radical.
            // Keep the actual guard, including exceptional parameter fibers:
            // expanding the powers of a cubic radical here can be orders of
            // magnitude larger than both the equation and its solutions.
            let rational_domain_guard = matches!(cond.node(), Node::Compound(Compound::And, parts)
                if parts.iter().all(|p| matches!(p.node(), Node::Compound(Compound::Unequality, a)
                    if a[0].is_zero() || a[1].is_zero())))
                && has(&cond, symbol)
                && self.is_polynomial_in(&self.as_numer_denom(&expr).0, symbol);
            for candidate in candidates {
                if result.contains(&candidate) {
                    continue;
                }
                // A comparison that raises while rebuilding the condition
                // (an AccumBounds against a nonreal side) defers its error;
                // in SymPy it is the TypeError this loop skips.
                let raised = |v: Result<Expr>, pending: bool| -> Result<Expr> {
                    let v = v?;
                    match (!pending).then(crate::build::take_deferred_error).flatten() {
                        Some(e) => Err(e),
                        None => Ok(v),
                    }
                };
                let simplified = (|| -> Result<Expr> {
                    let pending = crate::build::deferred_error_pending();
                    let v = raised(self.subs(&cond, symbol, &candidate), pending)?;
                    if crate::set_node::is_true(&v)
                        || crate::set_node::is_false(&v)
                        || (rational_domain_guard
                            && flags.simplify != Some(true)
                            && has_where(&candidate, |part| {
                                matches!(part.node(), Node::Pow([_, exponent])
                                    if matches!(exponent.as_number(), Some(Number::Rational(_))))
                            }))
                    {
                        return Ok(v);
                    }
                    let opts = crate::build_simplify::SimplifyOpts {
                        ratio: Some(2.0),
                        ..Default::default()
                    };
                    // Source calls the condition's hook with measure=lambda
                    // x: 1. Tied alternatives keep their original ordering.
                    let pending = crate::build::deferred_error_pending();
                    let v = bela_simplify::settings::with_simplify_measure(
                        std::rc::Rc::new(|_| 1.0),
                        || self.simplify(&v, opts),
                    );
                    raised(v, pending)
                })();
                // The source TypeError handler covers both substitution and
                // the simplification hook, not substitution alone.
                let v = match simplified {
                    Ok(v) => v,
                    Err(Error::Type(_) | Error::RelationalTruth(_)) => continue,
                    Err(error) => return Err(error),
                };
                // `v == False` / `v == True`: an Integer 0 / 1 compares
                // equal to the Python bool too
                let int_is = |n: i64| matches!(v.as_number(), Some(Number::Integer(i)) if *i == crate::number::Integer::from(n));
                if crate::set_node::is_false(&v) || int_is(0) {
                    continue;
                }
                if crate::set_node::is_true(&v) || int_is(1) {
                    result.push(candidate);
                } else {
                    let pw = self.func(
                        Func::Piecewise,
                        &[
                            self.expr_cond_pair_new(&candidate, &v)?,
                            self.expr_cond_pair_new(&self.nan(), &self.boolean(true))?,
                        ],
                    )?;
                    if !result.contains(&pw) {
                        result.push(pw);
                    }
                }
            }
        }
        Ok(result
            .into_iter()
            .map(|r| vec![(symbol.clone(), r)])
            .collect())
    }
    fn as_base_q(&self, x: &Expr) -> Result<(Expr, crate::number::Integer)> {
        let one = crate::number::Integer::from(1);
        let (b, e) = self.as_base_exp(x);
        if let Some(n @ (Number::Integer(_) | Number::Rational(_))) = e.as_number() {
            return Ok((b, n.as_fraction().unwrap().1));
        }
        if !matches!(e.node(), Node::Mul(_)) {
            return Ok((x.clone(), one));
        }
        let (c, ee) = self.as_coeff_mul_expr(&e);
        if let Some(n @ (Number::Integer(_) | Number::Rational(_))) = c.as_number()
            && !c.is_one()
        {
            return Ok((self.pow(&b, &ee)?, n.as_fraction().unwrap().1));
        }
        Ok((x.clone(), one))
    }
    #[allow(clippy::type_complexity)]
    fn solve_multi_gens(
        &self,
        f_num: &Expr,
        symbol: &Expr,
        gens: &[Expr],
        flags: &mut SolveFlags,
        equivalent_numerator: &mut Option<Expr>,
    ) -> Result<std::result::Result<Vec<Sol>, String>> {
        let mut bases: Vec<Expr> = vec![];
        let mut all_q1 = true;
        for g in gens {
            let (b, q) = self.as_base_q(g)?;
            if !q.is_one() {
                all_q1 = false;
            }
            if !bases.contains(&b) {
                bases.push(b);
            }
        }
        let mut result: Option<Vec<Sol>> = None;
        if bases.len() > 1 || !all_q1 {
            let funcs: Vec<Expr> = bases
                .iter()
                .filter(|b| matches!(b.node(), Node::Func(..) | Node::Apply(..)))
                .cloned()
                .collect();
            let is_trig = |e: &Expr| matches!(e.node(), Node::Func(g, _) if is_trig_func(*g));
            let trig: Vec<&Expr> = funcs.iter().filter(|e| is_trig(e)).collect();
            let other = funcs.len() - trig.len();
            if other == 0 && trig.len() > 1 {
                let mut newf: Option<Expr> = None;
                if let Node::Add(_) = f_num.node()
                    && f_num.args().len() == 2
                {
                    let mut args = crate::order::sympy_args(f_num);
                    let t: Vec<Vec<Expr>> = args
                        .iter()
                        .map(|i| atoms_where(i, |n| is_trig(n) && funcs.contains(n)))
                        .collect();
                    if t.iter().all(|v| v.len() == 1) {
                        let (mut a, mut b) = (t[0][0].clone(), t[1][0].clone());
                        if is_func(&a, Func::Cos) {
                            std::mem::swap(&mut a, &mut b);
                            args.reverse();
                        }
                        if is_func(&a, Func::Sin)
                            && is_func(&b, Func::Cos)
                            && a.args()[0] == b.args()[0]
                        {
                            let q = self.tr2i(&self.div(&args[0], &args[1])?, false)?;
                            let (nf, d) = self.as_numer_denom(&self.add([q, self.one()])?);
                            newf = if d.as_number().is_some() {
                                Some(nf)
                            } else {
                                None
                            };
                        }
                    }
                }
                let newf = match newf {
                    Some(n) => n,
                    None => {
                        // A product of two harmonics can reduce to a single
                        // harmonic plus a constant. Do that before the
                        // half-angle substitution would raise its degree.
                        let large_power = has_where(f_num, |n| {
                            matches!(n.node(), Node::Pow([base, degree])
                                if is_trig(base) && !matches!(degree.as_number(), Some(Number::Integer(k))
                                    if k.to_i64().is_some_and(|k| k.unsigned_abs() <= 8)))
                        });
                        let reduced = if large_power {
                            None
                        } else {
                            candidate_work(CANDIDATE_WORK, || {
                                self.fu_rule_first("TR8", f_num, true)
                            })?
                        };
                        let reduced = reduced.filter(|sum| sum != f_num);
                        let steps = match &reduced {
                            Some(sum) => harmonic_steps(self, f_num, sum, symbol)?,
                            None => None,
                        };
                        match (reduced, steps) {
                            (Some(sum), Some((step, count))) => {
                                let mut fl = flags.clone();
                                fl.check = false;
                                let roots =
                                    self.solve_one(&sum, std::slice::from_ref(symbol), &fl)?;
                                // Product-to-sum is an identity. Check this
                                // equivalent numerator, leaving the original
                                // equation's denominator checks in place.
                                *equivalent_numerator = Some(sum);
                                return Ok(Ok(over_whole_period(self, roots, &step, count)));
                            }
                            _ => self.rewrite(&self.tr1(f_num)?, Target::Tan)?,
                        }
                    }
                };
                if newf != *f_num {
                    let mut fl = flags.clone();
                    fl.check = false;
                    result = Some(self.solve_one(&newf, std::slice::from_ref(symbol), &fl)?);
                }
            }
            if result.is_none() && !funcs.is_empty() {
                let mut funcs = funcs.clone();
                crate::order::ordered(&mut funcs);
                let f1 = funcs[0].clone();
                let t = self.dummy(Some("t"), &[], None)?;
                let ftry = self.subs(f_num, &f1, &t)?;
                if !has(&ftry, symbol) {
                    let cv_sols = self.solve_one(&ftry, std::slice::from_ref(&t), flags)?;
                    let mut inv = self.vsolve_f(&self.sub(&t, &f1)?, symbol, flags)?;
                    crate::order::ordered(&mut inv);
                    let cv_inv = inv
                        .first()
                        .cloned()
                        .ok_or_else(|| Error::Index("list index out of range".into()))?;
                    let mut r = vec![];
                    for sol in cv_sols {
                        r.push(vec![(symbol.clone(), self.put_back_dict(&cv_inv, &sol)?)]);
                    }
                    result = Some(r);
                }
            }
            return Ok(match result {
                Some(r) => Ok(r),
                None => Err(format!(
                    "multiple generators [{}]",
                    gens.iter()
                        .map(crate::display::to_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            });
        }
        // the same base: exp(x) and exp(-x), ...
        let u = bases.pop().unwrap();
        let t = self.dummy(Some("t"), &[], None)?;
        let inv = self.vsolve_f(&self.sub(&u, &t)?, symbol, flags)?;
        if matches!(u.node(), Node::Pow(_)) || is_func(&u, Func::Exp) {
            let ftry = self.replace_bottom_up(f_num, &mut |n| {
                if matches!(n.node(), Node::Pow(_)) || is_func(n, Func::Exp) {
                    let (b, e) = self.as_base_exp(n);
                    let e = self.expand_mul_deep(&e);
                    return Ok(Some(
                        self.expand_with(&self.pow(&b, &e)?, &power_exp_hints()),
                    ));
                }
                Ok(None)
            })?;
            let ftry = self.subs(&ftry, &u, &t)?;
            if !has(&ftry, symbol) {
                let soln = self.solve_one(&ftry, std::slice::from_ref(&t), flags)?;
                let mut r = vec![];
                for i in &inv {
                    for s in &soln {
                        r.push(vec![(symbol.clone(), self.put_back_dict(i, s)?)]);
                    }
                }
                return Ok(Ok(r));
            }
        }
        Ok(Err(String::new()))
    }
    fn solve_one_gen(
        &self,
        f_num: &Expr,
        symbol: &Expr,
        gen0: &Expr,
        flags: &mut SolveFlags,
    ) -> Result<Option<(Vec<Sol>, bool)>> {
        // `Poly(f_num, gens[0], composite=True)`
        let opts = bela_polytools::options::PolyOpts {
            composite: Some(true),
            ..bela_polytools::options::PolyOpts::with_gens(std::slice::from_ref(gen0))
        };
        let poly = self.poly_new_opts(f_num, &opts)?;
        if flags.tsolve {
            flags.tsolve = false;
            return Ok(None);
        }
        let deg = self.poly_degree(&poly, 0).unwrap_or(0);
        flags.tsolve = true;
        let opts = RootsOpts {
            auto: true,
            cubics: flags.cubics,
            trig: false,
            quartics: flags.quartics,
            quintics: flags.quintics,
        };
        let raw = self.roots_poly(&poly, opts, true)?;
        let merged = self.roots_merge(raw);
        let total: usize = merged.iter().map(|(_, m)| *m).sum();
        let mut soln: Vec<Expr> = merged.into_iter().map(|(r, _)| r).collect();
        if (total as i64) < deg {
            let mut all = self.rootof_all_roots(&poly, true);
            if matches!(all, Err(Error::NotImplemented(_))) {
                // Coefficients like sqrt(2) need their field.
                let opts = bela_polytools::options::PolyOpts {
                    extension: true,
                    ..bela_polytools::options::PolyOpts::with_gens(std::slice::from_ref(gen0))
                };
                let poly = self.poly_new_opts(f_num, &opts)?;
                if matches!(poly.dom, bela_polys::domain::Dom::Alg(_)) {
                    all = self.rootof_all_roots(&poly, true);
                }
            }
            match all {
                Ok(all) => soln = all,
                Err(Error::NotImplemented(_)) if flags.incomplete => {
                    if soln.is_empty() {
                        return Err(Error::NotImplemented(ROOTS_NOT_FOUND.into()));
                    }
                }
                Err(Error::NotImplemented(_)) => {
                    return Err(Error::NotImplemented(
                    "Neither high-order multivariate polynomials nor sorting of EX-domain polynomials is supported. If you want to see any results, pass keyword incomplete=True to solve; to see numerical values of roots for univariate expressions, use nroots."
                        .into(),
                ));
                }
                Err(e) => return Err(e),
            }
        }
        let mut check = true;
        let u = poly.gens[0].clone();
        let soln = if u != *symbol {
            let t = self.dummy(Some("t"), &[], None)?;
            match self.vsolve_f(&self.sub(&u, &t)?, symbol, flags) {
                Ok(inv) => {
                    let mut out = vec![];
                    for i in &inv {
                        for s in &soln {
                            let v = self.put_back(i, &t, s)?;
                            if !out.contains(&v) {
                                out.push(v);
                            }
                        }
                    }
                    Some(out)
                }
                Err(Error::NotImplemented(_)) => None,
                Err(e) => return Err(e),
            }
        } else {
            check = false;
            soln.dedup();
            Some(soln)
        };
        let Some(soln) = soln else {
            return Ok(None);
        };
        if soln.len() > 2 {
            flags.simplify = Some(flags.simplify.unwrap_or(false));
        }
        Ok(Some((
            soln.into_iter()
                .map(|v| vec![(symbol.clone(), v)])
                .collect(),
            check,
        )))
    }
}

#[cfg(test)]
mod tests;

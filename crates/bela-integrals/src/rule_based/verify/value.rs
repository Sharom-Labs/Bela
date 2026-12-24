//! The value of an expression at one of the points of the check.
#[allow(unused_imports)]
use crate::prelude::*;
use num_complex::Complex64;

use super::super::doubles::{Value, within};
use crate::expr::{Context, Expr};
use crate::hash::ExprMap;
use crate::number::Number;

/// Largest value `evalf` may leave unevaluated at a point.
const UNEVALUATED_NODES: usize = 64;
/// The precision in bits past which a value is given up.
const PRECISION: i64 = 256;
/// The relative error a value in double precision may have: clearly less than
/// the difference that the check takes for rounding.
pub(super) const ACCEPTED: f64 = 1e-9;
/// How much more error the special functions in a value may add. Together it
/// is half of the difference taken for rounding.
const ADDED: f64 = 4.0;
/// The relative error of a value by `evalf`, which has 15 digits.
const DIGITS: f64 = 1e-14;
/// The step to find how much a value depends on the special functions in it.
const STEP: f64 = 1e-5;
/// The relative difference of two values that are the same.
const SAME: f64 = 1e-9;
/// The work `evalf` may do for one value.
const VALUE: u64 = 250_000;

/// The values of the subexpressions `evalf` was asked for, at one point or
/// with only some of the symbols, and how often it may still be asked.
pub(super) struct Evaluated {
    /// Each value, and whether it is missing because it took too much work.
    known: ExprMap<(Option<Complex64>, bool)>,
    left: usize,
    /// The work `evalf` may still do.
    work: u64,
    /// Never use double precision.
    pub(super) exactly: bool,
    /// Never use `evalf`: a value that needs it counts as expensive.
    pub(super) cheaply: bool,
    /// The relative error that the arithmetic may add in double precision;
    /// the special functions may add [`ADDED`] times that.
    pub(super) accepted: f64,
    /// Whether an expression with special functions took too much work as a
    /// whole. It would at the other points too.
    hopeless: bool,
    /// Whether a value was given up for its work since this was last reset.
    pub(super) expensive: bool,
}

impl Evaluated {
    pub(super) fn new(evaluations: usize, work: u64) -> Self {
        Evaluated {
            known: ExprMap::default(),
            left: evaluations,
            work,
            exactly: false,
            cheaply: false,
            accepted: ACCEPTED,
            hopeless: false,
            expensive: false,
        }
    }
}

/// The value of `e` with its symbols replaced, `None` unless finite. Double
/// precision with a bound on the error decides nearly every value; `evalf`
/// has the functions it doesn't know and the values it leaves open.
pub(super) fn value(
    c: &Context,
    e: &Expr,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> Option<Complex64> {
    let accepted = evaluated.accepted;
    let by_evalf = |evaluated: &mut Evaluated, e: &Expr| -> Option<Complex64> {
        if evaluated.cheaply {
            evaluated.expensive = true;
            return None;
        }
        // Exact powers of the numbers can be the slowest part.
        let limit = VALUE.min(evaluated.work);
        let (replaced, used) =
            bela_par::work::limited(limit, || crate::subs::xreplace(std::slice::from_ref(e), at));
        evaluated.work -= used.unwrap_or(limit);
        if used.is_none() {
            evaluated.expensive = true;
            return None;
        }
        let e = replaced.ok()?.pop()?;
        if let Some(n) = e.as_number() {
            return Some(Complex64::new(n.to_f64(), 0.0)).filter(|z| z.re.is_finite());
        }
        if let Some((z, expensive)) = evaluated.known.get(&e) {
            evaluated.expensive |= expensive;
            return *z;
        }
        evaluated.left = evaluated.left.checked_sub(1)?;
        let limit = VALUE.min(evaluated.work);
        if limit == 0 {
            evaluated.expensive = true;
            return None;
        }
        let (found, used) = bela_par::work::limited(limit, || {
            crate::build::evalf::with_precision_ceiling(PRECISION, || {
                crate::numeric::complex_value_evalf_bounded(c, &e, UNEVALUATED_NODES)
            })
        });
        evaluated.work -= used.unwrap_or(limit);
        let failed = crate::build::take_pending_error().is_some() || used.is_none();
        let (z, capped) = found;
        let z = z.filter(|z| !capped && !failed && z.re.is_finite() && z.im.is_finite());
        evaluated.expensive |= used.is_none();
        evaluated.known.insert(e, (z, used.is_none()));
        z
    };
    if evaluated.exactly {
        return by_evalf(evaluated, e);
    }
    let mut values: Vec<(Expr, Expr)> = at.iter().map(|(s, v)| (s.clone(), v.clone())).collect();
    let functions = super::super::doubles::functions(e);
    if functions.is_empty() {
        return double_or_evalf(accepted, e, &values, &mut |e| by_evalf(evaluated, e));
    }
    // Each special function by itself, and then the rest around them.
    let symbols = values.len();
    let mut placeholders: ExprMap<Expr> = ExprMap::default();
    let mut there: Vec<(Expr, Expr, Option<Value>)> = vec![];
    for h in functions {
        let placeholder = c.dummy(Some("h"), &[], None).ok()?;
        placeholders.insert(h.clone(), placeholder.clone());
        let z = super::super::doubles::value(&h, &values[..symbols]);
        there.push((h, placeholder, z));
    }
    let around = crate::subs::xreplace(std::slice::from_ref(e), &placeholders)
        .ok()?
        .pop()?;
    let mut put = |zs: &[Complex64], by_evalf: &mut dyn FnMut(&Expr) -> Option<Complex64>| {
        values.truncate(symbols);
        for ((_, placeholder, _), z) in there.iter().zip(zs) {
            let z = c.add_(vec![
                c.number(Number::float(z.re)?),
                c.mul_(vec![c.number(Number::float(z.im)?), c.imaginary_unit()]),
            ]);
            values.push((placeholder.clone(), z));
        }
        within(&around, &values, by_evalf, accepted)
    };
    if there.iter().any(|(.., z)| z.is_none()) {
        // The factor of such a function is often constant between two jumps.
        // Its derivative vanishes, and whatever the function is, the result is
        // the same.
        let [one, other] = [1.0, 2.0].map(|set: f64| {
            // No relation with simple coefficients holds between them, and
            // none for the differences of the two sets.
            let any = |k: usize| {
                let k = k as f64 + 1.0;
                Complex64::new((set * 5.1 + k * k * 1.7).sin(), (set * 2.3 - k * 0.9).cos())
            };
            let all = there.iter().enumerate();
            let zs: Vec<_> = all
                .map(|(k, (.., z))| z.map_or_else(|| any(k), |v| v.z))
                .collect();
            put(&zs, &mut |_| None)
        });
        if let (Some(one), Some(other)) = (one, other)
            && (one - other).norm() <= SAME * one.norm()
        {
            return Some(one);
        }
    }
    let zs: Option<Vec<_>> = there
        .iter()
        .map(|(h, _, v)| {
            v.or_else(|| {
                let z = by_evalf(evaluated, h)?;
                let error = DIGITS * z.norm();
                Some(Value { z, error })
            })
        })
        .collect();
    let there = zs?;
    let zs: Vec<Complex64> = there.iter().map(|v| v.z).collect();
    let found = put(&zs, &mut |e| by_evalf(evaluated, e)).filter(|found| {
        // The errors of the special functions, as far as they reach the value.
        let error: f64 = (0..zs.len())
            .map(|k| {
                let mut moved = zs.clone();
                moved[k] *= 1.0 + STEP;
                let step = STEP * zs[k].norm();
                put(&moved, &mut |e| by_evalf(evaluated, e)).map_or(f64::INFINITY, |z| {
                    (z - found).norm() / step * there[k].error
                })
            })
            .sum();
        error <= ADDED * accepted * found.norm()
    });
    if found.is_some() || evaluated.hopeless {
        evaluated.expensive |= found.is_none();
        return found;
    }
    let before = std::mem::take(&mut evaluated.expensive);
    let found = by_evalf(evaluated, e);
    evaluated.hopeless = evaluated.expensive && !evaluated.cheaply;
    evaluated.expensive |= before;
    found
}

/// Whether the value of `e` exists: that of a special function away from its
/// singular points does, however long it takes to find.
pub(super) fn has_value(
    c: &Context,
    e: &Expr,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
) -> bool {
    let mut values: Vec<(Expr, Expr)> = at.iter().map(|(s, v)| (s.clone(), v.clone())).collect();
    let symbols = values.len();
    let mut placeholders: ExprMap<Expr> = ExprMap::default();
    for h in super::super::doubles::functions(e) {
        if !super::super::doubles::exists(&h, &values[..symbols]) {
            return value(c, e, at, evaluated).is_some();
        }
        let Ok(placeholder) = c.dummy(Some("h"), &[], None) else {
            return false;
        };
        values.push((placeholder.clone(), c.rat(83.into(), 100.into())));
        placeholders.insert(h, placeholder);
    }
    let around = crate::subs::xreplace(std::slice::from_ref(e), &placeholders);
    let Some(around) = around.ok().and_then(|mut e| e.pop()) else {
        return false;
    };
    crate::meijer::probe_float::value_at(&around, &values, &mut |_| None).is_some()
        || value(c, e, at, evaluated).is_some()
}

fn double_or_evalf(
    accepted: f64,
    e: &Expr,
    values: &[(Expr, Expr)],
    by_evalf: &mut dyn FnMut(&Expr) -> Option<Complex64>,
) -> Option<Complex64> {
    within(e, values, by_evalf, accepted).or_else(|| by_evalf(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a value in double precision for `polylog(1, ..)`, the value of
    /// the sum isn't made up from numbers whose difference stays the same.
    #[test]
    fn unknown_functions_count_unless_their_factor_is_zero() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let at = ExprMap::default();
        let mut cheap = Evaluated::new(0, 0);
        cheap.cheaply = true;
        let mut value_of = |s: &str| {
            let e = bela_parsing::sympy::parse_expr(&c, s).unwrap();
            value(&c, &e, &at, &mut cheap)
        };
        let [f, g, h] = ["1/3", "1/5", "1/7"].map(|z| format!("polylog(1, {z})"));
        for e in [
            format!("{f} - {g} + 1"),
            format!("{f} - 2*{g} + {h}"),
            format!("{f} + {g} + 1"),
            format!("{f}*{g}"),
        ] {
            assert_eq!(value_of(&e), None, "{e}");
        }
        let zero = "(sqrt(6) - sqrt(2)*sqrt(3) + sin(1)**2 + cos(1)**2 - 1)";
        let one = value_of(&format!("{f}*{zero} + 1")).unwrap();
        assert!((one - 1.0).norm() < 1e-9);
    }

    /// The exact value of this power has the prime test of a power of 32,771
    /// with 20,000 bits, far beyond the limit.
    #[test]
    fn exact_powers_stop_at_the_limit() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let x = c.symbol("x");
        let e = bela_parsing::sympy::parse_expr(&c, "x**(1401/2003)").unwrap();
        let mut at = ExprMap::default();
        at.insert(x, c.int(4 * 32_771));
        let mut evaluated = Evaluated::new(10, 1_000_000);
        evaluated.exactly = true;
        assert_eq!(value(&c, &e, &at, &mut evaluated), None);
        assert!(evaluated.expensive);
        evaluated.exactly = false;
        let z = value(&c, &e, &at, &mut evaluated).unwrap();
        assert!((z.re - 131_084f64.powf(1401.0 / 2003.0)).abs() < 1e-8);
    }
}

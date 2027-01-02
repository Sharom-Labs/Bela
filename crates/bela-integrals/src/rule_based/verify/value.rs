//! The value of an expression at one of the points of the check.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_ball_eval::ComplexBall;
use num_complex::Complex64;
use std::rc::Rc;

use super::super::doubles::{Value, within, within_with};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;

mod apart;

/// Largest value `evalf` may leave unevaluated at a point.
const UNEVALUATED_NODES: usize = 64;
/// The precision in bits past which a value is given up.
pub(super) const PRECISION: i64 = 256;
/// The same where that leaves an answer open: a product of complex numbers
/// with one small part takes several times the usual precision.
pub(super) const HIGHER_PRECISION: i64 = 1024;
/// The relative error a value in double precision may have: clearly less than
/// the difference that the check takes for rounding.
pub(super) const ACCEPTED: f64 = 1e-9;
/// How much more error the special functions in a value may add. Together it
/// is half of the difference taken for rounding.
const ADDED: f64 = 4.0;
/// The relative error of a value by `evalf`. One with fewer digits, such as
/// a number that `evalf` knows no digit of, doesn't count as a value.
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
    known: ExprMap<Result<Option<Complex64>, Unknown>>,
    /// The special functions found by themselves.
    functions: apart::Functions,
    /// The expressions with their special functions apart.
    split: ExprMap<Option<Rc<Split>>>,
    left: usize,
    /// The work `evalf` may still do.
    work: u64,
    /// The precision past which a value is given up, and whether one was.
    precision: i64,
    pub(super) imprecise: bool,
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
    pub(super) fn new(evaluations: usize, work: u64, precision: i64) -> Self {
        Evaluated {
            known: ExprMap::default(),
            functions: ExprMap::default(),
            split: ExprMap::default(),
            left: evaluations,
            work,
            precision,
            imprecise: false,
            exactly: false,
            cheaply: false,
            accepted: ACCEPTED,
            hopeless: false,
            expensive: false,
        }
    }
}

/// An expression with its special functions apart.
struct Split {
    /// The expression with a symbol for each of them.
    around: Expr,
    functions: Vec<(Expr, Expr)>,
}

impl Split {
    fn new(c: &Context, e: &Expr) -> Option<Rc<Split>> {
        let mut functions = vec![];
        for h in super::super::doubles::functions(e) {
            functions.push((h, c.dummy(Some("h"), &[], None).ok()?));
        }
        let around = if functions.is_empty() {
            e.clone()
        } else {
            let placeholders: ExprMap<Expr> = functions.iter().cloned().collect();
            crate::subs::xreplace(std::slice::from_ref(e), &placeholders)
                .ok()?
                .pop()?
        };
        Some(Rc::new(Split { around, functions }))
    }
}

impl Evaluated {
    /// The same for every point.
    fn split(&mut self, c: &Context, e: &Expr) -> Option<Rc<Split>> {
        if let Some(known) = self.split.get(e) {
            return known.clone();
        }
        let split = Split::new(c, e);
        self.split.insert(e.clone(), split.clone());
        split
    }
    /// Whether nothing is left for a further value.
    pub(super) fn used_up(&self) -> bool {
        self.work == 0 || self.left == 0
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
        enclosed_or_evalf(evaluated, e, at, |evaluated, limit| {
            by_evalf_within(c, e, at, evaluated, limit)
        })
    };
    if evaluated.exactly {
        return by_evalf(evaluated, e);
    }
    let values: Vec<(Expr, Expr)> = at.iter().map(|(s, v)| (s.clone(), v.clone())).collect();
    let split = evaluated.split(c, e)?;
    let Split { around, functions } = &*split;
    if functions.is_empty() {
        return within(e, &values, &mut |e| by_evalf(evaluated, e), accepted)
            .or_else(|| by_evalf(evaluated, e));
    }
    // Each special function by itself, and then the rest around them.
    let there: Vec<Option<Value>> = functions
        .iter()
        .map(|(h, _)| super::super::doubles::value(h, &values))
        .collect();
    let all_at = |zs: &[Value]| -> Vec<(Expr, Complex64, f64)> {
        let placeholders = functions.iter().map(|(_, p)| p.clone());
        let values = placeholders.zip(zs);
        values.map(|(p, v)| (p, v.z, v.error)).collect()
    };
    let put = |zs: &[Complex64], by_evalf: &mut dyn FnMut(&Expr) -> Option<Complex64>| {
        let exact: Vec<Value> = zs.iter().map(|z| Value { z: *z, error: 0.0 }).collect();
        within_with(around, &values, &all_at(&exact), by_evalf, accepted)
    };
    if there.iter().any(Option::is_none) {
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
                .map(|(k, z)| z.map_or_else(|| any(k), |v| v.z))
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
        .zip(functions)
        .map(|(v, (h, _))| {
            v.or_else(|| {
                let z = by_evalf(evaluated, h)?;
                let error = DIGITS * z.norm();
                Some(Value { z, error })
            })
        })
        .collect();
    let errors = zs?;
    // Nearly always the errors are small enough to be counted in any way.
    let known = all_at(&errors);
    let found = within_with(
        around,
        &values,
        &known,
        &mut |e| by_evalf(evaluated, e),
        accepted,
    );
    if found.is_some() {
        return found;
    }
    let zs: Vec<Complex64> = errors.iter().map(|v| v.z).collect();
    let found = put(&zs, &mut |e| by_evalf(evaluated, e)).filter(|found| {
        // The errors of the special functions, as far as they reach the value.
        let error: f64 = (0..zs.len())
            .map(|k| {
                let mut moved = zs.clone();
                moved[k] *= 1.0 + STEP;
                let step = STEP * zs[k].norm();
                put(&moved, &mut |e| by_evalf(evaluated, e)).map_or(f64::INFINITY, |z| {
                    (z - found).norm() / step * errors[k].error
                })
            })
            .sum();
        error <= ADDED * accepted * found.norm()
    });
    if found.is_some() {
        return found;
    }
    let apart = |evaluated: &mut Evaluated| {
        let before = std::mem::take(&mut evaluated.expensive);
        let found = apart::value(c, around, functions, at, evaluated);
        evaluated.expensive |= before;
        found
    };
    // One function takes less as a part of the whole.
    let alone = functions.len() == 1;
    if !alone && !evaluated.cheaply {
        let found = apart(evaluated);
        if found.is_some() {
            return found;
        }
    }
    if evaluated.hopeless {
        evaluated.expensive = true;
        return None;
    }
    let before = std::mem::take(&mut evaluated.expensive);
    let found = by_evalf(evaluated, e);
    evaluated.hopeless = evaluated.expensive && !evaluated.cheaply;
    evaluated.expensive |= before;
    if found.is_none() && alone && !evaluated.cheaply && !evaluated.hopeless {
        return apart(evaluated);
    }
    found
}

/// Why `evalf` can't tell a value, or that there is none.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Unknown {
    /// It would do more work than it may.
    Expensive,
    /// It knows too few digits.
    Imprecise,
}

/// The value of `e` by an enclosure, which has no trouble with terms that
/// cancel and takes less than `evalf` for most expressions, or else by `evalf`.
fn enclosed_or_evalf(
    evaluated: &mut Evaluated,
    e: &Expr,
    at: &ExprMap<Expr>,
    by_evalf: impl FnOnce(&mut Evaluated, u64) -> Result<Option<Complex64>, Unknown>,
) -> Option<Complex64> {
    if is_elementary(e)
        && let Some(z) = enclosed(e, at, &[], DIGITS)
    {
        return Some(z);
    }
    let found = by_evalf(evaluated, VALUE);
    evaluated.expensive |= found == Err(Unknown::Expensive);
    found.ok().flatten()
}

/// The value of `e` by `evalf` with no more work than `limit`.
fn by_evalf_within(
    c: &Context,
    e: &Expr,
    at: &ExprMap<Expr>,
    evaluated: &mut Evaluated,
    limit: u64,
) -> Result<Option<Complex64>, Unknown> {
    // Exact powers of the numbers can be the slowest part.
    let most = limit.min(evaluated.work);
    let replaced = bela_par::work::limited(most, || {
        let e = super::super::doubles::root_sum::at_roots(e, at)?;
        let e = crate::subs::xreplace(std::slice::from_ref(&e), at)
            .ok()?
            .pop()?;
        Some(without_false_cases(c, e))
    });
    evaluated.work -= replaced.as_ref().map_or(most, |(_, used)| *used);
    let Some((replaced, _)) = replaced else {
        return Err(Unknown::Expensive);
    };
    let Some(e) = replaced else {
        return Ok(None);
    };
    if let Some(n) = e.as_number() {
        return Ok(Some(Complex64::new(n.to_f64(), 0.0)).filter(|z| z.re.is_finite()));
    }
    if let Some(known) = evaluated.known.get(&e) {
        return *known;
    }
    if evaluated.left == 0 {
        return Ok(None);
    }
    let most = limit.min(evaluated.work);
    if most == 0 {
        return Err(Unknown::Expensive);
    }
    let precision = evaluated.precision;
    let digits = if precision > PRECISION { 30 } else { 15 };
    let mut imprecise = false;
    let found = bela_par::work::limited(most, || {
        let (z, capped) =
            crate::build::evalf::with_precision_ceiling(precision, || accurate(c, &e, digits));
        imprecise = capped || z == Err(Unknown::Imprecise);
        z
    });
    evaluated.work -= found.as_ref().map_or(most, |(_, used)| *used);
    let failed = crate::build::take_pending_error().is_some();
    evaluated.left -= 1;
    evaluated.imprecise |= imprecise;
    let z = match found {
        None => Err(Unknown::Expensive),
        Some(_) if imprecise => Err(Unknown::Imprecise),
        Some(_) if failed => Ok(None),
        Some((z, _)) => z,
    };
    evaluated.known.insert(e, z);
    z
}

/// `e` without the equations between numbers whose values clearly differ: `a`
/// and `-I*b` stay an equation where both have an imaginary part, and then the
/// `Piecewise` with that case has no value.
fn without_false_cases(c: &Context, e: Expr) -> Expr {
    let mut decided: ExprMap<Expr> = ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(&e)) {
        let result = match n.node() {
            Node::Compound(Compound::Equality, _) => c.special(Special::False),
            Node::Compound(Compound::Unequality, _) => c.special(Special::True),
            _ => continue,
        };
        let sides: Vec<_> = n
            .args()
            .iter()
            .filter_map(|side| within(side, &[], &mut |_| None, ACCEPTED))
            .collect();
        if let [a, b] = sides[..]
            && (a - b).norm() > 1e-6 * (a.norm() + b.norm())
        {
            decided.insert(n, result);
        }
    }
    if decided.is_empty() {
        return e;
    }
    c.xreplace_one(&e, &decided)
}

/// The precision in bits of [`enclosed`].
const ENCLOSED: u32 = 160;

/// Whether [`enclosed`] knows all functions in `e`.
fn is_elementary(e: &Expr) -> bool {
    let elementary = |n: &Expr| match n.node() {
        Node::Func(f, _) => super::super::elementary(*f),
        Node::Compound(..) => false,
        _ => true,
    };
    !super::super::super::has_node(e, |n| !elementary(n))
}

/// The value of an elementary `e` by an enclosure, which has no trouble with
/// parts that cancel; `None` where that is wider than `accepted` next to the
/// value, meets a pole or a branch cut, or has no end. A power on the negative
/// axis has its principal value. The symbols of `known` have values that are
/// enclosures themselves.
fn enclosed(
    e: &Expr,
    at: &ExprMap<Expr>,
    known: &[(Expr, ComplexBall)],
    accepted: f64,
) -> Option<Complex64> {
    let point: Option<Vec<_>> = at
        .iter()
        .map(|(s, v)| {
            let v = bela_ball_eval::evaluate_complex_at(v, &[], ENCLOSED);
            Some((s.clone(), v.ok()?))
        })
        .collect();
    let mut point = point?;
    point.extend(known.iter().cloned());
    let z = bela_ball_eval::evaluate_principal_at(e, &point, ENCLOSED).ok()?;
    let value = Complex64::new(z.re.midpoint().round_f64(), z.im.midpoint().round_f64());
    let error = z.re.radius().round_f64().max(z.im.radius().round_f64());
    (value.re.is_finite() && value.im.is_finite() && error <= accepted * value.norm())
        .then_some(value)
}

/// The finite value of `e` by `evalf`, `None` where it finds no number.
fn accurate(c: &Context, e: &Expr, digits: usize) -> Result<Option<Complex64>, Unknown> {
    let Ok(v) = c.evalf(
        e,
        digits as _,
        &crate::build::evalf::EvalfOptions::default(),
    ) else {
        return Ok(None);
    };
    if crate::traverse::post_order(std::slice::from_ref(&v)).len() > UNEVALUATED_NODES {
        return Ok(None);
    }
    let Some((re, im)) = c.as_real_imag(&v, true, None) else {
        return Ok(None);
    };
    let (Some(re), Some(im)) = (re.as_number(), im.as_number()) else {
        return Ok(None);
    };
    let z = Complex64::new(re.to_f64(), im.to_f64());
    if !z.re.is_finite() || !z.im.is_finite() {
        return Ok(None);
    }
    if error_of(re, z.re).max(error_of(im, z.im)) <= DIGITS * z.norm() {
        Ok(Some(z))
    } else {
        Err(Unknown::Imprecise)
    }
}

/// The error of `n`, which is about `x`: an exact number has none, a Float half
/// of its last bit.
fn error_of(n: &Number, x: f64) -> f64 {
    match n {
        Number::Float(n) => x.abs() * 0.5f64.powi(n.prec().clamp(0, 1000) as i32),
        _ => 0.0,
    }
}

/// The relative error of a value that is only asked to be finite: beside a pole
/// of a factor few digits are left.
const FINITE: f64 = 1e-4;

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
    crate::meijer::probe_float::value_within(&around, &values, &mut |_| None, FINITE).is_some()
        || value(c, e, at, evaluated).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enclosed_values_are_those_of_evalf_or_none() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let mut at = ExprMap::default();
        at.insert(parse("x"), parse("-3/7 + 2*I/5"));
        let close = "exp(x) - exp(x + 1/10**30)"; // Most digits cancel.
        let on_the_axis = "(-8/5)**(1/4)*exp(x)";
        for e in [
            "exp(x)*log(x) + x**(1/3)",
            "atan(x)/sqrt(1 - x**2)",
            "log(-2) + exp(x)",
            on_the_axis,
            close,
        ] {
            let e = parse(e);
            let there = crate::subs::xreplace(std::slice::from_ref(&e), &at).unwrap();
            let expected = accurate(&c, &there[0], 15).unwrap().unwrap();
            let found = enclosed(&e, &at, &[], DIGITS).unwrap();
            assert!((found - expected).norm() <= 1e-13 * expected.norm(), "{e}");
        }
        let [pole, zero, special] = [
            "1/(exp(x)*exp(1) - exp(x + 1))",
            "sin(x)**2 + cos(x)**2 - 1",
            "gamma(x)",
        ]
        .map(parse);
        assert_eq!(enclosed(&pole, &at, &[], DIGITS), None);
        assert_eq!(enclosed(&zero, &at, &[], DIGITS), None);
        assert!(is_elementary(&zero) && !is_elementary(&special));
    }

    /// On their branch cuts the functions have the values that `evalf` gives.
    #[test]
    fn enclosed_values_on_cuts_are_those_of_evalf() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let x = parse("x");
        let functions = "log atanh acoth atan acot asin acos asinh acosh asec acsc arg";
        for f in functions.split(' ') {
            for z in ["7/3", "-7/3", "3/7", "-3/7"] {
                for unit in ["1", "I"] {
                    // Not one number, so that nothing is evaluated by form.
                    let e = parse(&format!("{f}(x + exp(1)*{unit}) + 1/9"));
                    let at = std::iter::once((x.clone(), parse(&format!("{z}*{unit}"))));
                    let at: ExprMap<Expr> = at.collect();
                    let there = crate::subs::xreplace(std::slice::from_ref(&e), &at).unwrap();
                    let expected = accurate(&c, &there[0], 15).unwrap().unwrap();
                    let found = enclosed(&e, &at, &[], DIGITS).unwrap();
                    assert!(
                        (found - expected).norm() <= 1e-13 * expected.norm(),
                        "{e} {z}"
                    );
                }
            }
        }
    }

    /// Without a value in double precision for `polylog(1/2, ..)`, the value of
    /// the sum isn't made up from numbers whose difference stays the same.
    #[test]
    fn unknown_functions_count_unless_their_factor_is_zero() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let at = ExprMap::default();
        let mut cheap = Evaluated::new(0, 0, PRECISION);
        cheap.cheaply = true;
        let mut value_of = |s: &str| {
            let e = bela_parsing::sympy::parse_expr(&c, s).unwrap();
            value(&c, &e, &at, &mut cheap)
        };
        let [f, g, h] = ["1/3", "1/5", "1/7"].map(|z| format!("polylog(1/2, {z})"));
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

    /// Together the functions take more work than one value may, and so many
    /// digits cancel that a double decides nothing.
    #[test]
    fn functions_that_cancel_are_found_one_by_one() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        // The three-term relation of polylogarithms at z, -z and z**2.
        let relation = "polylog(3, x) + polylog(3, -x) - polylog(3, x**2)/4";
        let e = parse(&format!("10**9*({relation}) + polylog(2, x)"));
        let mut at = ExprMap::default();
        at.insert(c.symbol("x"), parse("1/2"));
        let mut evaluated = Evaluated::new(0, 10_000_000, PRECISION);
        let z = value(&c, &e, &at, &mut evaluated).unwrap();
        let wanted = std::f64::consts::PI.powi(2) / 12.0 - 2f64.ln().powi(2) / 2.0;
        assert!((z.re - wanted).abs() < 1e-12 && z.im == 0.0, "{z}");
        // Past the digits of the functions there is no value.
        let e = parse(&format!("10**30*({relation}) + polylog(2, x)"));
        assert_eq!(value(&c, &e, &at, &mut evaluated), None);
    }

    /// The rational number agrees with the function in 100 digits, more than
    /// the lower precision has. No precision tells the other value: its
    /// argument is real, but not provably, and on the cut.
    #[test]
    fn a_number_without_known_digits_is_no_value() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let value_with = |e: &str, precision| {
            let e = bela_parsing::sympy::parse_expr(&c, e).unwrap();
            let mut evaluated = Evaluated::new(10, 10_000_000, precision);
            evaluated.exactly = true;
            let z = value(&c, &e, &ExprMap::default(), &mut evaluated);
            (z, evaluated.imprecise)
        };
        let digits = "36621322997706348761674629766426276380206341558967\
                      82205109153133448785067521492485652493476090744826";
        let near = format!("10**110*(polylog(2, 1/3) - {digits}/10**100)");
        assert_eq!(value_with(&near, PRECISION), (None, true));
        let (z, imprecise) = value_with(&near, HIGHER_PRECISION);
        assert!(!imprecise && (z.unwrap() / 9_659_874_106.0 - 1.0).norm() < 1e-9);
        let on_cut = "polylog(2, -I*exp(I*asin(pi)))";
        assert_eq!(value_with(on_cut, PRECISION), (None, true));
        assert_eq!(value_with(on_cut, HIGHER_PRECISION), (None, true));
    }

    /// The exact value of this power has a root of a number with 24,000 bits,
    /// which takes more than a small limit, but not more than a large one. Too
    /// many digits cancel for an enclosure.
    #[test]
    fn exact_powers_stop_at_the_limit() {
        let c = Context::new();
        crate::test_support::install_subsystems();
        let (x, power) = (c.symbol("x"), "1401/2003");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let digits = "37972950490953974254915589586095277972631984";
        let e = parse(&format!("x**({power}) - {digits}/10**40"));
        let mut at = ExprMap::default();
        at.insert(x, c.int(4 * 32_771));
        let mut evaluated = Evaluated::new(10, 1_000, PRECISION);
        evaluated.exactly = true;
        assert_eq!(value(&c, &e, &at, &mut evaluated), None);
        assert!(evaluated.expensive);
        let mut enough = Evaluated::new(10, 1_000_000, HIGHER_PRECISION);
        enough.exactly = true;
        let exact = value(&c, &e, &at, &mut enough).unwrap();
        assert!((exact.re / 0.636175174479e-40 - 1.0).abs() < 1e-8);
        evaluated.exactly = false;
        let z = value(&c, &parse(&format!("x**({power})")), &at, &mut evaluated).unwrap();
        assert!((z.re - 131_084f64.powf(1401.0 / 2003.0)).abs() < 1e-8);
    }
}

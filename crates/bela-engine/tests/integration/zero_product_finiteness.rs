//! `0*t` is nan when a factor is known infinite (SymPy's `Mul.flatten`).
//! Construction skips that query for a factor whose `never_infinite` bit is
//! set, so the bit must never be set where the full query answers False.

use proptest::prelude::*;
use proptest::test_runner::RngSeed;
use bela_core::assume::{Fact, facts};
use bela_core::display::srepr;
use bela_core::traverse::post_order;
use bela_core::{Context, Expr, Func, Special};

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

/// Assumption sets for the symbols, from none to ones that allow infinity.
const ASSUMPTIONS: &[&[(Fact, bool)]] = &[
    &[],
    &[(Fact::Real, true)],
    &[(Fact::Positive, true)],
    &[(Fact::Integer, true)],
    &[(Fact::Zero, true)],
    &[(Fact::Nonzero, true)],
    &[(Fact::Finite, true)],
    &[(Fact::Imaginary, true)],
    &[(Fact::Nonnegative, true)],
    &[(Fact::ExtendedReal, true)],
    &[(Fact::ExtendedPositive, true)],
    &[(Fact::ExtendedNegative, true)],
    &[(Fact::Infinite, true)],
    &[(Fact::Finite, false)],
    &[(Fact::Zero, false)],
    &[(Fact::Real, false)],
];

const SPECIALS: [Special; 11] = [
    Special::Infinity,
    Special::NegativeInfinity,
    Special::ComplexInfinity,
    Special::NaN,
    Special::ImaginaryUnit,
    Special::Pi,
    Special::E,
    Special::EulerGamma,
    Special::Catalan,
    Special::GoldenRatio,
    Special::TribonacciConstant,
];

const FUNCS: [Func; 11] = [
    Func::Sin,
    Func::Cos,
    Func::Exp,
    Func::Sinh,
    Func::Cosh,
    Func::Log,
    Func::Tan,
    Func::Cot,
    Func::Abs,
    Func::Atan,
    Func::Sec,
];

#[derive(Clone, Debug)]
enum Recipe {
    Symbol(usize, usize),
    Int(i64),
    Rat(i64, i64),
    Float(i64),
    Special(usize),
    /// The bool is `evaluate`.
    Add(Vec<Recipe>, bool),
    Mul(Vec<Recipe>, bool),
    Pow(Box<Recipe>, Box<Recipe>, bool),
    Func(usize, Box<Recipe>, bool),
}

fn recipe() -> impl Strategy<Value = Recipe> {
    let leaf = prop_oneof![
        4 => (0..2usize, 0..ASSUMPTIONS.len()).prop_map(|(n, a)| Recipe::Symbol(n, a)),
        3 => (-2i64..=3).prop_map(Recipe::Int),
        1 => ((-3i64..=3), (2i64..=3)).prop_map(|(n, d)| Recipe::Rat(n, d)),
        1 => (-2i64..=2).prop_map(Recipe::Float),
        2 => (0..SPECIALS.len()).prop_map(Recipe::Special),
    ];
    leaf.prop_recursive(4, 32, 3, |inner| {
        prop_oneof![
            (prop::collection::vec(inner.clone(), 2..4), any::<bool>())
                .prop_map(|(xs, ev)| Recipe::Add(xs, ev)),
            (prop::collection::vec(inner.clone(), 2..4), any::<bool>())
                .prop_map(|(xs, ev)| Recipe::Mul(xs, ev)),
            (inner.clone(), inner.clone(), any::<bool>()).prop_map(|(b, e, ev)| Recipe::Pow(
                Box::new(b),
                Box::new(e),
                ev
            )),
            (0..FUNCS.len(), inner, any::<bool>()).prop_map(|(f, a, ev)| Recipe::Func(
                f,
                Box::new(a),
                ev
            )),
        ]
    })
}

/// Builds the recipe, evaluated or not as each node says; `None` when a
/// constructor refuses.
fn build(c: &Context, r: &Recipe) -> Option<Expr> {
    let all = |xs: &[Recipe]| xs.iter().map(|x| build(c, x)).collect::<Option<Vec<_>>>();
    Some(match r {
        Recipe::Symbol(n, a) => c.symbol_with(["x", "y"][*n], ASSUMPTIONS[*a]).ok()?,
        Recipe::Int(v) => c.integer(*v),
        Recipe::Rat(n, d) => c.rational(*n, *d).ok()?,
        Recipe::Float(v) => c.float(*v as f64 / 2.0),
        Recipe::Special(s) => c.special(SPECIALS[*s]),
        Recipe::Add(xs, true) => c.add(all(xs)?).ok()?,
        Recipe::Add(xs, false) => c.add_unevaluated(all(xs)?).ok()?,
        Recipe::Mul(xs, true) => c.mul(all(xs)?).ok()?,
        Recipe::Mul(xs, false) => c.mul_unevaluated(all(xs)?).ok()?,
        Recipe::Pow(b, e, ev) => {
            let (b, e) = (build(c, b)?, build(c, e)?);
            if *ev {
                c.pow(&b, &e)
            } else {
                c.pow_unevaluated(&b, &e)
            }
            .ok()?
        }
        Recipe::Func(f, a, ev) => {
            let a = [build(c, a)?];
            if *ev {
                c.func(FUNCS[*f], &a)
            } else {
                c.func_unevaluated(FUNCS[*f], &a)
            }
            .ok()?
        }
    })
}

/// Every node under `roots` with the bit set is not known infinite.
fn check(roots: &[Expr]) -> Result<(), TestCaseError> {
    for n in post_order(roots) {
        if n.never_infinite() {
            prop_assert_ne!(facts(&n).finite(), Some(false), "{}", srepr(&n));
        }
    }
    Ok(())
}

/// Builds `t`, `u` and `t*u` and checks every node of `t` and of `t*u`.
fn check_product(t: &Recipe, u: &Recipe) -> Result<(), TestCaseError> {
    let c = context();
    if let (Some(t), Some(u)) = (build(&c, t), build(&c, u)) {
        check(std::slice::from_ref(&t))?;
        if let Ok(p) = c.mul([t, u]) {
            check(&[p])?;
        }
    }
    Ok(())
}

proptest! {
    // A fixed seed keeps the gate deterministic; the nightly test below
    // explores freely.
    #![proptest_config(ProptestConfig {
        cases: 300,
        rng_seed: RngSeed::Fixed(0x2E40),
        ..ProptestConfig::default()
    })]

    /// The fast path skips the query only where it cannot answer False, so
    /// `0*t` is nan with the fast path exactly when it is with the full
    /// query. Checked on every node of `t` and of `t*u`, whose factors are
    /// the ones a zero product collects (including powers it combines).
    #[test]
    fn never_infinite_implies_not_known_infinite(t in recipe(), u in recipe()) {
        check_product(&t, &u)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20_000))]

    /// [`never_infinite_implies_not_known_infinite`] with random seeds and
    /// many more cases. Add any failure it finds as an explicit example.
    #[test]
    #[ignore = "nightly: unseeded never_infinite search"]
    fn never_infinite_implies_not_known_infinite_wide(t in recipe(), u in recipe()) {
        check_product(&t, &u)?;
    }
}

/// The bit is set on the factors it is meant for and not on poles, and
/// `0*t` keeps SymPy's answer on both sides.
#[test]
fn zero_products() {
    let c = context();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let real = c.symbol_with("r", &[(Fact::Real, true)]).unwrap();
    let ext = c.symbol_with("e", &[(Fact::ExtendedReal, true)]).unwrap();
    let inf = c.symbol_with("i", &[(Fact::Infinite, true)]).unwrap();
    let zero = c.zero();
    let sum = c
        .add([c.mul([x.sin(), y.cos()]).unwrap(), c.integer(3)])
        .unwrap();
    let times_zero = |t: &Expr| srepr(&c.mul([zero.clone(), t.clone()]).unwrap());
    for t in [
        sum.clone(),
        c.pow(&sum, &c.rational(1, 2).unwrap()).unwrap(),
        c.pow(&c.integer(2), &x).unwrap(),
        c.func(Func::Exp, std::slice::from_ref(&real)).unwrap(),
        c.mul([c.imaginary_unit(), c.special(Special::Pi), real.clone()])
            .unwrap(),
    ] {
        assert!(t.never_infinite(), "{}", srepr(&t));
        assert_eq!(times_zero(&t), "Integer(0)");
    }
    for (t, product) in [
        (ext, "Integer(0)"),
        (c.pow(&x, &c.integer(-1)).unwrap(), "Integer(0)"),
        (
            c.add([x.clone(), c.func(Func::Tan, &[y]).unwrap()])
                .unwrap(),
            "Integer(0)",
        ),
        (inf.clone(), "nan"),
        // x + i is not known infinite: x could be infinite too.
        (c.add([x.clone(), inf]).unwrap(), "Integer(0)"),
        (c.pow_unevaluated(&zero, &c.integer(-1)).unwrap(), "nan"),
        (
            c.func_unevaluated(Func::Log, std::slice::from_ref(&zero))
                .unwrap(),
            "nan",
        ),
    ] {
        assert!(!t.never_infinite(), "{}", srepr(&t));
        assert_eq!(times_zero(&t), product, "{}", srepr(&t));
    }
}

/// `x*sin(sinh(0 + 0))` with the inner sum held: building it once panicked
/// with a big-integer division by zero (T0427).
#[test]
fn held_zero_sum_under_sin_sinh() {
    let c = context();
    let t = Recipe::Symbol(0, 0);
    let u = Recipe::Func(
        0,
        Box::new(Recipe::Func(
            3,
            Box::new(Recipe::Add(vec![Recipe::Int(0), Recipe::Int(0)], false)),
            true,
        )),
        false,
    );
    // Each function evaluates at the held zero; sin and sinh give zero,
    // not an endless sinh/sin rewrite.
    let held = c.add_unevaluated(vec![c.zero(), c.zero()]).unwrap();
    for f in FUNCS {
        let v = c.func(f, std::slice::from_ref(&held));
        assert!(v.is_ok(), "{f:?}: {v:?}");
    }
    for f in [Func::Sin, Func::Sinh] {
        assert!(c.func(f, std::slice::from_ref(&held)).unwrap().is_zero());
    }
    assert!(build(&c, &u).is_some());
    check_product(&t, &u).unwrap();
}

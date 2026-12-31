//! Lowered programs compute the same values as the expressions they came from.

use bela_codegen::{Program, ProgramOptions, cse};
use bela_core::eval::evaluate;
use bela_core::hash::ExprMap;
use bela_core::subs::xreplace;
use bela_core::{Context, Expr, Func, Node};
use proptest::prelude::*;

#[derive(Clone, Debug)]
enum Recipe {
    Var(usize),
    Int(i64),
    Add(Vec<Recipe>),
    Mul(Vec<Recipe>),
    Pow(Box<Recipe>, i64),
    Sqrt(Box<Recipe>),
    Func(Func, Box<Recipe>),
}

const VARS: [&str; 4] = ["a", "b", "c", "d"];
const POINT: [f64; 4] = [0.7, -0.4, 1.3, 0.25];

fn recipe() -> impl Strategy<Value = Recipe> {
    let leaf = prop_oneof![
        (0..VARS.len()).prop_map(Recipe::Var),
        (-4i64..=4).prop_map(Recipe::Int)
    ];
    leaf.prop_recursive(5, 60, 5, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 2..5).prop_map(Recipe::Add),
            prop::collection::vec(inner.clone(), 2..5).prop_map(Recipe::Mul),
            (
                inner.clone(),
                prop_oneof![Just(2i64), Just(3), Just(-1), Just(-2), Just(5)]
            )
                .prop_map(|(b, e)| Recipe::Pow(Box::new(b), e)),
            inner.clone().prop_map(|a| Recipe::Sqrt(Box::new(a))),
            (
                prop_oneof![Just(Func::Sin), Just(Func::Cos), Just(Func::Exp)],
                inner
            )
                .prop_map(|(f, a)| Recipe::Func(f, Box::new(a))),
        ]
    })
}

fn build(c: &Context, r: &Recipe) -> Expr {
    match r {
        Recipe::Var(i) => c.symbol(VARS[*i]),
        Recipe::Int(v) => c.integer(*v),
        Recipe::Add(xs) => c.add(xs.iter().map(|x| build(c, x))).unwrap(),
        Recipe::Mul(xs) => c.mul(xs.iter().map(|x| build(c, x))).unwrap(),
        Recipe::Pow(b, e) => c.pow(&build(c, b), &c.integer(*e)).unwrap(),
        // sqrt of a square keeps values real.
        Recipe::Sqrt(a) => {
            let a = build(c, a);
            c.sqrt(&(&a * &a + 1)).unwrap()
        }
        Recipe::Func(f, a) => c.func(*f, &[build(c, a)]).unwrap(),
    }
}

fn direct(roots: &[Expr]) -> Vec<f64> {
    evaluate(roots, &|s| {
        VARS.iter().position(|v| *v == s.name()).map(|i| POINT[i])
    })
    .unwrap()
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0) || (a.is_nan() && b.is_nan())
}

// Independent roundoff check for a sine/cosine of an exact integer monomial.
// The saved case has phase -7962624*c^5, about -2^25 radians. A difference
// of one binary64 ulp in that phase (2^-28) can move its sine by > 1e-9.
// Check the phases against the exact dyadic input and independently check
// each trig result at its own phase, rather than increasing the tolerance
// based on the discrepancy between the two answers.
fn checked_trig_monomial(
    root: &Expr,
    inputs: &[Expr],
    options: ProgramOptions,
    g: f64,
    w: f64,
) -> Option<bool> {
    use bela_mp::elefun::{mpf_cos, mpf_sin};
    use bela_mp::mpf::{Rnd, from_float, mpf_abs, mpf_mul, mpf_pow_int, mpf_sub, to_float};

    let (sign, trig_root) = match root.node() {
        Node::Mul(args)
            if args.len() == 2
                && args[0]
                    .as_number()
                    .and_then(|n| n.as_integer())
                    .and_then(|i| i.to_i64())
                    == Some(-1) =>
        {
            (-1.0, &args[1])
        }
        _ => (1.0, root),
    };
    let Node::Func(func @ (Func::Sin | Func::Cos), args) = trig_root.node() else {
        return None;
    };
    let phase = &args[0];
    let Node::Mul(factors) = phase.node() else {
        return None;
    };
    let [coefficient, power] = factors.as_ref() else {
        return None;
    };
    let k = coefficient.as_number()?.as_integer()?.to_i64()?;
    if k.unsigned_abs() > (1 << 53) {
        return None;
    }
    let Node::Pow([base, exponent]) = power.node() else {
        return None;
    };
    let i = inputs.iter().position(|x| x == base)?;
    let n = exponent.as_number()?.as_integer()?.to_i64()?;
    if !(2..=16).contains(&n) {
        return None;
    }
    // At most 16 binary64 significands and one 54-bit integer.
    const EXACT_BITS: i64 = 1024;
    let mp = |f| from_float(f, EXACT_BITS, Rnd::Nearest);
    let exact = mpf_mul(
        &mp(k as f64),
        &mpf_pow_int(&mp(POINT[i]), &n.into(), EXACT_BITS, Rnd::Nearest).ok()?,
        EXACT_BITS,
        Rnd::Nearest,
    );
    let abs_exact = to_float(&mpf_abs(&exact, EXACT_BITS, Rnd::Up), Rnd::Up);
    let emitted = Program::with_options(inputs, std::slice::from_ref(phase), options)
        .ok()?
        .evaluate(&POINT)[0];
    let interpreted = direct(std::slice::from_ref(phase))[0];
    // The n-1 multiplications in the power (counting reused products with
    // multiplicity) and the coefficient multiplication give gamma_n. For
    // libm pow, allow a two-ulp primitive error plus coefficient rounding;
    // we check this budget against the exact phase, not assume it from Rust.
    let u = f64::EPSILON / 2.0;
    let budget = |steps: i64| {
        let nu = steps as f64 * u;
        (abs_exact * (nu / (1.0 - nu))).next_up().next_up()
    };
    let trig = if *func == Func::Sin { mpf_sin } else { mpf_cos };
    let check = |value: f64, angle: f64, steps| {
        if !value.is_finite() || !angle.is_normal() {
            return false;
        }
        let delta = mpf_sub(&mp(angle), &exact, EXACT_BITS, Rnd::Nearest);
        let error = to_float(&mpf_abs(&delta, EXACT_BITS, Rnd::Up), Rnd::Up);
        let oracle = to_float(&trig(&mp(angle), 128, Rnd::Nearest), Rnd::Nearest);
        error <= budget(steps) && (value - sign * oracle).abs() <= 2.0 * f64::EPSILON
    };
    Some(check(g, emitted, n.max(5)) && check(w, interpreted, n))
}

// Propagate a validated leaf's possible rounded values through surrounding
// additions and multiplications. Taking min/max over the operand intervals
// admits reassociation, without allowing arbitrary error at the output.
fn trig_roundoff_enclosure(
    root: &Expr,
    inputs: &[Expr],
    options: ProgramOptions,
) -> Option<(f64, f64)> {
    match root.node() {
        Node::Symbol(_) => {
            let v = POINT[inputs.iter().position(|x| x == root)?];
            Some((v, v))
        }
        Node::Number(n) if n.as_integer().is_some() => {
            let v = n.to_f64();
            v.is_finite().then_some((v, v))
        }
        Node::Add(args) | Node::Mul(args) => {
            let is_add = matches!(root.node(), Node::Add(_));
            let mut result = if is_add { (0.0, 0.0) } else { (1.0, 1.0) };
            for arg in args.iter() {
                let (c, d) = trig_roundoff_enclosure(arg, inputs, options)?;
                let (a, b) = result;
                let (lo, hi) = if is_add {
                    (a + c, b + d)
                } else {
                    let products = [a * c, a * d, b * c, b * d];
                    (
                        products.into_iter().fold(f64::INFINITY, f64::min),
                        products.into_iter().fold(f64::NEG_INFINITY, f64::max),
                    )
                };
                if !lo.is_finite() || !hi.is_finite() {
                    return None;
                }
                result = (lo.next_down(), hi.next_up());
            }
            // Account for evaluation reordering. For this bounded graph the
            // absolute sum error scales with the sum of magnitudes, not the
            // (possibly cancelled) result. Multiplication uses a relative bound.
            let scale = if is_add {
                args.iter().try_fold(0.0, |sum, arg| {
                    let (a, b) = trig_roundoff_enclosure(arg, inputs, options)?;
                    Some((sum + a.abs().max(b.abs())).next_up())
                })?
            } else {
                result.0.abs().max(result.1.abs())
            };
            let nu = args.len() as f64 * f64::EPSILON / 2.0;
            let roundoff = (scale * (nu / (1.0 - nu))).next_up().next_up();
            Some((
                (result.0 - roundoff).next_down(),
                (result.1 + roundoff).next_up(),
            ))
        }
        Node::Func(Func::Sin | Func::Cos, _) => {
            let roots = std::slice::from_ref(root);
            let g = Program::with_options(inputs, roots, options)
                .ok()?
                .evaluate(&POINT)[0];
            let w = direct(roots)[0];
            (checked_trig_monomial(root, inputs, options, g, w) == Some(true))
                .then_some((g.min(w).next_down(), g.max(w).next_up()))
        }
        _ => None,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn programs_match_direct_evaluation(rs in prop::collection::vec(recipe(), 1..5)) {
        bela_evalf::install();
        let c = Context::new();
        // Share structure between outputs, as real workloads do.
        let base: Vec<Expr> = rs.iter().map(|r| build(&c, r)).collect();
        let mut roots = base.clone();
        for w in base.windows(2) {
            roots.push(&w[0] * &w[1] - &w[0]);
        }
        let want = direct(&roots);
        prop_assume!(want.iter().all(|v| v.is_finite() && v.abs() < 1e12));
        let inputs: Vec<Expr> = VARS.iter().map(|v| c.symbol(v)).collect();
        for nary_cse in [false, true] {
            let options = ProgramOptions { nary_cse };
            let p = Program::with_options(&inputs, &roots, options).unwrap();
            let got = p.evaluate(&POINT);
            for ((g, w), root) in got.iter().zip(&want).zip(&roots) {
                prop_assert!(close(*g, *w) || trig_roundoff_enclosure(root, &inputs, options).is_some_and(|(lo, hi)| (lo..=hi).contains(g) && (lo..=hi).contains(w)),
                    "nary_cse={}: {} vs {} in {}", nary_cse, g, w, root);
            }
        }
        let p_cse = Program::new(&inputs, &roots).unwrap();
        let p_plain = Program::with_options(&inputs, &roots, ProgramOptions { nary_cse: false }).unwrap();
        prop_assert!(p_cse.flops().total() <= p_plain.flops().total());
    }

    #[test]
    fn symbolic_cse_round_trips(rs in prop::collection::vec(recipe(), 1..4)) {
        bela_evalf::install();
        let c = Context::new();
        let roots: Vec<Expr> = rs.iter().map(|r| build(&c, r)).collect();
        let r = cse(&roots, "x").unwrap();
        let mut back = r.reduced.clone();
        for (sym, val) in r.replacements.iter().rev() {
            let map: ExprMap<Expr> = [(sym.clone(), val.clone())].into_iter().collect();
            back = xreplace(&back, &map).unwrap();
        }
        // Equal as values; the rebuilt form may differ (-a*(2*d - 3) for
        // a*(3 - 2*d)), which is fine as long as it is correct (user, 12-15).
        prop_assert_eq!(back.len(), roots.len());
        if back != roots {
            // Compare values at the test point, as the evaluation property does.
            let want = direct(&roots);
            prop_assume!(want.iter().all(|v| v.is_finite() && v.abs() < 1e12));
            for ((g, w), (b, r)) in direct(&back).iter().zip(&want).zip(back.iter().zip(&roots)) {
                prop_assert!(close(*g, *w), "cse round trip changed the value: {} vs {}", b, r);
            }
        }
    }
}

#[test]
fn rounded_large_trig_phase_is_checked_independently() {
    bela_evalf::install();
    let c = Context::new();
    let inputs: Vec<_> = VARS.iter().map(|v| c.symbol(v)).collect();
    let phase = -7_962_624 * inputs[2].powi(5);
    let root = phase.sin();
    for nary_cse in [false, true] {
        let opts = ProgramOptions { nary_cse };
        let outputs = std::slice::from_ref(&root);
        let actual = Program::with_options(&inputs, outputs, opts)
            .unwrap()
            .evaluate(&POINT)[0];
        let want = direct(outputs)[0];
        assert_eq!(
            checked_trig_monomial(&root, &inputs, opts, actual, want),
            Some(true)
        );
        assert_eq!(
            checked_trig_monomial(&root, &inputs, opts, actual + 1e-8, want),
            Some(false)
        );
    }
}

use super::*;
use bela_core::{Context, Func};
use proptest::prelude::*;

fn ctx() -> Context {
    Context::new()
}

/// `1/(x - p)**order`.
fn pole(c: &Context, p: f64, order: i64) -> (Tape, Expr) {
    let x = c.symbol("x");
    let shifted = c.add([x.clone(), c.float(-p)]).unwrap();
    let e = c.pow(&shifted, &c.integer(-order)).unwrap();
    (Tape::compile(&e, &[x.clone()]).unwrap(), x)
}

fn sides_of(segment: &Segment, p: f64) -> (bool, bool) {
    let xs = &segment.coords[0];
    (xs.iter().any(|&t| t < p), xs.iter().any(|&t| t > p))
}

fn points_within(curve: &Curve, lo: f64, hi: f64) -> usize {
    curve
        .segments
        .iter()
        .flat_map(|s| s.coords[0].iter())
        .filter(|&&t| lo <= t && t <= hi)
        .count()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// Without any help from the engine, no segment joins the two sides of
    /// a pole, of odd or even order.
    #[test]
    fn no_segment_crosses_a_pole(p in -4.0f64..4.0, order in 1i64..=2) {
        let c = ctx();
        let (tape, _) = pole(&c, p, order);
        let curve = graph(&tape, -5.0, 5.0, &[], 200);
        for s in &curve.segments {
            prop_assert_ne!(sides_of(s, p), (true, true));
        }
        prop_assert!(curve.breaks.iter().any(|b| (b.at - p).abs() < 1e-3 && b.kind == BreakKind::Pole));
    }

    /// Sampling is denser next to a pole than in an equally wide window
    /// where the curve is flat.
    #[test]
    fn density_rises_near_a_pole(p in -1.0f64..1.0) {
        let c = ctx();
        let (tape, _) = pole(&c, p, 1);
        let curve = graph(&tape, -5.0, 5.0, &[p], 200);
        let near = points_within(&curve, p - 0.1, p + 0.1);
        let far = points_within(&curve, 4.0, 4.2);
        prop_assert!(near > 2 * far, "near {near}, far {far}");
    }

    /// ... and denser where the curve bends sharply than where it is
    /// straight.
    #[test]
    fn density_rises_with_curvature(center in -2.0f64..2.0, width in 0.05f64..0.3) {
        let c = ctx();
        let x = c.symbol("x");
        let d = c.add([x.clone(), c.float(-center)]).unwrap();
        let arg = c.mul([c.float(-1.0 / (width * width)), c.pow(&d, &c.integer(2)).unwrap()]).unwrap();
        let e = c.func(Func::Exp, &[arg]).unwrap();
        let tape = Tape::compile(&e, &[x]).unwrap();
        let curve = graph(&tape, -5.0, 5.0, &[], 100);
        let near = points_within(&curve, center - width, center + width);
        let far = points_within(&curve, 4.0, 4.0 + 2.0 * width);
        prop_assert!(near > 2 * far.max(1), "near {near}, far {far}");
    }
}

/// A small random expression in x and y, for enclosure checks.
#[derive(Clone, Debug)]
enum Recipe {
    X,
    Y,
    Const(f64),
    Add(Box<Recipe>, Box<Recipe>),
    Mul(Box<Recipe>, Box<Recipe>),
    Pow(Box<Recipe>, i64),
    Sqrt(Box<Recipe>),
    Func(Func, Box<Recipe>),
}

fn recipe() -> impl Strategy<Value = Recipe> {
    let leaf = prop_oneof![
        Just(Recipe::X),
        Just(Recipe::Y),
        (-3.0f64..3.0).prop_map(Recipe::Const),
    ];
    leaf.prop_recursive(4, 24, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| Recipe::Add(Box::new(a), Box::new(b))),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| Recipe::Mul(Box::new(a), Box::new(b))),
            (inner.clone(), -3i64..=3).prop_map(|(a, k)| Recipe::Pow(Box::new(a), k)),
            inner.clone().prop_map(|a| Recipe::Sqrt(Box::new(a))),
            (
                prop::sample::select(vec![
                    Func::Sin,
                    Func::Cos,
                    Func::Tan,
                    Func::Exp,
                    Func::Log,
                    Func::Atan,
                    Func::Abs,
                    Func::Floor,
                    Func::Asin,
                    Func::Cosh,
                ]),
                inner
            )
                .prop_map(|(f, a)| Recipe::Func(f, Box::new(a))),
        ]
    })
}

/// The expression, or None where the kernel rejects it (such as `0**-1`).
fn build(c: &Context, r: &Recipe) -> Option<Expr> {
    Some(match r {
        Recipe::X => c.symbol("x"),
        Recipe::Y => c.symbol("y"),
        Recipe::Const(v) => c.float(*v),
        Recipe::Add(a, b) => c.add([build(c, a)?, build(c, b)?]).ok()?,
        Recipe::Mul(a, b) => c.mul([build(c, a)?, build(c, b)?]).ok()?,
        Recipe::Pow(a, k) => c.pow(&build(c, a)?, &c.integer(*k)).ok()?,
        Recipe::Sqrt(a) => c.sqrt(&build(c, a)?).ok()?,
        Recipe::Func(f, a) => c.func(*f, &[build(c, a)?]).ok()?,
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, ..ProptestConfig::default() })]

    /// Every value at a point of a box lies in the box's enclosure, which
    /// is what makes implicit plots miss nothing.
    #[test]
    fn interval_enclosure_contains_point_values(
        r in recipe(),
        x0 in -4.0f64..4.0, wx in 0.0f64..2.0,
        y0 in -4.0f64..4.0, wy in 0.0f64..2.0,
        fx in 0.0f64..=1.0, fy in 0.0f64..=1.0,
    ) {
        let c = ctx();
        let Some(e) = build(&c, &r) else { return Ok(()) };
        let vars = [c.symbol("x"), c.symbol("y")];
        let Ok(tape) = Tape::compile(&e, &vars) else { return Ok(()) };
        let b = [Iv::new(x0, x0 + wx), Iv::new(y0, y0 + wy)];
        let enclosure = tape.eval_box(&b, &mut Vec::new());
        let v = tape.eval(&[x0 + fx * wx, y0 + fy * wy], &mut Vec::new());
        if v.is_finite() {
            prop_assert!(enclosure.defined != Defined::Nowhere, "{e:?}: {v} at an undefined box");
            prop_assert!(enclosure.lo <= v && v <= enclosure.hi, "{e:?}: {v} outside {enclosure:?}");
        }
    }
}

#[test]
fn undefined_stretch_is_a_gap_not_a_segment() {
    let c = ctx();
    let x = c.symbol("x");
    let e = c.func(Func::Log, &[x.clone()]).unwrap();
    let tape = Tape::compile(&e, &[x]).unwrap();
    let curve = graph(&tape, -2.0, 2.0, &[], 100);
    assert_eq!(curve.gaps.len(), 1);
    let [lo, hi] = curve.gaps[0];
    assert_eq!(lo, -2.0);
    assert!((0.0..1e-3).contains(&hi), "{hi}");
    assert!(
        curve
            .segments
            .iter()
            .all(|s| s.coords[0].iter().all(|&t| t > 0.0))
    );
}

#[test]
fn jump_is_split_and_reported() {
    let c = ctx();
    let x = c.symbol("x");
    let e = c.func(Func::Floor, &[x.clone()]).unwrap();
    let tape = Tape::compile(&e, &[x]).unwrap();
    let curve = graph(&tape, 0.5, 2.5, &[], 50);
    assert_eq!(curve.segments.len(), 3);
    let jumps: Vec<f64> = curve
        .breaks
        .iter()
        .filter(|b| b.kind == BreakKind::Jump)
        .map(|b| b.at)
        .collect();
    assert_eq!(jumps.len(), 2);
    assert!((jumps[0] - 1.0).abs() < 1e-5 && (jumps[1] - 2.0).abs() < 1e-5);
}

#[test]
fn circle_raster_has_its_curve_and_nothing_far_from_it() {
    let c = ctx();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let f = c
        .add([
            c.pow(&x, &c.integer(2)).unwrap(),
            c.pow(&y, &c.integer(2)).unwrap(),
            c.integer(-1),
        ])
        .unwrap();
    let tape = Tape::compile(&f, &[x, y]).unwrap();
    let r = region(&Test::Zero(&tape), [-2.0, 2.0], [-2.0, 2.0], 64);
    let h = 4.0 / r.n as f64;
    for row in 0..r.n {
        for col in 0..r.n {
            let (cx, cy) = (-2.0 + (col as f64 + 0.5) * h, -2.0 + (row as f64 + 0.5) * h);
            let dist = (cx.hypot(cy) - 1.0).abs();
            let cell = r.cells[row * r.n + col];
            if dist > 2.0 * h {
                assert_eq!(cell, Cell::Outside, "({cx}, {cy})");
            }
            if dist < 0.2 * h {
                assert_eq!(cell, Cell::Boundary, "({cx}, {cy})");
            }
        }
    }
}

/// `slope*x + height*floor(x - p)`: jumps of `height` at `p + k`.
fn staircase(c: &Context, slope: f64, height: f64, p: f64) -> Tape {
    let x = c.symbol("x");
    let shifted = c.add([x.clone(), c.float(-p)]).unwrap();
    let floor = c.func(Func::Floor, &[shifted]).unwrap();
    let e = c
        .add([
            c.mul([c.float(slope), x.clone()]).unwrap(),
            c.mul([c.float(height), floor]).unwrap(),
        ])
        .unwrap();
    Tape::compile(&e, &[x]).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// Every jump is split and reported, however small next to the
    /// curve's spread, and no segment crosses one.
    #[test]
    fn every_jump_is_split(slope in -20.0f64..20.0, height in 1e-4f64..1.0, p in -0.4f64..0.4) {
        let c = ctx();
        let tape = staircase(&c, slope, height, p);
        let curve = graph(&tape, -5.0, 5.0, &[], 200);
        let steps: Vec<f64> = (-5..=5).map(|k| p + k as f64).filter(|t| -5.0 < *t && *t < 5.0).collect();
        let jumps: Vec<f64> = curve.breaks.iter().filter(|b| b.kind == BreakKind::Jump).map(|b| b.at).collect();
        prop_assert_eq!(jumps.len(), steps.len(), "{:?}", jumps);
        for (j, t) in jumps.iter().zip(&steps) {
            prop_assert!((j - t).abs() < 1e-5, "jump at {j}, step at {t}");
        }
        for s in &curve.segments {
            for t in &steps {
                prop_assert_ne!(sides_of(s, *t), (true, true));
            }
        }
    }

    /// A steep but continuous curve is one segment, whether interval
    /// arithmetic proves it continuous (`tanh`) or not (`sech`).
    #[test]
    fn steep_continuous_curve_is_not_split(steep in 1.0f64..1e3, p in -1.0f64..1.0, provable: bool) {
        let c = ctx();
        let x = c.symbol("x");
        let arg = c.mul([c.float(steep), c.add([x.clone(), c.float(-p)]).unwrap()]).unwrap();
        let e = c.func(if provable { Func::Tanh } else { Func::Sech }, &[arg]).unwrap();
        let tape = Tape::compile(&e, &[x]).unwrap();
        let curve = graph(&tape, -5.0, 5.0, &[], 200);
        prop_assert_eq!(curve.segments.len(), 1);
        prop_assert!(curve.breaks.is_empty(), "{:?}", curve.breaks);
    }

    /// A constant integral exponent, exact or a float, encloses the
    /// values at negative bases too (`x**2.0` is real everywhere).
    #[test]
    fn integral_exponent_encloses_negative_bases(
        k in -6i64..=6, big: bool, float: bool, lo in -3.0f64..3.0, w in 0.0f64..2.0, f in 0.0f64..=1.0,
    ) {
        let c = ctx();
        let x = c.symbol("x");
        // An even or odd exponent too large for i32, keeping the parity of k.
        let k = if big { k + 4_000_000_000 * k.signum() } else { k };
        let exponent = if float { c.float(k as f64) } else { c.integer(k) };
        let e = c.pow(&x, &exponent).unwrap();
        let tape = Tape::compile(&e, &[x]).unwrap();
        // Bases near ±1 keep a huge power finite.
        let (lo, w) = if big { (lo.signum() * (1.0 - 1e-12), 1e-13 * w) } else { (lo, w) };
        let t = lo + f * w;
        let v = tape.eval(&[t], &mut Vec::new());
        let expected = t.powf(k as f64);
        prop_assert!((v - expected).abs() <= 1e-9 * expected.abs().max(1.0) || (v.is_infinite() && expected.is_infinite()), "{t}**{k}: {v}");
        let enclosure = tape.eval_box(&[Iv::new(lo, lo + w)], &mut Vec::new());
        if v.is_finite() {
            prop_assert!(enclosure.defined != Defined::Nowhere);
            prop_assert!(enclosure.lo <= v && v <= enclosure.hi, "{t}**{k}: {v} outside {enclosure:?}");
        }
    }
}

#[test]
fn small_jumps_over_a_long_range_are_split() {
    let c = ctx();
    let x = c.symbol("x");
    let tape = Tape::compile(&c.func(Func::Floor, &[x.clone()]).unwrap(), &[x]).unwrap();
    let curve = graph(&tape, 0.0, 100.0, &[], 200);
    let jumps = curve
        .breaks
        .iter()
        .filter(|b| b.kind == BreakKind::Jump)
        .count();
    assert_eq!((jumps, curve.segments.len()), (99, 100));
}

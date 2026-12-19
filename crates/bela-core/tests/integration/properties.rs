//! Property tests for canonical construction and calculus.

use proptest::prelude::*;
use bela_core::diff::diff;
use bela_core::eval::evaluate;
use bela_core::hash::ExprMap;
use bela_core::subs::xreplace;
use bela_core::traverse::post_order;
use bela_core::{Context, Expr, Func, Node, Options};

/// A library-independent expression recipe.
#[derive(Clone, Debug)]
enum Recipe {
    Var(usize),
    Int(i64),
    Rat(i64, i64),
    Add(Vec<Recipe>),
    Mul(Vec<Recipe>),
    Pow(Box<Recipe>, i64),
    Func(Func, Box<Recipe>),
}

const VARS: [&str; 3] = ["x", "y", "z"];
const POINT: [f64; 3] = [0.7, -0.4, 1.3];

fn context() -> Context {
    bela_evalf::install();
    Context::new()
}

fn recipe() -> impl Strategy<Value = Recipe> {
    let leaf = prop_oneof![
        (0..VARS.len()).prop_map(Recipe::Var),
        (-3i64..=3).prop_map(Recipe::Int),
        ((-3i64..=3), (2i64..=4)).prop_map(|(n, d)| Recipe::Rat(n, d)),
    ];
    leaf.prop_recursive(4, 40, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 1..4).prop_map(Recipe::Add),
            prop::collection::vec(inner.clone(), 1..4).prop_map(Recipe::Mul),
            (inner.clone(), prop_oneof![Just(2i64), Just(3), Just(-1)])
                .prop_map(|(b, e)| Recipe::Pow(Box::new(b), e)),
            (
                prop_oneof![
                    Just(Func::Sin),
                    Just(Func::Cos),
                    Just(Func::Exp),
                    Just(Func::Atan)
                ],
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
        Recipe::Rat(n, d) => c.rational(*n, *d).unwrap(),
        Recipe::Add(xs) => c.add(xs.iter().map(|x| build(c, x))).unwrap(),
        Recipe::Mul(xs) => c.mul(xs.iter().map(|x| build(c, x))).unwrap(),
        Recipe::Pow(b, e) => c.pow(&build(c, b), &c.integer(*e)).unwrap(),
        Recipe::Func(f, a) => c.func(*f, &[build(c, a)]).unwrap(),
    }
}

fn try_value(e: &Expr) -> Option<f64> {
    evaluate(std::slice::from_ref(e), &|s| {
        VARS.iter().position(|v| *v == s.name()).map(|i| POINT[i])
    })
    .ok()
    .map(|v| v[0])
}

fn value(e: &Expr) -> f64 {
    try_value(e).expect("a finite expression evaluates")
}

fn finite(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .all(|n| !matches!(n.node(), Node::Special(_)))
        // e.g. atan(zoo) is AccumBounds(-pi/2, pi/2): not a number
        && try_value(e).is_some_and(f64::is_finite)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-7 * a.abs().max(b.abs()).max(1.0)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Rebuilding any node from its own (canonical) arguments gives the same node.
    #[test]
    fn construction_is_idempotent(r in recipe()) {
        let c = context();
        let e = build(&c, &r);
        for n in post_order(&[e]) {
            let rebuilt = c.rebuild(n.node(), n.args().to_vec()).unwrap();
            prop_assert_eq!(&rebuilt, &n, "rebuilding {} gave {}", n, rebuilt);
        }
    }

    /// Argument order doesn't matter, for finite arguments. (With
    /// infinities it can, as in SymPy: `Mul(0, x + zoo, x)` is nan but
    /// `Mul(x + zoo, 0, x)` is 0.)
    #[test]
    fn order_independent(xs in prop::collection::vec(recipe(), 1..5), seed in any::<u64>()) {
        let c = context();
        let es: Vec<Expr> = xs.iter().map(|x| build(&c, x)).collect();
        prop_assume!(es.iter().all(|e| post_order(std::slice::from_ref(e))
            .iter()
            .all(|n| !matches!(n.node(), Node::Special(_)))));
        let mut shuffled = es.clone();
        let n = shuffled.len();
        for i in (1..n).rev() {
            shuffled.swap(i, (seed.rotate_left(i as u32) as usize) % (i + 1));
        }
        prop_assert_eq!(c.add(es.clone()).unwrap(), c.add(shuffled.clone()).unwrap());
        prop_assert_eq!(c.mul(es).unwrap(), c.mul(shuffled).unwrap());
    }

    /// Canonicalization preserves value.
    #[test]
    fn construction_preserves_value(xs in prop::collection::vec(recipe(), 2..4)) {
        let c = context();
        let es: Vec<Expr> = xs.iter().map(|x| build(&c, x)).collect();
        prop_assume!(es.iter().all(finite));
        let sum = c.add(es.clone()).unwrap();
        let prod = c.mul(es.clone()).unwrap();
        prop_assume!(finite(&sum) && finite(&prod));
        prop_assert!(close(value(&sum), es.iter().map(value).sum()));
        prop_assert!(close(value(&prod), es.iter().map(value).product()));
    }

    /// Importing into another context and back is the identity, with and without flattening.
    #[test]
    fn import_round_trips(r in recipe()) {
        let a = context();
        let b = Context::with_options(Options { flatten: true });
        let e = build(&a, &r);
        prop_assert_eq!(a.import(&b.import(&e).unwrap()).unwrap(), e);
    }

    /// The derivative matches a central finite difference.
    #[test]
    fn derivative_matches_finite_difference(r in recipe(), var in 0..VARS.len()) {
        let c = context();
        let e = build(&c, &r);
        prop_assume!(finite(&e));
        let x = c.symbol(VARS[var]);
        let d = diff(&e, &x).unwrap();
        prop_assume!(finite(&d));
        let h = 1e-5;
        let shifted = |dh: f64| {
            let map: ExprMap<Expr> = [(x.clone(), c.float(POINT[var] + dh))].into_iter().collect();
            value(&xreplace(std::slice::from_ref(&e), &map).unwrap()[0])
        };
        let fd = (shifted(h) - shifted(-h)) / (2.0 * h);
        prop_assume!(fd.is_finite());
        let tol = 1e-4 * fd.abs().max(value(&d).abs()).max(1.0);
        // f64 rounding in the difference is about |f| * eps / h: with a large
        // value (z + exp(27)) the step is lost and the difference is noise.
        prop_assume!(shifted(0.0).abs() * f64::EPSILON / h < 0.1 * tol);
        prop_assert!((value(&d) - fd).abs() <= tol, "d({})/d{} = {} → {}, finite difference {}", e, x, d, value(&d), fd);
    }

    /// Differentiation is linear: d(a + b) == da + db, structurally.
    #[test]
    fn derivative_is_linear(a in recipe(), b in recipe()) {
        let c = context();
        let (ea, eb) = (build(&c, &a), build(&c, &b));
        // nan + f is nan, whose derivative is 0, so linearity needs finite terms.
        prop_assume!(finite(&ea) && finite(&eb));
        let x = c.symbol("x");
        let lhs = diff(&c.add([ea.clone(), eb.clone()]).unwrap(), &x).unwrap();
        let rhs = c.add([diff(&ea, &x).unwrap(), diff(&eb, &x).unwrap()]).unwrap();
        prop_assume!(finite(&lhs) && finite(&rhs));
        prop_assert!(close(value(&lhs), value(&rhs)), "{} vs {}", lhs, rhs);
    }
}

use super::*;
use crate::Context;
use proptest::prelude::*;

fn context() -> Context {
    crate::test_support::install_subsystems();
    Context::new()
}

/// SymPy's `_crawl(e, _sub_func, map)` as written: a tree walk, no memo.
fn tree_crawl(e: &Expr, map: &ExprMap<Expr>) -> Result<Expr> {
    if let Some(v) = map.get(e) {
        return Ok(v.clone());
    }
    if e.args().is_empty() || matches!(e.node(), Node::Compound(Compound::Derivative, _)) {
        return Ok(e.clone());
    }
    let args = e
        .args()
        .iter()
        .map(|a| tree_crawl(a, map))
        .collect::<Result<Vec<_>>>()?;
    e.context().rebuild(e.node(), args)
}

/// One step of a random expression graph: each node combines earlier
/// nodes, so later nodes share their subexpressions.
#[derive(Clone, Debug)]
enum Step {
    Add(usize, usize),
    Mul(usize, usize),
    Pow(usize, i64),
    PowExpr(usize, usize),
    Sin(usize),
    Undefined(usize),
    Derivative(usize),
}

fn step() -> impl Strategy<Value = Step> {
    let i = 0usize..64;
    prop_oneof![
        (i.clone(), i.clone()).prop_map(|(a, b)| Step::Add(a, b)),
        (i.clone(), i.clone()).prop_map(|(a, b)| Step::Mul(a, b)),
        (i.clone(), -3i64..=3).prop_map(|(a, n)| Step::Pow(a, n)),
        (i.clone(), i.clone()).prop_map(|(a, b)| Step::PowExpr(a, b)),
        i.clone().prop_map(Step::Sin),
        i.clone().prop_map(Step::Undefined),
        i.prop_map(Step::Derivative),
    ]
}

/// The atoms every graph starts from: the symbols a substitution may
/// replace, and the numbers whose arithmetic must stay exact (`0**-1` is
/// `zoo`, `0*oo` is `nan`).
fn atoms(cx: &Context) -> Vec<Expr> {
    vec![
        cx.symbol("x"),
        cx.symbol("y"),
        cx.symbol("z"),
        cx.integer(2),
        cx.rational(1, 2).unwrap(),
    ]
}

/// Images a symbol may take: zero (so products and powers of it
/// collapse), the infinities and `nan`, a number, another symbol, and a
/// compound expression.
fn images(cx: &Context) -> Vec<Expr> {
    let (x, y) = (cx.symbol("x"), cx.symbol("y"));
    vec![
        cx.zero(),
        cx.oo(),
        cx.neg_oo(),
        cx.zoo(),
        cx.nan(),
        cx.integer(-1),
        y.clone(),
        cx.add([x.clone(), cx.integer(1)]).unwrap(),
        cx.mul([cx.integer(3), y]).unwrap(),
    ]
}

/// The graph's nodes; a step whose construction fails (an undefined
/// operation) is skipped.
fn graph(cx: &Context, steps: &[Step]) -> Vec<Expr> {
    let t = cx.symbol("t");
    let f = crate::function::FunctionHead::undefined("f", &[]).unwrap();
    let mut nodes = atoms(cx);
    for s in steps {
        let pick = |i: &usize| nodes[i % nodes.len()].clone();
        let node = match s {
            Step::Add(a, b) => cx.add([pick(a), pick(b)]),
            Step::Mul(a, b) => cx.mul([pick(a), pick(b)]),
            Step::Pow(a, n) => cx.pow(&pick(a), &cx.integer(*n)),
            Step::PowExpr(a, b) => cx.pow(&pick(a), &pick(b)),
            Step::Sin(a) => cx.func(crate::Func::Sin, &[pick(a)]),
            Step::Undefined(a) => cx.apply(&f, &[pick(a)]),
            // Unevaluated: a barrier the substitution never enters.
            Step::Derivative(a) => cx
                .apply(&f, &[pick(a), t.clone()])
                .and_then(|g| cx.derivative(&g, &[(t.clone(), cx.integer(1))], false)),
        };
        if let Ok(node) = node {
            nodes.push(node);
        }
    }
    nodes
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Substituting over the shared graph gives SymPy's tree walk, for
    /// every node and for all nodes through one memo (a matrix's entries).
    #[test]
    fn shared_crawl_is_the_tree_crawl(
        steps in prop::collection::vec(step(), 1..12),
        choice in prop::collection::vec(0usize..16, 3),
    ) {
        let cx = context();
        let nodes = graph(&cx, &steps);
        let images = images(&cx);
        let mut map = ExprMap::default();
        for (name, c) in ["x", "y", "z"].iter().zip(&choice) {
            // Some symbols stay: an index past the images keeps the symbol.
            if let Some(v) = images.get(*c) {
                map.insert(cx.symbol(name), v.clone());
            }
        }
        let mut shared = Crawl::new(map.clone());
        for e in &nodes {
            let expected = tree_crawl(e, &map);
            prop_assert_eq!(msubs_native(e, &map).ok(), expected.clone().ok());
            match expected {
                Ok(expected) => {
                    prop_assert_eq!(shared.apply(e), Some(expected.clone()));
                    prop_assert_eq!(msubs(e, &map), Some(expected));
                }
                // A failing rebuild is declined, for the caller's own walk.
                Err(_) => prop_assert_eq!(msubs(e, &map), None),
            }
        }
    }
}

#[test]
fn substituting_zero_keeps_the_exact_arithmetic() {
    let cx = context();
    let (x, y) = (cx.symbol("x"), cx.symbol("y"));
    let zero_x: ExprMap<Expr> = [(x.clone(), cx.zero())].into_iter().collect();
    let inverse = cx.pow(&x, &cx.integer(-1)).unwrap();
    assert_eq!(msubs(&inverse, &zero_x), Some(cx.zoo()));
    let infinite = cx.mul([x.clone(), y.clone()]).unwrap();
    let map: ExprMap<Expr> = [(x.clone(), cx.zero()), (y.clone(), cx.oo())]
        .into_iter()
        .collect();
    assert_eq!(msubs(&infinite, &map), Some(cx.nan()));
    let map: ExprMap<Expr> = [(x, cx.zero()), (y, cx.nan())].into_iter().collect();
    assert_eq!(msubs(&infinite, &map), Some(cx.nan()));
}

/// An operating point names accelerations: `u(t).diff(t): 0` replaces the
/// derivative, which is otherwise kept as it is.
#[test]
fn derivative_keys_are_replaced_and_derivatives_kept() {
    let cx = context();
    let (t, x) = (cx.symbol("t"), cx.symbol("x"));
    let u = crate::function::FunctionHead::undefined("u", &[]).unwrap();
    let ut = cx.apply(&u, &[t.clone()]).unwrap();
    let du = cx
        .derivative(&ut, &[(t.clone(), cx.integer(1))], false)
        .unwrap();
    assert!(native_nodes(&du));
    let e = cx
        .add([cx.mul([x.clone(), du.clone()]).unwrap(), ut.clone()])
        .unwrap();
    let map: ExprMap<Expr> = [(du.clone(), cx.zero())].into_iter().collect();
    assert_eq!(msubs(&e, &map), Some(ut.clone()));
    // `u(t): 0` doesn't enter the derivative.
    let map: ExprMap<Expr> = [(ut, cx.zero())].into_iter().collect();
    assert_eq!(msubs(&e, &map), Some(cx.mul([x, du]).unwrap()));
}

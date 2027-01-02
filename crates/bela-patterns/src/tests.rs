use std::sync::Arc;

use bela_core::{Context, Expr, Node, Number, WildProperty};
use proptest::prelude::*;

use super::*;

fn var(c: &Context, name: &str) -> Expr {
    c.wild(name, &[], vec![], vec![]).unwrap()
}

#[derive(Debug)]
struct IsInteger;

impl WildProperty for IsInteger {
    fn id(&self) -> u64 {
        7
    }
    fn test(&self, e: &Expr) -> bool {
        matches!(e.node(), Node::Number(Number::Integer(_)))
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn first(p: &Expr, s: &Expr) -> Option<Bindings> {
    first_match(
        &Pattern::new(p.clone()).unwrap(),
        None,
        s,
        &mut Unrestricted,
        &Budget::new(100_000),
    )
    .unwrap()
}

fn value(b: &Bindings, v: &Expr) -> Expr {
    b.iter().find(|x| x.variable == *v).unwrap().value.clone()
}

fn replace(e: &Expr, rules: &[(Expr, Expr)], repeat: bool) -> bela_core::Result<Expr> {
    let rules: Vec<Rule> = rules
        .iter()
        .map(|(p, t)| {
            Rule::new(
                Pattern::new(p.clone()).unwrap(),
                Replacement::Template(t.clone()),
            )
        })
        .collect();
    replace_matching(
        e,
        &rules,
        Order::Postorder,
        repeat,
        &Budget::new(100_000),
        &mut Unrestricted,
        None,
    )
}

#[test]
fn a_variable_absorbs_the_other_terms_of_a_sum() {
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let (u, v) = (var(&c, "u"), var(&c, "v"));
    let b = first(&(&u + &v.sin()), &(&x + &y.sin() + &z)).unwrap();
    assert_eq!(value(&b, &u), &x + &z);
    assert_eq!(value(&b, &v), y);
}

#[test]
fn matching_is_never_algebraic() {
    let c = Context::new();
    let u = var(&c, "u");
    assert!(first(&(2 * &u), &c.int(4)).is_none());
    assert!(first(&u.powi(2), &c.symbol("x")).is_none());
}

#[test]
fn restrictions_are_checked_while_matching() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let n = c
        .wild(
            "n",
            &[],
            vec![],
            vec![Arc::new(IsInteger) as Arc<dyn WildProperty>],
        )
        .unwrap();
    let p = x.pow(&n);
    assert_eq!(value(&first(&p, &x.powi(3)).unwrap(), &n), c.int(3));
    assert!(first(&p, &x.pow(&y)).is_none());
    // A rejected binding continues the search: n skips y and takes 2.
    let u = var(&c, "u");
    let b = first(&(&u + &n), &(&y + 2)).unwrap();
    assert_eq!((value(&b, &u), value(&b, &n)), (y, c.int(2)));
}

#[test]
fn double_angle_template() {
    let c = Context::new();
    let x = c.symbol("x");
    let u = var(&c, "u");
    let out = replace(
        &(&(2 * &x).sin() + 1),
        &[((2 * &u).sin(), 2 * &u.sin() * &u.cos())],
        false,
    )
    .unwrap();
    assert_eq!(out, 2 * &x.sin() * &x.cos() + 1);
}

#[test]
fn pythagorean_rule_inside_a_larger_sum() {
    let c = Context::new();
    let (x, z) = (c.symbol("x"), c.symbol("z"));
    let u = var(&c, "u");
    let rule = (u.sin().powi(2) + u.cos().powi(2), c.one());
    let e = x.sin().powi(2) + x.cos().powi(2) + &z;
    assert_eq!(replace(&e, &[rule], false).unwrap(), &z + 1);
}

#[test]
fn repeat_reaches_a_fixed_point_and_reports_cycles() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let u = var(&c, "u");
    let e = (&x + &y).log();
    let unfold = ((&u + 1).log(), u.log());
    assert_eq!(
        replace(&(&x + 3).log(), std::slice::from_ref(&unfold), true),
        replace(&(&x + 3).log(), &[unfold], false)
    );
    let swap = [(x.clone(), y.clone()), (y.clone(), x.clone())];
    assert!(replace(&e, &swap, false).is_ok());
    let cycle = [(x.sin(), x.cos()), (x.cos(), x.sin())];
    assert!(replace(&x.sin(), &cycle, true).is_err());
}

#[test]
fn running_out_of_work_is_an_error_not_a_failed_match() {
    let c = Context::new();
    let syms: Vec<Expr> = (0..12).map(|i| c.symbol(&format!("x{i}"))).collect();
    let (u, v) = (var(&c, "u"), var(&c, "v"));
    let n = c
        .wild(
            "n",
            &[],
            vec![],
            vec![Arc::new(IsInteger) as Arc<dyn WildProperty>],
        )
        .unwrap();
    let subject = syms.iter().fold(c.zero(), |a, s| &a + s);
    // No term is an integer, so no match exists, after a large search.
    let pattern = Pattern::new(&u + &v + &n).unwrap();
    let r = first_match(
        &pattern,
        None,
        &subject,
        &mut Unrestricted,
        &Budget::new(50),
    );
    assert!(r.is_err());
}

/// Small expressions over x, y, z built from a seed.
fn expr(c: &Context, seed: &[u8]) -> Expr {
    let atoms = [
        c.symbol("x"),
        c.symbol("y"),
        c.symbol("z"),
        c.int(2),
        c.int(3),
    ];
    let mut stack: Vec<Expr> = Vec::new();
    for &b in seed {
        let e = match (b % 7, stack.len()) {
            (0..=2, _) | (_, 0) => atoms[(b / 7) as usize % atoms.len()].clone(),
            (3, _) => stack.pop().unwrap().sin(),
            (4, _) => stack.pop().unwrap().exp(),
            (5, n) if n >= 2 => {
                let a = stack.pop().unwrap();
                &stack.pop().unwrap() + &a
            }
            (_, n) if n >= 2 => {
                let a = stack.pop().unwrap();
                &stack.pop().unwrap() * &a
            }
            _ => stack.pop().unwrap().cos(),
        };
        stack.push(e);
    }
    stack.into_iter().fold(c.zero(), |a, e| &a + &e)
}

/// `e` with the subexpressions selected by `mask` (in preorder) replaced by
/// fresh pattern variables: a pattern that matches `e`.
fn generalize(c: &Context, e: &Expr, mask: &mut impl Iterator<Item = bool>, n: &mut usize) -> Expr {
    if mask.next().unwrap_or(false) {
        *n += 1;
        return var(c, &format!("v{n}"));
    }
    if e.args().is_empty() {
        return e.clone();
    }
    let args: Vec<Expr> = e.args().iter().map(|a| generalize(c, a, mask, n)).collect();
    c.rebuild(e.node(), args).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: proptest::test_runner::RngSeed::Fixed(424), ..Default::default() })]

    /// The bindings of a match, substituted into the pattern, rebuild the subject.
    #[test]
    fn match_bindings_rebuild_the_subject(seed in prop::collection::vec(any::<u8>(), 1..9), mask in prop::collection::vec(prop::bool::weighted(0.3), 0..40)) {
        bela_evalf::install();
        let c = Context::new();
        let e = expr(&c, &seed);
        let p = generalize(&c, &e, &mut mask.into_iter(), &mut 0);
        let pattern = Pattern::new(p.clone()).unwrap();
        let found = first_match(&pattern, None, &e, &mut Unrestricted, &Budget::new(1_000_000)).unwrap();
        // Generalizing can create a pattern that canonicalizes into a shape
        // the subject lacks (v1 + v2 -> one term); every match found must
        // still rebuild the subject.
        if let Some(b) = found {
            prop_assert_eq!(Pattern::instantiate(&p, &b).unwrap(), e);
        }
    }

    /// Commutative matching finds a match whenever some ordering of the
    /// subject's terms matches the pattern's terms in place.
    #[test]
    fn ac_matching_finds_a_match_when_a_permutation_does(heads in prop::collection::vec(0u8..4, 2..5), seeds in prop::collection::vec(prop::collection::vec(any::<u8>(), 1..4), 4)) {
        bela_evalf::install();
        let c = Context::new();
        let f = bela_core::function::FunctionHead::undefined("F", &[]).unwrap();
        let terms: Vec<Expr> = heads.iter().enumerate().map(|(i, h)| {
            let v = var(&c, &format!("u{}", i % 2));
            match h { 0 => v.sin(), 1 => v.cos(), 2 => v.exp(), _ => (&v + 1).log() }
        }).collect();
        let subject: Vec<Expr> = (0..terms.len()).map(|i| {
            let s = expr(&c, &seeds[i % seeds.len()]);
            match (heads[(i * 3 + 1) % heads.len()], i % 2) { (0, _) => s.sin(), (1, 0) => s.cos(), (2, _) => s.exp(), _ => (&s + 1).log() }
        }).collect();
        let sum = subject.iter().fold(c.zero(), |a, s| &a + s);
        let pattern_sum = terms.iter().fold(c.zero(), |a, s| &a + s);
        prop_assume!(sum.args().len() == subject.len() && pattern_sum.args().len() == terms.len());
        let items = sum.args().to_vec();
        let positional = Pattern::new(c.apply_(&f, pattern_sum.args().to_vec())).unwrap();
        let mut some_permutation = false;
        permutations(items.len(), &mut |perm| {
            let s = c.apply_(&f, perm.iter().map(|&i| items[i].clone()).collect());
            some_permutation |= first_match(&positional, None, &s, &mut Unrestricted, &Budget::new(1_000_000)).unwrap().is_some();
        });
        let ac = first_match(&Pattern::new(pattern_sum).unwrap(), None, &sum, &mut Unrestricted, &Budget::new(1_000_000)).unwrap();
        if some_permutation {
            prop_assert!(ac.is_some());
        }
    }
}

fn apply(c: &Context, name: &str, args: &[Expr]) -> Expr {
    let f = bela_core::function::FunctionHead::undefined(name, &[]).unwrap();
    c.apply_(&f, args.to_vec())
}

#[test]
fn a_run_takes_the_fewest_arguments_first() {
    let c = Context::new();
    let (xs, ys) = (var(&c, "xs"), var(&c, "ys"));
    let (rx, ry) = (run_marker(&c, &xs).unwrap(), run_marker(&c, &ys).unwrap());
    let ints: Vec<Expr> = [1, 0, 2, 0, 3].iter().map(|&i| c.int(i)).collect();
    let b = first(&apply(&c, "f", &[rx, c.int(0), ry]), &apply(&c, "f", &ints)).unwrap();
    assert_eq!(value(&b, &xs), c.tuple(&ints[..1]).unwrap());
    assert_eq!(value(&b, &ys), c.tuple(&ints[2..]).unwrap());
    assert!(b.iter().all(|x| x.run));
}

#[test]
fn a_run_splices_into_a_template() {
    let c = Context::new();
    let (a, b2, d) = (c.symbol("a"), c.symbol("b"), c.symbol("d"));
    let (first_var, rest) = (var(&c, "first"), var(&c, "rest"));
    let star = run_marker(&c, &rest).unwrap();
    let out = replace(
        &apply(&c, "f", &[a.clone(), b2.clone(), d.clone()]),
        &[(
            apply(&c, "f", &[first_var.clone(), star.clone()]),
            apply(&c, "g", &[star, first_var]),
        )],
        false,
    )
    .unwrap();
    assert_eq!(out, apply(&c, "g", &[b2, d, a]));
}

#[test]
fn an_ellipsis_matches_any_run_and_binds_nothing() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let p = apply(&c, "f", &[x.clone(), ellipsis(&c).unwrap()]);
    assert_eq!(first(&p, &apply(&c, "f", &[x.clone()])), Some(vec![]));
    assert!(first(&p, &apply(&c, "f", &[x.clone(), y.clone(), x.clone()])).is_some());
    assert!(first(&p, &apply(&c, "f", &[y.clone(), x.clone()])).is_none());
    let r = replace(&apply(&c, "f", &[x.clone()]), &[(p.clone(), p)], false);
    assert!(r.is_err(), "... cannot appear in a replacement");
}

#[test]
fn a_restriction_applies_to_each_argument_of_a_run() {
    let c = Context::new();
    let y = c.symbol("y");
    let n = c
        .wild(
            "n",
            &[],
            vec![],
            vec![Arc::new(IsInteger) as Arc<dyn WildProperty>],
        )
        .unwrap();
    let p = apply(&c, "f", &[run_marker(&c, &n).unwrap(), y.clone()]);
    let b = first(&p, &apply(&c, "f", &[c.int(1), c.int(2), y.clone()])).unwrap();
    assert_eq!(value(&b, &n), c.tuple(&[c.int(1), c.int(2)]).unwrap());
    assert!(first(&p, &apply(&c, "f", &[c.int(1), c.symbol("x"), y])).is_none());
}

#[test]
fn defaults_let_parts_of_a_pattern_be_missing() {
    let c = Context::new();
    let x = c.symbol("x");
    let one = || vec![default_property(c.one())];
    let a = c.wild("a", &[], vec![], one()).unwrap();
    let n = c.wild("n", &[], vec![], one()).unwrap();
    let p = &a * &x.pow(&n);
    for (subject, (want_a, want_n)) in [
        (x.clone(), (1, 1)),
        (3 * &x, (3, 1)),
        (x.powi(2), (1, 2)),
        (3 * &x.powi(2), (3, 2)),
    ] {
        let b = first(&p, &subject).unwrap();
        assert_eq!(value(&b, &a), c.int(want_a), "{subject}");
        assert_eq!(value(&b, &n), c.int(want_n), "{subject}");
        assert_eq!(Pattern::instantiate(&p, &b).unwrap(), subject);
    }
    assert!(first(&p, &c.symbol("y")).is_none());
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: proptest::test_runner::RngSeed::Fixed(425), ..Default::default() })]

    /// f(*u, s, *v) matches any f(...) containing s, and its bindings
    /// rebuild the subject; u takes the arguments before the first s.
    #[test]
    fn run_bindings_rebuild_the_subject(items in prop::collection::vec(0i64..4, 1..7), pick in 0usize..7) {
        let c = Context::new();
        let args: Vec<Expr> = items.iter().map(|&i| c.int(i)).collect();
        let s = args[pick % args.len()].clone();
        let (u, v) = (var(&c, "u"), var(&c, "v"));
        let p = apply(&c, "f", &[run_marker(&c, &u).unwrap(), s.clone(), run_marker(&c, &v).unwrap()]);
        let subject = apply(&c, "f", &args);
        let b = first(&p, &subject).unwrap();
        prop_assert_eq!(Pattern::instantiate(&p, &b).unwrap(), subject);
        let before = args.iter().position(|a| *a == s).unwrap();
        prop_assert_eq!(value(&b, &u), c.tuple(&args[..before]).unwrap());
    }
}

fn permutations(n: usize, f: &mut impl FnMut(&[usize])) {
    fn go(prefix: &mut Vec<usize>, n: usize, f: &mut impl FnMut(&[usize])) {
        if prefix.len() == n {
            return f(prefix);
        }
        for i in 0..n {
            if !prefix.contains(&i) {
                prefix.push(i);
                go(prefix, n, f);
                prefix.pop();
            }
        }
    }
    go(&mut Vec::new(), n, f);
}

/// Counts callback calls; the replacement doubles `u`, the condition
/// holds for nonnumbers.
#[derive(Default)]
struct Counting {
    calls: usize,
    conditions: usize,
}

impl Restrictions for Counting {
    fn call(&mut self, _: usize, _: &Expr, b: &Bindings) -> bela_core::Result<Expr> {
        self.calls += 1;
        Ok(2 * &b[0].value)
    }
    fn condition(&mut self, _: usize, _: &Expr, b: &Bindings) -> bela_core::Result<bool> {
        self.conditions += 1;
        Ok(b[0].value.as_number().is_none())
    }
}

#[test]
fn callbacks_run_once_per_distinct_match_and_conditions_continue_the_search() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let u = var(&c, "u");
    // sin(x) occurs three times (shared); sin(2) fails the condition.
    let e = x.sin() * y.sin().exp() + x.sin().powi(2) + (&x.sin() + 2).cos() + c.int(2).sin();
    let rule = Rule {
        pattern: Pattern::new(u.sin()).unwrap(),
        replacement: Replacement::Callback(0),
        condition: Some(Condition::Callback(0)),
    };
    let mut hooks = Counting::default();
    let out = replace_matching(
        &e,
        std::slice::from_ref(&rule),
        Order::Postorder,
        false,
        &Budget::new(100_000),
        &mut hooks,
        None,
    )
    .unwrap();
    let want = (2 * &x) * (2 * &y).exp() + (2 * &x).powi(2) + (2 * &x + 2).cos() + c.int(2).sin();
    assert_eq!(out, want);
    assert_eq!((hooks.calls, hooks.conditions), (2, 3));
}

#[test]
fn checked_rewrites_must_be_proved() {
    let c = Context::new();
    let x = c.symbol("x");
    let u = var(&c, "u");
    // (Proofs that need simplification need the engine installed: see the
    // Python tests.)
    let rules = |t: Expr| {
        vec![Rule::new(
            Pattern::new(u.sin().powi(2)).unwrap(),
            Replacement::Template(t),
        )]
    };
    let e = x.sin().powi(2) + c.one();
    let given = Assumptions::default();
    let run = |rules: &[Rule]| {
        replace_matching(
            &e,
            rules,
            Order::Postorder,
            false,
            &Budget::new(100_000),
            &mut Unrestricted,
            Some(&given),
        )
    };
    let same = rules(&u.sin() * &u.sin());
    assert_eq!(run(&same).unwrap(), e);
    let err = run(&rules(c.int(2))).unwrap_err().to_string();
    assert!(err.contains("rule 1"), "{err}");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, rng_seed: proptest::test_runner::RngSeed::Fixed(433), ..Default::default() })]

    /// At each place the first rule whose pattern matches wins: a rule set
    /// replaces the root as the first matching rule alone does.
    #[test]
    fn rule_sets_are_first_match_wins(picks in prop::collection::vec(0usize..5, 1..5), subject in 0usize..4) {
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let (u, v) = (var(&c, "u"), var(&c, "v"));
        let candidates = [
            (u.sin(), u.clone()),
            (x.sin(), y.clone()),
            (&u + &v, &u * &v),
            (u.exp(), c.int(2)),
            (u.clone(), c.int(7)),
        ];
        let subjects = [x.sin(), &x + &y, y.exp(), (&x + 1).sin()];
        let e = &subjects[subject];
        let rules: Vec<Rule> = picks.iter().map(|&i| Rule::new(Pattern::new(candidates[i].0.clone()).unwrap(), Replacement::Template(candidates[i].1.clone()))).collect();
        let run = |rules: &[Rule]| replace_matching(e, rules, Order::Preorder, false, &Budget::new(100_000), &mut Unrestricted, None).unwrap();
        let first = rules.iter().position(|r| first_match(&r.pattern, None, e, &mut Unrestricted, &Budget::new(100_000)).unwrap().is_some());
        if let Some(i) = first {
            prop_assert_eq!(run(&rules), run(&rules[i..=i]));
        }
    }
}

#[test]
fn logical_connectives_sets_and_extrema_match_in_any_order() {
    use bela_core::Compound;
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let u = var(&c, "u");
    let logic = |k, args: &[&Expr]| {
        c.logic_rebuild(k, args.iter().map(|&a| a.clone()).collect())
            .unwrap()
    };
    let set = |k, args: &[&Expr]| c.set_raw(k, args.iter().map(|&a| a.clone()).collect());
    // Associative heads: one variable takes several arguments.
    for k in [Compound::And, Compound::Or, Compound::Xor] {
        let b = first(&logic(k, &[&u, &x]), &logic(k, &[&y, &x, &z])).unwrap();
        assert_eq!(value(&b, &u), logic(k, &[&y, &z]), "{k:?}");
    }
    // (Minimum and maximum need the engine installed: see the Python tests.)
    // Not associative: each pattern argument takes exactly one.
    let pair = set(Compound::FiniteSet, &[&u, &x]);
    assert_eq!(
        value(
            &first(&pair, &set(Compound::FiniteSet, &[&x, &y])).unwrap(),
            &u
        ),
        y
    );
    assert!(first(&pair, &set(Compound::FiniteSet, &[&x, &y, &z])).is_none());
    let equivalent = |args: &[&Expr]| {
        c.equivalent(args.iter().map(|&a| a.clone()).collect())
            .unwrap()
    };
    assert_eq!(
        value(
            &first(&equivalent(&[&u, &x]), &equivalent(&[&y, &x])).unwrap(),
            &u
        ),
        y
    );
    assert!(first(&equivalent(&[&u, &x]), &equivalent(&[&x, &y, &z])).is_none());
}

#[test]
fn heads_given_the_wrong_number_of_arguments_never_panic() {
    use bela_core::Func;
    let c = Context::new();
    let (x, a, b2) = (c.symbol("x"), c.symbol("a"), c.symbol("b"));
    // A default cannot drop an argument atan2 needs: the match is skipped.
    let v = c
        .wild("v", &[], vec![], vec![default_property(c.one())])
        .unwrap();
    let p = c.func(Func::Atan2, &[var(&c, "u"), v]).unwrap();
    assert!(first(&p, &x).is_none());
    // A run splicing two arguments into sin raises.
    let rest = var(&c, "rest");
    let star = run_marker(&c, &rest).unwrap();
    let out = replace(
        &apply(&c, "f", &[a, b2]),
        &[(
            apply(&c, "f", &[star.clone()]),
            c.func(Func::Sin, &[star]).unwrap(),
        )],
        false,
    );
    assert!(out.unwrap_err().to_string().contains("does not take"));
}

#[test]
fn every_group_a_variable_tries_costs_work() {
    let c = Context::new();
    let integer = || vec![Arc::new(IsInteger) as Arc<dyn WildProperty>];
    let n = c.wild("n", &[], vec![], integer()).unwrap();
    let m = c.wild("m", &[], vec![], integer()).unwrap();
    let terms: Vec<Expr> = (0..16).map(|i| c.symbol(&format!("t{i}"))).collect();
    let subject = c.add(terms).unwrap();
    let pattern = Pattern::new(&n + &m).unwrap();
    let budget = Budget::new(1_000);
    let found = first_match(&pattern, None, &subject, &mut Unrestricted, &budget);
    assert!(found.is_err() && budget.exhausted());
}

#[test]
fn a_run_under_a_commutative_head_binds_its_arguments() {
    let c = Context::new();
    let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
    let rest = var(&c, "rest");
    let star = run_marker(&c, &rest).unwrap();
    let p = c.add(vec![x.clone(), star.clone()]).unwrap();
    let b = first(&p, &(&x + &y + &z)).unwrap();
    assert_eq!(value(&b, &rest), c.tuple(&[y.clone(), z.clone()]).unwrap());
    // One remaining term is a run of one.
    let b = first(&p, &(&x + &y)).unwrap();
    assert_eq!(value(&b, &rest), c.tuple(&[y.clone()]).unwrap());
    let out = replace(&(&x + &y + &z), &[(p, apply(&c, "g", &[star]))], false).unwrap();
    assert_eq!(out, apply(&c, "g", &[y, z]));
}

#[test]
fn a_shared_binder_is_rewritten_once() {
    // A chain of sums that doubles in size at each level: opening binders
    // must not write the sharing out.
    let c = Context::new();
    let (x, y, one) = (c.symbol("x"), c.symbol("y"), c.int(1));
    let chain = |leaf: &Expr| {
        (0..60).fold(leaf.clone(), |e, _| {
            let sum = c.sum1(&(&e * &x), &x, &one, &c.int(3)).unwrap();
            &sum * &(&sum + 1)
        })
    };
    let out = replace(
        &chain(&y),
        &[(y.clone(), c.int(2)), (x.clone(), c.int(5))],
        false,
    )
    .unwrap();
    assert_eq!(out, chain(&c.int(2)));
}

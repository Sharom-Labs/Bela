//! Source-only regressions for the combined phase-2 gate; not run during prep.
use bela_core::rewrite::Target;
use bela_core::{Compound, Context, Func, Node, Special};

fn context() -> Context {
    bela_engine::install_all();
    Context::new()
}

#[test]
fn factorial_and_exact_cosine_recipes_move_together() {
    let c = context();
    let x = c.symbol("x");
    let factorial = c.rw_func_raw(Func::Factorial, &x);
    let expected = c.func_(Func::Gamma, vec![c.add_(vec![x, c.one()])]);
    assert_eq!(
        c.rewrite(&factorial, Target::Gamma { piecewise: true })
            .unwrap(),
        expected
    );
    let angle = c.div_(&c.special(Special::Pi), &c.int(5));
    let cosine = c.rw_func_raw(Func::Cos, &angle);
    let expected = c.div_(
        &c.add_(vec![c.pow_(&c.int(5), &c.half()), c.one()]),
        &c.int(4),
    );
    assert_eq!(c.rewrite(&cosine, Target::Sqrt).unwrap(), expected);
}

#[test]
fn installed_nnf_keeps_negation_and_simplification_semantics() {
    let c = context();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let implies = c.intern(Node::Compound(
        Compound::Implies,
        vec![x.clone(), y.clone()].into(),
    ));
    let expected = c.and_or(false, vec![c.not(&x).unwrap(), y]).unwrap();
    assert_eq!(c.to_nnf(&implies).unwrap(), expected);
    let contradiction = c.intern(Node::Compound(
        Compound::And,
        vec![x.clone(), c.not(&x).unwrap()].into(),
    ));
    assert_eq!(
        c.to_nnf_opt(&contradiction, true).unwrap(),
        c.boolean(false)
    );
    assert_eq!(c.to_nnf(&c.int(7)).unwrap(), c.int(7));
}

//! Set constructors in parsed text build their objects through the engine
//! (moved from the kernel's `parsing::sympy` unit tests: the parser builds
//! some of them through the by-name API).
use bela_core::{Compound, Context, Node};
use bela_parsing::sympy::parse_expr;
#[allow(unused_imports)]
use bela_sets::prelude::*;

#[test]
fn set_constructor_inputs_use_engine_kernels_without_new_frozen_dispatch_names() {
    bela_logic::install();
    bela_sets::install();
    bela_parsing::sympy::install();
    bela_core::ext::by_name::register(bela_api::call);
    let c = Context::new();
    assert_eq!(
        parse_expr(&c, "Tuple(x, y)").unwrap(),
        c.tuple_(vec![c.symbol("x"), c.symbol("y")])
    );
    for (source, kind) in [
        ("ConditionSet(x, x**2 > 1, Reals)", Compound::ConditionSet),
        ("Contains(x, Integers)", Compound::Contains),
        (
            "ProductSet(FiniteSet(1, 2), Interval(0, 1))",
            Compound::ProductSet,
        ),
    ] {
        let parsed = parse_expr(&c, source).unwrap();
        assert!(matches!(parsed.node(), Node::Compound(k, _) if *k == kind));
        let rebuilt = c.set_new(kind, parsed.args().to_vec(), true).unwrap();
        assert_eq!(rebuilt, parsed);
    }
}

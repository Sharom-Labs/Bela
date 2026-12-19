//! Protocol defaults are tested with a real registered owner.
use bela_core::assume::Fact;
use bela_core::ext::codegen_functions::*;
use bela_core::ext::simplify::SimplifyOpts;
use bela_core::rewrite::Target;
use bela_core::{Context, Func};

struct NoRules;
impl CodegenFunctions for NoRules {}

#[test]
fn defaults_do_not_invent_class_rules() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let args = [x];
    let e = c.func_(Func::Expm1, args.to_vec());
    let methods = NoRules;
    assert_eq!(methods.eval(&c, Func::Expm1, &args), None);
    assert_eq!(methods.fdiff(&c, &e, Func::Expm1, &args, 0), None);
    assert_eq!(methods.fact(&c, Func::Expm1, &args, Fact::Real), None);
    assert_eq!(methods.expand_func(&c, Func::Expm1, &args), None);
    assert_eq!(
        methods
            .rewrite(&c, Func::Expm1, &args, Target::Exp)
            .unwrap(),
        None
    );
    assert_eq!(methods.rewrite_for_evalf(&c, Func::Expm1, &args), None);
    assert_eq!(
        methods
            .simplify(&c, Func::Expm1, &args, SimplifyOpts::default())
            .unwrap(),
        e,
    );
    assert!(bela_core::take_pending_error().is_none());
}

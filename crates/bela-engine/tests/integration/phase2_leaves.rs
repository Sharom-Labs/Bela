//! No-build prep regressions: executed only by the combined coordinator gate.
use bela_codegen::prelude::CseDiffContext as _;
#[allow(unused_imports)]
use bela_codegen::prelude::*;
use bela_core::assume::Fact;
use bela_core::build::evalf::EvalfOptions;
use bela_core::build::simplify_settings::SimplifyOpts;
use bela_core::ext::codegen_functions;
use bela_core::rewrite::Target;
use bela_core::{Context, Error, Func};
use bela_special::prelude::BsplinesContext as _;
#[allow(unused_imports)]
use bela_special::prelude::*;

#[test]
fn codegen_function_routes_preserve_class_methods() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let args = [x.clone()];
    let methods = codegen_functions::rules();
    assert_eq!(c.func_(Func::Expm1, vec![c.zero()]), c.zero());
    let e = c.func_(Func::Expm1, args.to_vec());
    let exp = c.func_(Func::Exp, args.to_vec());
    let expanded = c.sub_(&exp, &c.one());
    assert_eq!(c.function_fdiff(&e, 0).unwrap(), exp);
    assert_eq!(c.expand_func(&e, false).unwrap(), expanded);
    assert_eq!(
        methods
            .rewrite(&c, Func::Expm1, &args, Target::Exp)
            .unwrap(),
        Some(expanded),
    );
    assert_eq!(methods.fact(&c, Func::Expm1, &args, Fact::Real), Some(None));
    assert_eq!(
        methods.fact(&c, Func::Expm1, &[c.zero()], Fact::Real),
        Some(Some(true)),
    );
    // Main's codegen_fns::fact explicitly handles BooleanFunctions as unknown.
    assert_eq!(methods.fact(&c, Func::Isnan, &args, Fact::Real), Some(None));

    let a = [c.zero(), c.zero()];
    let logarithm = c.func_(Func::Log, vec![c.int(2)]);
    assert_eq!(
        methods.rewrite_for_evalf(&c, Func::Logaddexp, &a),
        Some(logarithm.clone()),
    );
    let value = c.func_(Func::Logaddexp, a.to_vec());
    // Keep Function._eval_evalf's existing binary-precision-as-digits policy.
    assert_eq!(
        c.eval_evalf(&value, 40),
        Some(c.evalf(&logarithm, 40, &EvalfOptions::default()).unwrap()),
    );
    assert_eq!(
        methods
            .simplify(&c, Func::Expm1, &args, SimplifyOpts::default())
            .unwrap(),
        e,
    );
    assert!(matches!(
        methods.rewrite(&c, Func::Hypot, &[x.clone(), x], Target::Pow),
        Err(Error::Type(_)),
    ));
}

#[test]
fn bspline_basis_and_interpolation_keep_endpoints() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let knots = [c.zero(), c.one()];
    let b = c.bspline_basis(0, &knots, 0, &x).unwrap();
    assert_eq!(c.subs_(&b, &x, &c.zero()).unwrap(), c.one());
    assert_eq!(c.subs_(&b, &x, &c.int(2)).unwrap(), c.zero());
    assert_eq!(c.bspline_basis_set(0, &knots, &x).unwrap(), vec![b]);
    assert!(c.bspline_basis(-1, &knots, 0, &x).is_err());
    let spline = c
        .interpolating_spline(&c.one(), &x, &knots, &knots)
        .unwrap();
    assert_eq!(c.subs_(&spline, &x, &c.zero()).unwrap(), c.zero());
    assert_eq!(c.subs_(&spline, &x, &c.one()).unwrap(), c.one());
}

#[test]
fn cse_forward_jacobian_substitutes_replacement_dependencies() {
    bela_engine::install_all();
    let c = Context::new();
    let x = c.symbol("x");
    let t = c.symbol("t");
    let replacements = [(t.clone(), c.pow_(&x, &c.int(2)))];
    let reduced = [c.pow_(&t, &c.int(2))];
    let f = c
        .forward_jacobian_cse(&replacements, &reduced, &[x.clone()])
        .unwrap();
    let rows = c.forward_jacobian_substitute(&f).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 1);
    assert_eq!(c.subs_(&rows[0][0], &x, &c.int(3)).unwrap(), c.int(108));
    let (reps, red) = c
        .remove_cse_from_derivative(&replacements, &[reduced.to_vec()])
        .unwrap();
    assert_eq!(reps, replacements.to_vec());
    assert_eq!(red, vec![reduced.to_vec()]);
}

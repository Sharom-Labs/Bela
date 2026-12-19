use crate::{Ctx, NativeHost, Value, bind, find};
use bela_core::raw::FunctionRef;
use bela_core::{
    Compound, Context,
    assume::{Fact, ask},
};

#[test]
fn test_declare_function() {
    bela_engine::install_all();
    let c = Context::global();
    let cx = Ctx::new(c, &NativeHost);
    let op = find("native.Function").unwrap();
    let bound = bind(
        op,
        vec![Value::str("f")],
        [("codomain", Value::Expr(c.set_singleton(Compound::Integers)))],
    )
    .unwrap();
    let Value::Function(FunctionRef::Head(f)) = op.run(&cx, &bound).unwrap() else {
        panic!("expected a function head")
    };
    assert_eq!(
        ask(&c.apply(&f, &[c.one()]).unwrap(), Fact::Integer),
        Some(true)
    );
    let i = c.special(bela_core::Special::ImaginaryUnit);
    assert!(c.apply(&f, std::slice::from_ref(&i)).is_err());
    assert!(c.apply_unevaluated(&f, &[i]).is_err());
}

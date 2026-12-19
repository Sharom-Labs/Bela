//! Public paths must not change when private implementation modules move.
use bela_api::objects::{
    ArrayValue, CallableValue, IteratorValue, KnowledgeBaseValue, MatrixValue, NativeCallable,
    Object, Value, iter_value, next_value,
};
use bela_api::prelude::RootContext;
use bela_api::{Kwargs, SatModels, call, names};

#[test]
fn public_api_and_object_paths_remain_available() {
    let _ = (call, names, iter_value, next_value);
    let _ = std::mem::size_of::<(
        Value,
        Object,
        ArrayValue,
        MatrixValue,
        CallableValue,
        IteratorValue,
        KnowledgeBaseValue,
        SatModels,
        Kwargs<'static>,
    )>();
    fn native_callable_path(_: &dyn NativeCallable) {}
    let _ = native_callable_path;
    fn prelude_path<T: RootContext>() {}
    let _ = prelude_path::<bela_core::Context>;
    let c = bela_core::Context::new();
    let expression: bela_core::Expr = c.symbol("x");
    let result: bela_core::Result<bela_core::Expr> = Ok(expression);
    assert!(result.is_ok());
}

//! Source vector symbol queries over existing matrix and mechanics operations.
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
fn free_symbols(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = attr::call(c, &a.value(0), "to_matrix", vec![a.value(1)])?;
    attr::get(c, &matrix, "free_symbols")
}
fn free_dynamicsymbols(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.physics.mechanics.functions",
        "find_dynamicsymbols",
        Value::Builtin("_vector_find55"),
    )?;
    let positional = vec![a.value(0)];
    let keywords = vec![("reference_frame".to_string(), a.value(1))];
    if matches!(function, Value::Builtin("_vector_find55")) {
        let op = &super::symsys_symbols52::FIND;
        return op.run(c, &crate::bind(op, positional, keywords)?);
    }
    base::construct(c, &function, positional, keywords)
}
macro_rules! query {
    ($id:ident,$name:literal,$kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!("Vector.", $name),
            concat!("sympy.physics.vector.vector.Vector.", $name),
            "PhysicsVector",
            &[pos("self", Ty::Any), pos("reference_frame", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
query!(FREE_SYMBOLS, "free_symbols", free_symbols);
query!(
    FREE_DYNAMICSYMBOLS,
    "free_dynamicsymbols",
    free_dynamicsymbols
);
crate::register_ops! {FREE_SYMBOLS,FREE_DYNAMICSYMBOLS}

//! Shared legacy codegen projections and pointer validation.
use crate::{Ctx, Result, Value};
use crate::op::{Op, Ty, pos};
use bela_codegen::{legacy, block};
use super::codegen_ast_tier2::arguments::{NativeEnv, argument};

fn property(c: &Ctx<'_>, ty: &Value, name: &Value) -> Result<Value> {
    let ty = c.convert(ty)?;
    let result = legacy::type_property(c.core, &ty, &c.string(name, "name")?);
    NativeEnv::new(c).finish(result)
}
pub static PROPERTY: Op = Op::function("_slim_vc1_codegen_type_property", "sympy_bela._runtime._slim_vc1_codegen_type_property", &[pos("type", Ty::Any), pos("name", Ty::Str)], Ty::Expr,
    |c, a| property(c, &a.value(0), &a.value(1))).borrow_objects();
pub static FREE_SYMBOLS: Op = Op::function("_slim_vc1_codegen_block_free_symbols", "sympy_bela._runtime._slim_vc1_codegen_block_free_symbols", &[pos("block", Ty::Any)], Ty::Any,
    |c, a| Ok(Value::Set(legacy::block_free_symbols(c.core, &c.convert(&a.value(0))?).into_iter().map(Value::Expr).collect()))).borrow_objects();
pub static BLOCK_SIDES: Op = Op::function("_slim_vc1_codegen_block_sides", "sympy_bela._runtime._slim_vc1_codegen_block_sides", &[pos("block", Ty::Any)], Ty::Any,
    |c, a| { let value = c.convert(&a.value(0))?; Ok(Value::Tuple(vec![Value::Expr(block::left_hand_sides(c.core, &value)), Value::Expr(block::right_hand_sides(c.core, &value))])) }).borrow_objects();
pub static POINTER: Op = Op::function("_slim_vc1_codegen_pointer_getitem", "sympy_bela._runtime._slim_vc1_codegen_pointer_getitem", &[pos("pointer", Ty::Any), pos("key", Ty::Any)], Ty::Expr,
    |c, a| {
        let symbol = legacy::pointer_symbol(&c.convert(&a.value(0))?)?;
        let key = argument(c, &a.value(1))?;
        let env = NativeEnv::new(c);
        env.finish(legacy::pointer_element(c.core, symbol, key, &env))
    }).borrow_objects();
crate::register_ops! { PROPERTY, FREE_SYMBOLS, BLOCK_SIDES, POINTER }

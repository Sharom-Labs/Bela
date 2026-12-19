//! Deprecated translator helpers. All offsets are Unicode character indices.
use crate::{Ctx, Result, NativeError, Value};
use crate::op::{Op, Ty, pos};
use bela_parsing::mathematica::legacy::{self, ArgumentError};

pub fn get_arguments(c: &Ctx<'_>, source: &str, end: usize) -> Result<(Vec<String>, usize)> {
    legacy::get_args(source, end).map_err(|error| match error {
        ArgumentError::Core(error) => error.into(),
        ArgumentError::UnboundIndex => NativeError::raised(c, "builtins", "UnboundLocalError", vec![Value::str("cannot access local variable 'i' where it is not associated with a value")]),
    })
}
pub static CHECK_INPUT: Op = Op::function("_slim_vc1_mma_check_input", "sympy_bela._runtime._slim_vc1_mma_check_input",
    &[pos("source", Ty::Str)], Ty::Any, |c, a| {
        legacy::check_input(&c.string(&a.value(0), "source")?)?;
        Ok(Value::None)
    });
pub static GET_ARGS: Op = Op::function("_slim_vc1_mma_get_args", "sympy_bela._runtime._slim_vc1_mma_get_args",
    &[pos("source", Ty::Str), pos("matched_end", Ty::Int)], Ty::Any, |c, a| {
        let source = c.string(&a.value(0), "source")?;
        let end = usize::try_from(c.index(&a.value(1), "matched_end")?).map_err(|_| NativeError::raised(c, "builtins", "OverflowError", vec![Value::str("can't convert negative int to unsigned")]))?;
        let (args, end) = get_arguments(c, &source, end)?;
        Ok(Value::Tuple(vec![Value::List(args.iter().map(|value| Value::str(value)).collect()), Value::int(end as i64)]))
    });
pub static CLASS_TEMPLATES: Op = Op::function("_slim_vc1_mma_class_templates", "sympy_bela._runtime._slim_vc1_mma_class_templates",
    &[], Ty::Any, |_, _| Ok(Value::Dict(legacy::class_templates().into_iter().map(|(key, value)| (Value::str(&key), Value::str(&value))).collect())));
crate::register_ops! { CHECK_INPUT, GET_ARGS, CLASS_TEMPLATES }

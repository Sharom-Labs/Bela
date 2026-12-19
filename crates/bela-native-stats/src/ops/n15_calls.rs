// native-module: private
//! Cold integration with the existing raw domain operator fallback.
use crate::{Ctx, Op, Result, Value};
use std::sync::OnceLock;

pub(crate) fn add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    let op = OP.get_or_init(|| crate::ops::find("Domain.add").expect("registered Domain.add"));
    // No domain receiver: the existing kernel takes its raw arithmetic fallback.
    let args = crate::bind(
        op,
        vec![Value::None, a.clone(), b.clone()],
        Vec::<(&str, Value)>::new(),
    )?;
    (op.kernel)(c, &args)
}

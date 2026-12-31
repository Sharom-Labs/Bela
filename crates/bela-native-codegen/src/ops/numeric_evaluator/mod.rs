//! Shared public compilation operation. Array transport belongs to the adapters.
use crate::{
    Ctx, Result, Value,
    op::{Lit, Op, Ty, opt, pos},
    payload::{Exposure, PayloadSpec, PayloadType, ValueFlags, ValueProtocols},
};
use std::sync::Arc;
use bela_eval::Program;

const NAME: &str = "NumericProgram";
const TEXT: &str = "<sympy_bela.ext.NumericProgram>";
static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::EMPTY,
    type_name: |_| NAME,
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 0,
    render: |_, _, _| Ok(TEXT.into()),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: None,
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
pub static NUMERIC: PayloadType<Program> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "sympy_bela.ext.NumericProgram",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: |_, _| Ok(TEXT.into()),
    debug: |_, f| f.write_str(TEXT),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some(NAME),
});

fn expressions(c: &Ctx<'_>, value: Value) -> Result<Vec<bela_core::Expr>> {
    match value {
        Value::List(items) | Value::Tuple(items) => {
            items.iter().map(|v| c.sympify_expr(v)).collect()
        }
        _ => Err(bela_core::Error::Type("expected a list or tuple of expressions".into()).into()),
    }
}

pub static COMPILE_NUMERIC: Op = Op::function(
    "compile_numeric",
    "sympy_bela.ext.compile_numeric",
    &[
        pos("inputs", Ty::Any),
        pos("outputs", Ty::Any),
        opt("any_function", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let inputs = expressions(c, a.value(0))?;
        let outputs = expressions(c, a.value(1))?;
        let compile = if a.truthy(c, 2)? {
            Program::compile_any
        } else {
            Program::compile
        };
        Ok(NUMERIC.value(Arc::new(compile(&inputs, &outputs)?)))
    },
);
crate::register_ops! { COMPILE_NUMERIC }

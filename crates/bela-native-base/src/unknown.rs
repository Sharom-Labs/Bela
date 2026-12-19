//! `Unknown`: the engine's answer when a question cannot be decided (a
//! three-valued `ask`, a function domain the engine cannot analyse). Every
//! adapter shows the same value: Python as `sympy_bela.ext.native.Unknown`, C as
//! `BELA_VAL_UNKNOWN`. Using it as a truth value raises, naming what could
//! not be decided, so an undecided fact never silently takes the `else`
//! branch (native API design, `ask`).

use std::sync::Arc;

use bela_core::Error;

use crate::payload::{
    Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Ctx, Result, Value};

/// The C value kind of `Unknown` (`BELA_VAL_UNKNOWN`).
pub const C_KIND: u32 = 324;

/// What could not be decided, and the hint for a fallback.
#[derive(Debug)]
pub struct Unknown {
    /// The undecided question, as shown in the error (`"x > 0"`).
    pub question: String,
    /// How to state a fallback, appended to the error when given.
    pub hint: Option<String>,
}

fn unknown(p: &Payload) -> &Unknown {
    UNKNOWN.borrow(p).expect("Unknown descriptor")
}

fn no_truth(p: &Payload) -> Result<bool> {
    let u = unknown(p);
    let mut message = format!("cannot decide {}", u.question);
    if let Some(hint) = &u.hint {
        message.push_str("; ");
        message.push_str(hint);
    }
    Err(Error::Type(message).into())
}

fn render(_: &Payload, _: Render) -> Result<String> {
    Ok("Unknown".into())
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "Unknown",
    class: |_| None,
    identity: |p| Some(unknown(p) as *const Unknown as usize),
    c_kind: |_| C_KIND,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: Some(|p, _: &Ctx<'_>| no_truth(p)),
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

pub static UNKNOWN: PayloadType<Unknown> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.Unknown",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| std::fmt::Debug::fmt(unknown(p), f),
    legacy_expr: |_| None,
    legacy_truth: Some(no_truth),
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("Unknown"),
});

/// The `Unknown` answer to `question`; `hint` says how to state a fallback.
pub fn value(question: impl Into<String>, hint: Option<&str>) -> Value {
    UNKNOWN.value(Arc::new(Unknown {
        question: question.into(),
        hint: hint.map(str::to_owned),
    }))
}

/// Whether `v` is the `Unknown` value.
pub fn is_unknown(v: &Value) -> bool {
    UNKNOWN.get(v).is_some()
}

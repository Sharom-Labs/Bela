//! A private probe class for the numeric and sequence protocols lane C's
//! numberfield family needs on native instances (contract A6.5, G18+):
//! `-x`, `x // y`, `reversed(x)` through `__len__`/`__getitem__`, and
//! `x(*args, **kwargs)` returning its own result. Not a SymPy class.
use crate::object::class::ClassSpec;
use crate::op::{Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { PROBE_NEG, PROBE_FLOORDIV, PROBE_LEN, PROBE_GETITEM, PROBE_CALL, PROBE_INPLACE_ADD, }
crate::register_classes! { PROTOCOL_PROBE, }

pub static PROTOCOL_PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.ProtocolProbe",
    name: "ProtocolProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[
        &PROBE_NEG,
        &PROBE_FLOORDIV,
        &PROBE_LEN,
        &PROBE_GETITEM,
        &PROBE_CALL,
    ],
};

macro_rules! probe {
    ($id:ident, $name:literal, [$($p:expr),*], $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("ProtocolProbe.", $name),
            concat!("sympy_bela._probes.ProtocolProbe.", $name),
            "ProtocolProbe",
            &[$($p),*],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

probe!(
    PROBE_NEG,
    "__neg__",
    [pos("self", Ty::Any)],
    |_, a: &Args| Ok(Value::Tuple(vec![Value::str("neg"), a.value(0)]))
);
probe!(
    PROBE_FLOORDIV,
    "__floordiv__",
    [pos("self", Ty::Any), pos("other", Ty::Any)],
    |_, a: &Args| Ok(Value::Tuple(vec![Value::str("floordiv"), a.value(1)]))
);
probe!(PROBE_LEN, "__len__", [pos("self", Ty::Any)], |_, _| Ok(
    Value::int(3)
));
probe!(
    PROBE_GETITEM,
    "__getitem__",
    [pos("self", Ty::Any), pos("i", Ty::Any)],
    getitem
);
probe!(
    PROBE_CALL,
    "__call__",
    [
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs")
    ],
    |_, a: &Args| {
        let kwargs = a
            .varkw
            .iter()
            .map(|(k, v)| Value::Tuple(vec![Value::str(k), v.clone()]))
            .collect();
        Ok(Value::Tuple(vec![
            a.value(0),
            Value::Tuple(a.varargs.clone()),
            Value::Tuple(kwargs),
        ]))
    }
);

/// `"abc"[i]`, raising `IndexError` past the end as a sequence does.
pub fn getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let i = c.index(&a.value(1), "index")?;
    match "abc".chars().nth(i as usize) {
        Some(ch) if i >= 0 => Ok(Value::str(&ch.to_string())),
        _ => Err(bela_core::Error::Index("probe index out of range".into()).into()),
    }
}

/// Exercise the already-declared raw inplace service through either adapter.
/// This is an internal protocol probe, not a public mathematical operation.
pub static PROBE_INPLACE_ADD: Op = Op::function(
    "_probe_inplace_add",
    "sympy_bela._runtime._probe_inplace_add",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| match c.host.inplace_operator("+", &a.value(0), &a.value(1))? {
        Some(value) => Ok(value),
        None => crate::raw_ops::binary(c, crate::Arith::Add, &a.value(0), &a.value(1)),
    },
)
.borrow_objects();

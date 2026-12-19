//! Python compatibility dialect: live delegation on mutable coset tables.
//! The mathematical operations being delegated to already use the Rust owner.
use crate::object::attr;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

macro_rules! method {
    ($id:ident, $name:literal, [$($parameter:expr),*], $kernel:ident) => {
        pub static $id: Op = Op::method(
            concat!("CosetTable.", $name),
            concat!("sympy.combinatorics.coset_table.CosetTable.", $name),
            "CosetTable", &[pos("self", Ty::Any), $($parameter),*], Ty::Any, $kernel,
        ).borrow_objects();
    };
}
method!(
    MODIFIED_DEFINE,
    "modified_define",
    [pos("alpha", Ty::Any), pos("x", Ty::Any)],
    define
);
method!(
    MODIFIED_SCAN,
    "modified_scan",
    [
        pos("alpha", Ty::Any),
        pos("w", Ty::Any),
        pos("y", Ty::Any),
        opt("fill", Ty::Any, Lit::Bool(false))
    ],
    scan
);
method!(
    MODIFIED_FILL,
    "modified_scan_and_fill",
    [pos("alpha", Ty::Any), pos("w", Ty::Any), pos("y", Ty::Any)],
    fill
);
method!(
    MODIFIED_MERGE,
    "modified_merge",
    [
        pos("k", Ty::Any),
        pos("lamda", Ty::Any),
        pos("w", Ty::Any),
        pos("q", Ty::Any)
    ],
    merge
);
method!(
    MODIFIED_COINCIDENCE,
    "modified_coincidence",
    [
        pos("alpha", Ty::Any),
        pos("beta", Ty::Any),
        pos("w", Ty::Any)
    ],
    coincidence
);
crate::register_ops! { MODIFIED_DEFINE, MODIFIED_SCAN, MODIFIED_FILL, MODIFIED_MERGE, MODIFIED_COINCIDENCE, }

fn delegate(
    c: &Ctx<'_>,
    a: &Args,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    attr::call_kw(c, &a.value(0), name, args, kwargs)?;
    // Every source helper deliberately discards the delegated return value.
    Ok(Value::None)
}
fn define(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    delegate(
        c,
        a,
        "define",
        vec![a.value(1), a.value(2)],
        vec![("modified".into(), Value::Bool(true))],
    )
}
fn scan(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    delegate(
        c,
        a,
        "scan",
        vec![a.value(1), a.value(2)],
        vec![
            ("y".into(), a.value(3)),
            ("fill".into(), a.value(4)),
            ("modified".into(), Value::Bool(true)),
        ],
    )
}
fn fill(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    delegate(
        c,
        a,
        "modified_scan",
        vec![a.value(1), a.value(2), a.value(3)],
        vec![("fill".into(), Value::Bool(true))],
    )
}
fn merge(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    delegate(
        c,
        a,
        "merge",
        vec![a.value(1), a.value(2), a.value(4)],
        vec![
            ("w".into(), a.value(3)),
            ("modified".into(), Value::Bool(true)),
        ],
    )
}
fn coincidence(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    delegate(
        c,
        a,
        "coincidence",
        vec![a.value(1), a.value(2)],
        vec![
            ("w".into(), a.value(3)),
            ("modified".into(), Value::Bool(true)),
        ],
    )
}

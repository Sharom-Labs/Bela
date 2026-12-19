//! Live Bessel derivative tables, shared by Python and C.
use crate::object::{attr, base, class::ClassSpec, dict, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Func, raw::FunctionRef};

const MODULE: &str = "sympy.integrals.heurisch";
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.integrals.heurisch.BesselTable",
    name: "BesselTable",
    module: MODULE,
    properties: &[],
    methods: &[&INIT, &CREATE, &HAS, &DIFFS],
};
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, CREATE, HAS, DIFFS, }

pub static INIT: Op = Op::method(
    "BesselTable.__init__",
    "sympy.integrals.heurisch.BesselTable.__init__",
    "BesselTable",
    &[pos("self", Ty::Any)],
    Ty::Any,
    initialize,
)
.borrow_objects();
fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(
        c,
        &this,
        "table",
        Value::Shared(dict::new(dict::Flavor::Dict).object()),
    )?;
    for name in ["n", "z"] {
        let value = base::call_global(
            c,
            MODULE,
            "Dummy",
            vec![Value::str(name)],
            vec![],
            |c, _| Ok(Value::Expr(c.core.dummy(Some(name), &[], None)?)),
        )?;
        attr::set(c, &this, name, value)?;
    }
    attr::call(c, &this, "_create_table", vec![])?;
    Ok(Value::None)
}

pub static CREATE: Op = Op::method(
    "BesselTable._create_table",
    "sympy.integrals.heurisch.BesselTable._create_table",
    "BesselTable",
    &[pos("t", Ty::Any)],
    Ty::Any,
    create,
)
.borrow_objects();
fn create(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let table = attr::get(c, &this, "table")?;
    let n = attr::get(c, &this, "n")?;
    let z = attr::get(c, &this, "z")?;
    let lookup = |name, kind| {
        base::global_value(c, MODULE, name, Value::Function(FunctionRef::Builtin(kind)))
    };
    // Resolve tuple members before starting each source loop.
    let first = [
        ("besselj", Func::Besselj),
        ("bessely", Func::Bessely),
        ("hankel1", Func::Hankel1),
        ("hankel2", Func::Hankel2),
    ]
    .into_iter()
    .map(|(name, kind)| lookup(name, kind).map(|f| (f, kind)))
    .collect::<Result<Vec<_>>>()?;
    for (f, kind) in first {
        insert(c, &table, &n, &z, f, kind)?;
    }
    for (name, kind) in [("besseli", Func::Besseli), ("besselk", Func::Besselk)] {
        insert(c, &table, &n, &z, lookup(name, kind)?, kind)?;
    }
    let jn = lookup("jn", Func::Jn)?;
    let yn = lookup("yn", Func::Yn)?;
    for (f, kind) in [(jn, Func::Jn), (yn, Func::Yn)] {
        insert(c, &table, &n, &z, f, kind)?;
    }
    Ok(Value::None)
}

// Repeated function calls are observable: do not eliminate common expressions.
fn insert(c: &Ctx<'_>, table: &Value, n: &Value, z: &Value, f: Value, kind: Func) -> Result<()> {
    let bin = |op, x: &Value, y: &Value| match op {
        "+" => crate::raw_ops::binary(c, crate::Arith::Add, x, y),
        "-" => crate::raw_ops::binary(c, crate::Arith::Sub, x, y),
        "*" => crate::raw_ops::binary(c, crate::Arith::Mul, x, y),
        "/" => crate::raw_ops::true_divide(c, x, y),
        _ => unreachable!("fixed Bessel formula operator"),
    };
    let call = |order| base::construct(c, &f, vec![order, z.clone()], vec![]);
    let fm1 = call(bin("-", n, &Value::int(1))?)?;
    let lead = if kind == Func::Besselk {
        crate::raw_ops::negate(c, &fm1)?
    } else {
        fm1
    };
    let factor = if matches!(kind, Func::Jn | Func::Yn) {
        bin("+", n, &Value::int(1))?
    } else {
        n.clone()
    };
    let d0 = bin(
        "-",
        &lead,
        &bin("/", &bin("*", &factor, &call(n.clone())?)?, z)?,
    )?;
    let nm1 = bin("-", n, &Value::int(1))?;
    let fm1 = call(bin("-", n, &Value::int(1))?)?;
    let term = bin("/", &bin("*", &nm1, &fm1)?, z)?;
    let d1 = bin(
        if kind == Func::Besseli { "+" } else { "-" },
        &term,
        &call(n.clone())?,
    )?;
    slot::set_item(c, table, f, Value::Tuple(vec![d0, d1]))
}

pub(crate) fn unpack_pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if let Some(items) = c.host.exact_unpack_items(value)? {
        if items.len() == 2 {
            return Ok(items);
        }
        return Err(bela_core::Error::Unpack {
            expected: 2,
            got: items.len(),
        }
        .into());
    }
    let iterator = c.host.unpack_iterator(value)?;
    let mut items = Vec::new();
    for _ in 0..2 {
        let Some(item) = c.host.next_slot_object(&iterator)? else {
            return Err(bela_core::Error::Unpack {
                expected: 2,
                got: items.len(),
            }
            .into());
        };
        items.push(item);
    }
    if c.host.next_slot_object(&iterator)?.is_some() {
        return Err(bela_core::Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        )
        .into());
    }
    Ok(items)
}

pub static HAS: Op = Op::method(
    "BesselTable.has",
    "sympy.integrals.heurisch.BesselTable.has",
    "BesselTable",
    &[pos("t", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Bool(slot::contains(
            c,
            &attr::get(c, &a.value(0), "table")?,
            &a.value(1),
        )?))
    },
)
.borrow_objects();

pub static DIFFS: Op = Op::method(
    "BesselTable.diffs",
    "sympy.integrals.heurisch.BesselTable.diffs",
    "BesselTable",
    &[
        pos("t", Ty::Any),
        pos("f", Ty::Any),
        pos("n", Ty::Any),
        pos("z", Ty::Any),
    ],
    Ty::Any,
    diffs,
)
.borrow_objects();
fn diffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !slot::contains(c, &attr::get(c, &this, "table")?, &a.value(1))? {
        return Ok(Value::None);
    }
    let table = attr::get(c, &this, "table")?;
    let pair = slot::get_item(c, &table, &a.value(1))?;
    let pair = unpack_pair(c, &pair)?;
    let repl = c.host.runtime_literal(Value::List(vec![
        Value::Tuple(vec![attr::get(c, &this, "n")?, a.value(2)]),
        Value::Tuple(vec![attr::get(c, &this, "z")?, a.value(3)]),
    ]))?;
    let d0 = attr::call(c, &pair[0], "subs", vec![repl.clone()])?;
    let d1 = attr::call(c, &pair[1], "subs", vec![repl])?;
    Ok(Value::Tuple(vec![d0, d1]))
}

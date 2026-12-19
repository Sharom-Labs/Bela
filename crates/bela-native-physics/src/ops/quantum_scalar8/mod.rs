//! Shared-table operations of `sympy.physics.quantum.circuitutils` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

/// `find_subcircuit(circuit, subcircuit, start=0, end=0)`
pub static FIND_SUBCIRCUIT: Op = Op::function(
    "find_subcircuit",
    "sympy.physics.quantum.circuitutils.find_subcircuit",
    &[
        pos("circuit", Ty::Any),
        pos("subcircuit", Ty::Any),
        opt("start", Ty::Any, Lit::Int(0)),
        opt("end", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    find_subcircuit,
)
.borrow_objects();

fn find_subcircuit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(loc) = scalar_search(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3))? {
        return Ok(Value::int(loc));
    }
    let circuit = circuit_args(c, a.value(0))?;
    let sub = circuit_args(c, a.value(1))?;
    if length(c, &sub)? == 0 || length(c, &sub)? > length(c, &circuit)? {
        return Ok(Value::int(-1));
    }
    let mut end = a.value(3);
    if c.host.compare("<", &end, &Value::int(1))? {
        end = Value::int(length(c, &circuit)? as i64);
    }
    let mut pos = a.value(2);
    let mut index = Value::int(0);
    let table = module_call(
        c,
        "sympy.physics.quantum.circuitutils",
        "kmp_table",
        vec![sub.clone()],
        vec![],
    )?;
    while c.host.compare("<", &add(c, &pos, &index)?, &end)? {
        let left = item(c, &sub, &index)?;
        let right = item(c, &circuit, &add(c, &pos, &index)?)?;
        let equal = match c.host.runtime_equal(&left, &right)? {
            Some(v) => c.truthy(&v)?,
            None => c.host.eq(&left, &right)?,
        };
        if equal {
            index = add(c, &index, &Value::int(1))?;
        } else {
            pos = crate::raw_ops::binary(
                c,
                crate::Arith::Sub,
                &add(c, &pos, &index)?,
                &item(c, &table, &index)?,
            )?;
            index = if c
                .host
                .compare(">", &item(c, &table, &index)?, &Value::int(-1))?
            {
                item(c, &table, &index)?
            } else {
                Value::int(0)
            };
        }
        if c.host.eq(&index, &Value::int(length(c, &sub)? as i64))? {
            return Ok(pos);
        }
    }
    Ok(Value::int(-1))
}

/// `replace_subcircuit(circuit, subcircuit, replace=None, pos=0)`
pub static REPLACE_SUBCIRCUIT: Op = Op::function(
    "replace_subcircuit",
    "sympy.physics.quantum.circuitutils.replace_subcircuit",
    &[
        pos("circuit", Ty::Any),
        pos("subcircuit", Ty::Any),
        opt("replace", Ty::Any, Lit::None),
        opt("pos", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    replace_subcircuit,
)
.borrow_objects();

fn replace_subcircuit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(pos) = small_int(c, &a.value(3))? {
        let function = operation(c, "sympy.physics.quantum.circuitutils", "find_subcircuit")?;
        if matches!(&function, Value::Builtin("find_subcircuit")) {
            if let Some(loc) = scalar_search(
                c,
                &a.value(0),
                &a.value(1),
                &Value::int(pos.max(0)),
                &Value::int(0),
            )? {
                if loc < 0 {
                    return Ok(a.value(0));
                }
                let replacement =
                    if a.value(2).is_none() || c.host.same_object(&a.value(2), &Value::None) {
                        Value::Tuple(vec![])
                    } else {
                        a.value(2)
                    };
                // Scalar search already proved exact builtin input storage.
                // For tuple splices, borrow original elements once and build
                // the result directly, retaining every item identity.
                if c.host.is_tuple(&a.value(0))?
                    && c.host.is_tuple(&replacement)?
                    && c.host.scalar_sequence(&replacement)?.is_some()
                {
                    let items = c.host.tuple_items(&a.value(0))?;
                    let middle = c.host.tuple_items(&replacement)?;
                    let end = loc as usize + length(c, &a.value(1))?;
                    let mut result = items[..loc as usize].to_vec();
                    result.extend(middle);
                    result.extend_from_slice(&items[end..]);
                    return Ok(Value::Tuple(result));
                }
                let replacement = circuit_args(c, replacement)?;
                let left = slice(c, &a.value(0), Value::int(0), Value::int(loc))?;
                let right = slice(
                    c,
                    &a.value(0),
                    Value::int(loc + length(c, &a.value(1))? as i64),
                    Value::None,
                )?;
                return data_add(c, &data_add(c, &left, &replacement)?, &right);
            }
        }
    }
    let mut pos = a.value(3);
    if c.host.compare("<", &pos, &Value::int(0))? {
        pos = Value::int(0);
    }
    let circuit = circuit_args(c, a.value(0))?;
    let sub = circuit_args(c, a.value(1))?;
    let replacement = circuit_args(c, a.value(2))?;
    let replacement = if replacement.is_none() || c.host.same_object(&replacement, &Value::None) {
        Value::Tuple(vec![])
    } else {
        replacement
    };
    let loc = module_call(
        c,
        "sympy.physics.quantum.circuitutils",
        "find_subcircuit",
        vec![circuit.clone(), sub.clone()],
        vec![("start".into(), pos)],
    )?;
    if c.host.compare(">", &loc, &Value::int(-1))? {
        let left = slice(c, &circuit, Value::int(0), loc.clone())?;
        let right = slice(
            c,
            &circuit,
            add(c, &loc, &Value::int(length(c, &sub)? as i64))?,
            Value::int(length(c, &circuit)? as i64),
        )?;
        return add(c, &add(c, &left, &replacement)?, &right);
    }
    Ok(circuit)
}

/// `ratioize(list, N)`
pub static RATIOIZE: Op = Op::function(
    "ratioize",
    "sympy.physics.quantum.shor.ratioize",
    &[pos("list", Ty::Any), pos("N", Ty::Any)],
    Ty::Any,
    ratioize,
)
.borrow_objects();

fn ratioize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(result) = scalar_ratio(c, &a.value(0), &a.value(1))? {
        return Ok(result);
    }
    let mut list = a.value(0);
    let limit = a.value(1);
    let mut pending = Vec::new();
    let mut result;
    loop {
        if pending.len() >= 1000 {
            return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
        }
        if c.host
            .compare(">", &item(c, &list, &Value::int(0))?, &limit)?
        {
            result = Value::Expr(c.core.zero());
            break;
        }
        if length(c, &list)? == 1 {
            result = item(c, &list, &Value::int(0))?;
            break;
        }
        pending.push(item(c, &list, &Value::int(0))?);
        list = slice(c, &list, Value::int(1), Value::None)?;
        let recursive = operation(c, "sympy.physics.quantum.shor", "ratioize")?;
        if !matches!(&recursive, Value::Builtin("ratioize")) {
            result = c.call_value(&recursive, vec![list, limit.clone()])?;
            break;
        }
    }
    while let Some(left) = pending.pop() {
        result = add(c, &left, &result)?;
    }
    Ok(result)
}

/// `getr(x, y, N)`
pub static GETR: Op = Op::function(
    "getr",
    "sympy.physics.quantum.shor.getr",
    &[pos("x", Ty::Any), pos("y", Ty::Any), pos("N", Ty::Any)],
    Ty::Any,
    getr,
)
.borrow_objects();

fn getr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = operation(c, "sympy.physics.quantum.shor", "continued_fraction")?;
    let fraction = if matches!(&function, Value::Builtin("continued_fraction_periodic")) {
        let op = crate::method_dispatch::operation("continued_fraction_periodic")
            .expect("shared CF kernel");
        let args = crate::bind(
            op,
            vec![a.value(0), a.value(1)],
            std::iter::empty::<(&str, Value)>(),
        )?;
        let Value::List(terms) = op.run(c, &args)? else {
            unreachable!()
        };
        // The CF arithmetic engine returns primitive integers, while the
        // source helper's floor/Rational construction yields SymPy Integers.
        Value::List(
            terms
                .iter()
                .map(|v| c.sympify_expr(v).map(Value::Expr))
                .collect::<Result<Vec<_>>>()?,
        )
    } else {
        c.host
            .call_object(&function, vec![a.value(0), a.value(1)])?
    };
    module_call(
        c,
        "sympy.physics.quantum.shor",
        "ratioize",
        vec![fraction, a.value(2)],
        vec![],
    )
}

crate::register_ops! {
    FIND_SUBCIRCUIT,
    REPLACE_SUBCIRCUIT,
    RATIOIZE,
    GETR,
}

fn length(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    c.host.sequence_len(&crate::physics_data::projection(v)?)
}
fn item(c: &Ctx<'_>, v: &Value, index: &Value) -> Result<Value> {
    c.host.item_object(c, v, index)
}
fn add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, crate::Arith::Add, a, b)
}
fn slice(c: &Ctx<'_>, v: &Value, start: Value, stop: Value) -> Result<Value> {
    item(
        c,
        v,
        &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start,
            stop,
            step: Value::None,
            original: None,
        })),
    )
}
fn circuit_args(c: &Ctx<'_>, v: Value) -> Result<Value> {
    if c.host.instance_of(&v, &Value::Class("Mul".into()))? {
        c.host.borrow_attr(&v, "args")
    } else {
        Ok(v)
    }
}
fn module_call(
    c: &Ctx<'_>,
    module: &str,
    name: &'static str,
    args: Vec<Value>,
    kw: Vec<(String, Value)>,
) -> Result<Value> {
    let f = operation(c, module, name)?;
    if let Value::Builtin(target) = f {
        let op = crate::method_dispatch::operation(target).expect("registered circuit primitive");
        let args = crate::bind(op, args, kw)?;
        op.run(c, &args)
    } else {
        c.host.call_kw(&f, args, kw)
    }
}

// Exact builtin scalar sequences cannot run callbacks or mutate during a
// comparison. This is the same existing projection used by kmp_table.
fn small_int(c: &Ctx<'_>, v: &Value) -> Result<Option<i64>> {
    Ok(match c.host.primitive_arithmetic_value(v)? {
        Some(Value::Int(bela_core::Integer::Small(n))) => Some(n),
        Some(Value::Bool(b)) => Some(i64::from(b)),
        _ => None,
    })
}
fn scalar_search(
    c: &Ctx<'_>,
    circuit: &Value,
    sub: &Value,
    start: &Value,
    end: &Value,
) -> Result<Option<i64>> {
    let (Some(xs), Some(ys)) = (
        c.host.scalar_sequence(circuit)?,
        c.host.scalar_sequence(sub)?,
    ) else {
        return Ok(None);
    };
    if ys.is_empty() || ys.len() > xs.len() {
        return Ok(Some(-1));
    }
    let (Some(mut pos), Some(end)) = (small_int(c, start)?, small_int(c, end)?) else {
        return Ok(None);
    };
    let end = if end < 1 { xs.len() as i64 } else { end };
    if pos < 0 || end > xs.len() as i64 {
        return Ok(None);
    }
    let function = operation(c, "sympy.physics.quantum.circuitutils", "kmp_table")?;
    if !matches!(&function, Value::Builtin("kmp_table")) {
        return Ok(None);
    }
    // Short exact builtin words need no allocated prefix table. Equality
    // cannot call user code in this already-projected branch.
    if ys.len() <= 16 {
        let first = pos as usize;
        let stop = end as usize;
        if first >= stop || stop - first < ys.len() {
            return Ok(Some(-1));
        }
        return Ok(Some(
            xs[first..stop]
                .windows(ys.len())
                .position(|part| {
                    part.iter()
                        .zip(&ys)
                        .all(|(a, b)| crate::context::native_eq(a, b))
                })
                .map(|i| (first + i) as i64)
                .unwrap_or(-1),
        ));
    }
    let table =
        bela_physics::quantum::gate::circuitutils::kmp_table_by::<std::convert::Infallible>(
            || Ok(ys.len()),
            |a, b| Ok(crate::context::native_eq(&ys[a], &ys[b])),
        )
        .expect("scalar comparisons");
    let mut index = 0i64;
    while pos + index < end {
        if crate::context::native_eq(&ys[index as usize], &xs[(pos + index) as usize]) {
            index += 1;
        } else {
            pos = pos + index - table[index as usize];
            index = table[index as usize].max(0);
        }
        if index == ys.len() as i64 {
            return Ok(Some(pos));
        }
    }
    Ok(Some(-1))
}
fn data_add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(v) = c.host.binary_object("+", a, b)? {
        return Ok(v);
    }
    add(c, a, b)
}
fn scalar_ratio(c: &Ctx<'_>, list: &Value, limit: &Value) -> Result<Option<Value>> {
    let (Some(xs), Some(limit)) = (c.host.scalar_sequence(list)?, small_int(c, limit)?) else {
        return Ok(None);
    };
    if xs.is_empty()
        || xs.len() > 1000
        || !xs.iter().all(|x| {
            matches!(
                x,
                Value::Int(bela_core::Integer::Small(_)) | Value::Bool(_)
            )
        })
    {
        return Ok(None);
    };
    let function = operation(c, "sympy.physics.quantum.shor", "ratioize")?;
    if !matches!(&function, Value::Builtin("ratioize")) {
        return Ok(None);
    };
    let native = crate::Ctx::new(c.core, &crate::NativeHost);
    let mut end = xs.len() - 1;
    let mut result = xs[end].clone();
    for (i, x) in xs.iter().enumerate() {
        let n = match x {
            Value::Int(bela_core::Integer::Small(n)) => *n,
            Value::Bool(b) => i64::from(*b),
            _ => unreachable!(),
        };
        if n > limit {
            end = i;
            result = Value::Expr(c.core.zero());
            break;
        }
    }
    if end == 0 && !matches!(result, Value::Expr(_)) {
        return Ok(Some(item(c, list, &Value::int(0))?));
    }
    for value in xs[..end].iter().rev() {
        result = add(&native, value, &result)?;
    }
    Ok(Some(result))
}

// Canonical callable identities are runtime data, not mathematical callbacks.
// Comparing those retained objects avoids the linear table-name lookup on each
// tiny scalar call; rebinding still takes the genuine caller path.
fn operation(c: &Ctx<'_>, module: &str, name: &'static str) -> Result<Value> {
    if name != "continued_fraction" {
        return c.host.module_operation(module, name);
    }
    let namespace = c.host.module_value(module, "__dict__", Value::None)?;
    if namespace.is_none() {
        return Ok(Value::Builtin("continued_fraction_periodic"));
    }
    let actual = c
        .host
        .item_object(c, &namespace, &Value::str("continued_fraction"))?;
    let canonical =
        c.host
            .item_object(c, &namespace, &Value::str("_continued_fraction_default"))?;
    Ok(if c.host.same_object(&actual, &canonical) {
        Value::Builtin("continued_fraction_periodic")
    } else {
        actual
    })
}

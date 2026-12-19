//! Visitors and Algorithm M using the same portable component objects.
use super::multiset_traverser10::{
    MODULE, add, at, cmp, fresh, get, item, mul, num, put, repeat_zero, slice, sub, sum,
};
use crate::object::{attr, base, generator, iter, slot};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;

crate::register_ops! { PART_KEY, LIST_VISITOR, TAOCP, }
pub static PART_KEY: Op = Op::function(
    "part_key",
    "sympy.utilities.enumerative.part_key",
    &[pos("part", Ty::Any)],
    Ty::Any,
    |c, a| key(c, &a.value(0)),
)
.borrow_objects();
pub static LIST_VISITOR: Op = Op::function(
    "list_visitor",
    "sympy.utilities.enumerative.list_visitor",
    &[pos("state", Ty::Any), pos("components", Ty::Any)],
    Ty::Any,
    visit,
)
.borrow_objects();
pub static TAOCP: Op = Op::function(
    "multiset_partitions_taocp",
    "sympy.utilities.enumerative.multiset_partitions_taocp",
    &[pos("multiplicities", Ty::Any)],
    Ty::Any,
    enumerate,
)
.borrow_objects();

pub fn unpack(c: &Ctx<'_>, value: &Value, n: usize) -> Result<Vec<Value>> {
    let mut exact = c.host.exact_unpack_items(value)?;
    if exact.is_none()
        && !c.host.exports_containers()
        && let Some(state) = crate::object::list::of(value)
    {
        exact = Some(crate::object::list::items(&state)?);
    }
    if let Some(items) = exact {
        let got = items.len();
        if got < n {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected {n}, got {got})"
            ))
            .into());
        }
        if got > n {
            return Err(Error::InvalidArgument(format!(
                "too many values to unpack (expected {n}, got {got})"
            ))
            .into());
        }
        return Ok(items);
    }
    let it = c.host.unpack_iterator(value)?;
    let mut result = vec![];
    for i in 0..n {
        let Some(value) = c.host.next_object(&it)? else {
            return Err(Error::InvalidArgument(format!(
                "not enough values to unpack (expected {n}, got {i})"
            ))
            .into());
        };
        result.push(value);
    }
    if c.host.next_object(&it)?.is_some() {
        return Err(
            Error::InvalidArgument(format!("too many values to unpack (expected {n})")).into(),
        );
    }
    Ok(result)
}
pub fn key(c: &Ctx<'_>, part: &Value) -> Result<Value> {
    let it = iter::of(c, part)?;
    let mut values = vec![];
    while let Some(ps) = c.host.next_object(&it)? {
        values.push(get(c, &ps, "u")?);
        values.push(get(c, &ps, "v")?);
    }
    Ok(Value::Tuple(values))
}
fn index(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.host.index_integer(v)?.to_i64().ok_or_else(|| {
        Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
    })
}
fn visit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let parts = unpack(c, &a.value(0), 3)?;
    let components = a.value(1);
    let end = index(c, &add(c, &parts[1], &num(1))?)?;
    let partition = fresh(vec![]);
    for i in 0..end {
        let part = fresh(vec![]);
        let start = at(c, &parts[0], i)?;
        let stop = at(c, &parts[0], i + 1)?;
        let rows = slice(c, &parts[2], start, stop)?;
        let it = iter::of(c, &rows)?;
        while let Some(ps) = c.host.next_object(&it)? {
            if cmp(c, ">", &get(c, &ps, "v")?, &num(0))? {
                let component = item(c, &components, &get(c, &ps, "c")?)?;
                let count = index(c, &get(c, &ps, "v")?)?;
                let repeated = fresh((0..count).map(|_| component.clone()).collect());
                attr::call(c, &part, "extend", vec![repeated])?;
            }
        }
        attr::call(c, &partition, "append", vec![part])?;
    }
    Ok(partition)
}
fn pc(c: &Ctx<'_>, stack: &Value, index: &Value) -> Result<Value> {
    item(c, stack, index)
}
fn minimum(c: &Ctx<'_>, stack: &Value, j: &Value, k: &Value) -> Result<Value> {
    let f = base::global_value(c, MODULE, "min", Value::Builtin("min"))?;
    let left = get(c, &pc(c, stack, j)?, "v")?;
    let right = get(c, &pc(c, stack, k)?, "u")?;
    if matches!(f, Value::Builtin("min")) {
        return Ok(if cmp(c, "<", &right, &left)? {
            right
        } else {
            left
        });
    }
    c.host.call_kw_preserving(&f, vec![left, right], vec![])
}
fn enumerate(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    // locals: multiplicities, pstack, f, a, b, lpart.
    let mut initialized = false;
    let mut resume = false;
    Ok(generator::generator(
        vec![a.value(0), Value::None, Value::None, num(0), num(0), num(0)],
        move |c, locals| {
            if !initialized {
                initialized = true;
                let multiplicities = locals[0].clone();
                let m = slot::len(c, &multiplicities)?;
                let n = sum(c, &multiplicities)?;
                let count = add(c, &mul(c, &n, &num(m as i64))?, &num(1))?;
                let count = index(c, &count)?;
                let mut components = vec![];
                for _ in 0..count {
                    components.push(super::multiset_component10::construct(c)?);
                }
                locals[1] = fresh(components);
                locals[2] = repeat_zero(c, add(c, &n, &num(1))?)?;
                for j in 0..m {
                    let ps = at(c, &locals[1], j as i64)?;
                    put(c, &ps, "c", num(j as i64))?;
                    put(c, &ps, "u", at(c, &multiplicities, j as i64)?)?;
                    put(c, &ps, "v", at(c, &multiplicities, j as i64)?)?;
                }
                slot::set_item(c, &locals[2], num(0), num(0))?;
                locals[3] = num(0);
                locals[5] = num(0);
                slot::set_item(c, &locals[2], num(1), num(m as i64))?;
                locals[4] = num(m as i64);
            }
            let stack = locals[1].clone();
            let f = locals[2].clone();
            if resume {
                loop {
                    let mut j = sub(c, &locals[4], &num(1))?;
                    while cmp(c, "==", &get(c, &pc(c, &stack, &j)?, "v")?, &num(0))? {
                        j = sub(c, &j, &num(1))?;
                    }
                    if cmp(c, "==", &j, &locals[3])?
                        && cmp(c, "==", &get(c, &pc(c, &stack, &j)?, "v")?, &num(1))?
                    {
                        if cmp(c, "==", &locals[5], &num(0))? {
                            return Ok(None);
                        }
                        locals[5] = sub(c, &locals[5], &num(1))?;
                        locals[4] = locals[3].clone();
                        locals[3] = item(c, &f, &locals[5])?;
                    } else {
                        let next = sub(c, &get(c, &pc(c, &stack, &j)?, "v")?, &num(1))?;
                        put(c, &pc(c, &stack, &j)?, "v", next)?;
                        let start = index(c, &add(c, &j, &num(1))?)?;
                        let stop = index(c, &locals[4])?;
                        for k in start..stop {
                            let u = get(c, &at(c, &stack, k)?, "u")?;
                            put(c, &at(c, &stack, k)?, "v", u)?;
                        }
                        break;
                    }
                }
            }
            loop {
                let mut k = locals[4].clone();
                let mut changed = Value::Bool(false);
                let start = index(c, &locals[3])?;
                let stop = index(c, &locals[4])?;
                for j in start..stop {
                    let u = sub(
                        c,
                        &get(c, &at(c, &stack, j)?, "u")?,
                        &get(c, &at(c, &stack, j)?, "v")?,
                    )?;
                    put(c, &pc(c, &stack, &k)?, "u", u)?;
                    if cmp(c, "==", &get(c, &pc(c, &stack, &k)?, "u")?, &num(0))? {
                        changed = Value::Bool(true);
                    } else if !c.truthy(&changed)? {
                        let component = get(c, &at(c, &stack, j)?, "c")?;
                        put(c, &pc(c, &stack, &k)?, "c", component)?;
                        let v = minimum(c, &stack, &num(j), &k)?;
                        put(c, &pc(c, &stack, &k)?, "v", v)?;
                        changed = c.host.rich_compare(
                            "<",
                            &get(c, &pc(c, &stack, &k)?, "u")?,
                            &get(c, &at(c, &stack, j)?, "v")?,
                        )?;
                        k = add(c, &k, &num(1))?;
                    } else {
                        let component = get(c, &at(c, &stack, j)?, "c")?;
                        put(c, &pc(c, &stack, &k)?, "c", component)?;
                        let v = get(c, &pc(c, &stack, &k)?, "u")?;
                        put(c, &pc(c, &stack, &k)?, "v", v)?;
                        k = add(c, &k, &num(1))?;
                    }
                }
                if cmp(c, ">", &k, &locals[4])? {
                    locals[3] = locals[4].clone();
                    locals[4] = k;
                    locals[5] = add(c, &locals[5], &num(1))?;
                    slot::set_item(c, &f, add(c, &locals[5], &num(1))?, locals[4].clone())?;
                } else {
                    break;
                }
            }
            resume = true;
            Ok(Some(fresh(vec![f, locals[5].clone(), stack])))
        },
    ))
}

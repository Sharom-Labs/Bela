//! Remaining iterable protocols. All runtime access goes through the generic
//! object API; callback exceptions retain their original Foreign payload.
use crate::object::{attr, dict, generator, iter, set, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use num_traits::ToPrimitive;
use bela_core::Error;
use super::multiset_traverser10::{fresh, slice};

crate::register_ops! { RUNS, UNIQ, SIFT, CAPTURE, }
pub static RUNS: Op = Op::function("iterables.runs", "sympy.utilities.iterables.runs", &[pos("seq", Ty::Any), opt("op", Ty::Any, Lit::Captured("operator", "gt"))], Ty::Any, runs).borrow_objects();
pub static UNIQ: Op = Op::function("uniq", "sympy.utilities.iterables.uniq", &[pos("seq", Ty::Any), opt("result", Ty::Any, Lit::None)], Ty::Any, uniq).borrow_objects();
pub static SIFT: Op = Op::function("sift", "sympy.utilities.iterables.sift", &[pos("seq", Ty::Any), pos("keyfunc", Ty::Any), opt("binary", Ty::Any, Lit::Bool(false))], Ty::Any, sift).borrow_objects();
pub static CAPTURE: Op = Op::function("capture", "sympy.utilities.iterables.capture", &[pos("func", Ty::Any)], Ty::Any, capture).borrow_objects();

pub fn items(c: &Ctx<'_>, input: &Value) -> Result<Vec<Value>> {
    let it = iter::of(c, input)?;
    let mut values = vec![];
    while let Some(value) = c.host.next_object(&it)? { values.push(value); }
    Ok(values)
}
pub fn integer(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    c.host.index_integer(value)?.to_i64().ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
pub fn unsigned(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    let value = c.host.index_integer(value)?;
    value.to_big().to_usize().ok_or_else(|| Error::Overflow(if value.to_big() < 0.into() { "can't convert negative int to unsigned" } else { "Python int too large to convert to C unsigned long" }.into()).into())
}
pub fn invoke(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    c.host.call_operation(c, op, values)
}
fn runs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let callback = if !c.host.exports_containers() && a.given(1).is_none() {
        // A process may already have captured Python's default for metadata;
        // the no-runtime default still executes its native comparison slot.
        Value::Builtin("gt")
    } else { a.value(1) };
    let input = std::iter::from_fn(|| match c.host.next_object(&iterator) {
        Ok(None) => None,
        Ok(Some(item)) => Some(Ok(item)),
        Err(error) => Some(Err(error)),
    });
    let runs = bela_combinatorics::iterables::slim_ut1::collect_runs(input, |x, previous| {
        if matches!(callback, Value::Builtin("gt")) { return c.host.compare(">", x, previous); }
        let result = c.host.call_kw_preserving(&callback, vec![x.clone(), previous.clone()], vec![])?;
        c.truthy(&result)
    })?;
    Ok(fresh(runs.into_iter().map(fresh).collect()))
}
fn sift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let binary = c.host.strict_bool(&a.value(2), "binary")?;
    let it = iter::of(c, &a.value(0))?;
    let callback = a.value(1);
    if binary {
        let yes = fresh(vec![]);
        let no = fresh(vec![]);
        while let Some(value) = c.host.next_object(&it)? {
            let key = c.host.call_kw_preserving(&callback, vec![value.clone()], vec![])?;
            let to = match integer(c, &key).ok() {
                Some(0) => &no,
                Some(1) => &yes,
                _ => return Err(Error::InvalidArgument(format!("keyfunc gave non-binary output: {}", c.host.to_str(&key)?)).into()),
            };
            attr::call(c, to, "append", vec![value])?;
        }
        return Ok(Value::Tuple(vec![yes, no]));
    }
    let output = Value::Shared(dict::new_default(Value::Builtin("list")).object());
    while let Some(value) = c.host.next_object(&it)? {
        let key = c.host.call_kw_preserving(&callback, vec![value.clone()], vec![])?;
        let bucket = slot::get_item(c, &output, &key)?;
        attr::call(c, &bucket, "append", vec![value])?;
    }
    Ok(output)
}
fn capture(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // sys.stdout is host-owned. The generic module/call/attribute protocol
    // suffices; a no-runtime host reports Unsupported for Python's I/O modules.
    let sys = c.host.call_function("builtins", "__import__", vec![Value::str("sys")], vec![])?;
    let previous = attr::get(c, &sys, "stdout")?;
    let output = c.host.call_function("io", "StringIO", vec![], vec![])?;
    attr::set(c, &sys, "stdout", output.clone())?;
    let called = c.host.call_kw_preserving(&a.value(0), vec![], vec![]);
    attr::set(c, &sys, "stdout", previous)?;
    called?;
    attr::call(c, &output, "getvalue", vec![])
}

fn seen_set(c: &Ctx<'_>) -> Result<Value> {
    let seen = set::new(c, set::Flavor::Set)?;
    // A hosted set's actual runtime object keeps its contents GC-visible.
    Ok(match set::host(&seen)? {
        Some(hosted) => hosted.object()?,
        None => Value::Shared(seen.object()),
    })
}
fn uniq(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut initialized = false;
    let mut size = None;
    let mut index = 0usize;
    let mut check = false;
    // Every retained Value lives in the GC-visible frame: seq, result, iterator,
    // seen. Captures contain only scalar control state, not host objects.
    Ok(generator::generator(vec![a.value(0), a.value(1), Value::None, Value::None], move |c, locals| {
        if !initialized {
            initialized = true;
            size = slot::len(c, &locals[0]).ok();
            locals[2] = iter::of(c, &locals[0]).map_err(|e| if c.host.is_type_error(&e) {
                Error::UnboundLocal("cannot access local variable 's' where it is not associated with a value".into()).into()
            } else { e })?;
            locals[3] = seen_set(c)?;
            if !c.truthy(&locals[1])? { locals[1] = fresh(vec![]); }
        }
        loop {
            if std::mem::take(&mut check) && let Some(n) = size && slot::len(c, &locals[0])? != n {
                return Err(Error::Runtime("sequence changed size during iteration".into()).into());
            }
            let Some(value) = c.host.next_object(&locals[2])? else { return Ok(None); };
            let i = index;
            index += 1;
            match slot::contains(c, &locals[3], &value) {
                Ok(true) => continue,
                Ok(false) => {
                    attr::call(c, &locals[3], "add", vec![value.clone()])?;
                    check = true;
                    return Ok(Some(value));
                }
                Err(e) if c.host.is_type_error(&e) => {
                    let is_fresh = !slot::contains(c, &locals[1], &value)?;
                    if is_fresh { attr::call(c, &locals[1], "append", vec![value.clone()])?; }
                    let old = locals[0].clone();
                    let next = if attr::has(c, &old, "__getitem__")? {
                        slice(c, &old, Value::int((i + 1) as i64), Value::None)?
                    } else { old.clone() };
                    let previous_size = size;
                    size = slot::len(c, &next).ok();
                    locals[2] = iter::of(c, &next)?;
                    locals[0] = next;
                    locals[3] = seen_set(c)?;
                    index = 0;
                    if !c.truthy(&locals[1])? { locals[1] = fresh(vec![]); }
                    if is_fresh {
                        if let Some(n) = previous_size && slot::len(c, &old)? != n {
                            return Err(Error::Runtime("sequence changed size during iteration".into()).into());
                        }
                        return Ok(Some(value));
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }))
}

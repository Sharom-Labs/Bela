//! `sorted(xs, key=..., reverse=...)` and `l.sort(...)` of caller objects
//! (contract A6.8, G25): with a runtime, the runtime's own `sorted` and
//! `list.sort`; natively CPython 3.14's algorithm ([`sort`]) over
//! [`less`], CPython's `PyObject_RichCompareBool(a, b, Py_LT)`. A partial
//! order (tensor indices whose types share a name) therefore leaves the
//! permutation CPython leaves, not that of some other stable sort.
use crate::{Ctx, Result, Value};
use bela_core::{Error, order::py_sort::sort};

use super::{class, compare, instance, list};

/// `a < b` as a sort asks it (`PyObject_RichCompareBool(a, b, Py_LT)`):
/// the truth of [`rich_less`].
pub fn less(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    let result = rich_less(c, a, b)?;
    match result {
        Value::Bool(b) => Ok(b),
        other => c.host.truthy(&other),
    }
}

/// `a < b`'s own result (`PyObject_RichCompare(a, b, Py_LT)`): native
/// special methods by CPython's `do_richcompare` order (a proper
/// subclass's reflected `__gt__` first, then `__lt__`, then the reflected
/// `__gt__`); sequences lexicographically (`==` with the identity shortcut
/// until the first unequal pair, then that pair's `<` result, else the
/// lengths); natively, an engine value's table `__lt__`/`__gt__` (A6.4:
/// `TensorIndex.__lt__`); anything else the host's `<`.
pub fn rich_less(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(result) = instance_less(c, a, b)? {
        return Ok(result);
    }
    if let (Some(x), Some(y)) = (sequence(a, true)?, sequence(b, true)?) {
        return lexicographic(c, &x, &y);
    }
    if let (Some(x), Some(y)) = (sequence(a, false)?, sequence(b, false)?) {
        return lexicographic(c, &x, &y);
    }
    if !c.host.exports_containers() {
        for (this, name, other) in [(a, "__lt__", b), (b, "__gt__", a)] {
            if matches!(this, Value::Expr(_))
                && let Some(result) =
                    super::value::call(c, this, name, vec![other.clone()], vec![])?
                && !matches!(result, Value::NotImplemented)
            {
                return Ok(result);
            }
        }
    }
    c.host.rich_compare("<", a, b)
}

fn lexicographic(c: &Ctx<'_>, x: &[Value], y: &[Value]) -> Result<Value> {
    for (p, q) in x.iter().zip(y) {
        if !compare::equal(c, p, q)? {
            return rich_less(c, p, q);
        }
    }
    Ok(Value::Bool(x.len() < y.len()))
}

/// The items of a native tuple (`tuple`) or list (`!tuple`), including a
/// tuple- or list-subclass instance's builtin part; None otherwise.
fn sequence(v: &Value, tuple: bool) -> Result<Option<Vec<Value>>> {
    if tuple {
        if let Value::Tuple(items) = v {
            return Ok(Some(items.clone()));
        }
        return super::tuple::items(v);
    }
    if let Value::List(items) = v {
        return Ok(Some(items.clone()));
    }
    if let Some(l) = list::of(v)
        && list::host(&l)?.is_none()
    {
        return Ok(Some(list::items(&l)?));
    }
    match instance::base(v)? {
        Some(base) if list::of(&base).is_some() => sequence(&base, false),
        _ => Ok(None),
    }
}

/// `a < b` when either operand is a Native instance with a native class.
fn instance_less(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Option<Value>> {
    let spec = |v: &Value| -> Result<Option<&'static class::ClassSpec>> {
        match instance::of(v) {
            Some(state) if instance::view(&state)?.is_none() => Ok(Some(instance::spec(&state)?)),
            _ => Ok(None),
        }
    };
    let (sa, sb) = (spec(a)?, spec(b)?);
    if sa.is_none() && sb.is_none() {
        return Ok(None);
    }
    let reflected_first = match (sa, sb) {
        (Some(left), Some(right)) => {
            !std::ptr::eq(left, right) && class::mro(right).any(|base| std::ptr::eq(base, left))
        }
        _ => false,
    };
    let attempts: [(Option<&'static class::ClassSpec>, &str, &Value, &Value); 2] =
        [(sa, "__lt__", a, b), (sb, "__gt__", b, a)];
    let order = if reflected_first { [1, 0] } else { [0, 1] };
    let mut defined = false;
    for i in order {
        let (spec, name, this, other) = attempts[i];
        if let Some(spec) = spec
            && let Some(op) = class::find_method(spec, name)
        {
            defined = true;
            let result = super::attr::invoke(c, op, this.clone(), vec![other.clone()])?;
            if !matches!(result, Value::NotImplemented) {
                return Ok(Some(result));
            }
        }
    }
    if !defined {
        // No native rich comparison: the inherited one (a tuple or list
        // builtin part, a Basic node) decides.
        if let (Some(x), Some(y)) = (sequence(a, true)?, sequence(b, true)?) {
            return lexicographic(c, &x, &y).map(Some);
        }
        if let (Some(x), Some(y)) = (a.to_expr(), b.to_expr()) {
            return rich_less(c, &Value::Expr(x), &Value::Expr(y)).map(Some);
        }
    }
    Err(Error::Type(format!(
        "'<' not supported between instances of '{}' and '{}'",
        c.host.type_name(a),
        c.host.type_name(b)
    ))
    .into())
}

/// The native sort of `items` in place: keys computed first (in order, each
/// once), then CPython's algorithm, `reverse` by reversing before and
/// after (stability preserved). On a key failure the order is unchanged.
pub fn sort_items(
    c: &Ctx<'_>,
    items: &mut [Value],
    key: Option<&Value>,
    reverse: bool,
) -> Result<()> {
    if reverse {
        items.reverse();
    }
    let outcome = match key.filter(|k| !matches!(k, Value::None)) {
        None => sort(items, &mut |x: &Value, y: &Value| less(c, x, y)),
        Some(key) => {
            let mut pairs = Vec::with_capacity(items.len());
            for item in items.iter() {
                match super::base::construct(c, key, vec![item.clone()], vec![]) {
                    Ok(k) => pairs.push((k, item.clone())),
                    Err(e) => {
                        if reverse {
                            items.reverse();
                        }
                        return Err(e);
                    }
                }
            }
            let outcome = sort(&mut pairs, &mut |x: &(Value, Value), y: &(Value, Value)| {
                less(c, &x.0, &y.0)
            });
            for (slot, (_, item)) in items.iter_mut().zip(pairs) {
                *slot = item;
            }
            outcome
        }
    };
    if reverse {
        items.reverse();
    }
    outcome
}

fn keywords(key: Option<Value>, reverse: Option<Value>) -> Vec<(String, Value)> {
    let mut kwargs = Vec::new();
    if let Some(key) = key {
        kwargs.push(("key".to_string(), key));
    }
    if let Some(reverse) = reverse {
        kwargs.push(("reverse".to_string(), reverse));
    }
    kwargs
}

/// `sorted(iterable, key=key, reverse=reverse)` (an absent keyword is
/// `None` as the source omits it): the runtime's live `sorted` when a
/// runtime exists, a new engine list natively.
pub fn sorted(
    c: &Ctx<'_>,
    iterable: &Value,
    key: Option<Value>,
    reverse: Option<Value>,
) -> Result<Value> {
    let kwargs = keywords(key.clone(), reverse.clone());
    super::base::call_global(
        c,
        "builtins",
        "sorted",
        vec![iterable.clone()],
        kwargs,
        |c, _| {
            let mut items = super::iter::items(c, iterable)?;
            let reverse = match &reverse {
                Some(r) => c.host.truthy(r)?,
                None => false,
            };
            sort_items(c, &mut items, key.as_ref(), reverse)?;
            Ok(Value::Shared(list::new(items).object()))
        },
    )
}

/// `l.sort(key=key, reverse=reverse)` on an engine list (its runtime's own
/// method once Hosted). Natively the list is empty while it sorts, as in
/// CPython, and a mutation made meanwhile is discarded and raises
/// `ValueError: list modified during sort` unless a comparison failed first.
pub fn list_sort(
    c: &Ctx<'_>,
    l: &list::State,
    key: Option<Value>,
    reverse: Option<Value>,
) -> Result<()> {
    if let Some(host) = list::host(l)? {
        let object = host.object()?;
        c.host
            .call_method_preserving(&object, "sort", vec![], keywords(key, reverse))?;
        return Ok(());
    }
    let reverse = match &reverse {
        Some(r) => c.host.truthy(r)?,
        None => false,
    };
    let (mut items, generation) = list::take_for_sort(l)?;
    let outcome = sort_items(c, &mut items, key.as_ref(), reverse);
    let modified = list::restore_after_sort(l, items, generation)?;
    outcome?;
    if modified {
        return Err(Error::InvalidArgument("list modified during sort".into()).into());
    }
    Ok(())
}

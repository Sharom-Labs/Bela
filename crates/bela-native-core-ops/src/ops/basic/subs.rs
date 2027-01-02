//! `Basic.subs`: SymPy's argument reading (one pair, a mapping, a set or
//! an iterable of pairs), the order SymPy gives an unordered collection,
//! then one engine step per pair (or all at once through dummies).

use bela_core::assume::{Fact, ask};
use bela_core::matrix_node::is_explicit;
use bela_core::raw::FunctionRef;
use bela_core::{Error, Expr, Func, Node, Special};

use crate::bind::Args;
use crate::context::{Ctx, Items, SympifyOptions};
use crate::error::{NativeError, Result};
use crate::value::Value;

fn value_error(msg: String) -> NativeError {
    NativeError::Core(Error::InvalidArgument(msg))
}

/// Whether `v` is a function class (`f = Function('f')`, `sin`): a host
/// class, or the engine's function-class node.
pub fn is_function_class(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::Expr(e) => bela_core::raw::as_function_class(e).is_some(),
        Value::Function(_) => true,
        Value::Foreign(_) => ctx.host.function_class(v).is_some(),
        _ => false,
    }
}

/// `old, new = item`, as Python unpacks it (a sized sequence reports its
/// length when it has too many items, an iterator does not).
fn unpack2(ctx: &Ctx<'_>, item: &Value) -> Result<(Value, Value)> {
    let (items, sized) = match item {
        Value::List(xs) | Value::Tuple(xs) => (xs.clone(), true),
        Value::Expr(e) if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) => {
            (e.args().iter().cloned().map(Value::Expr).collect(), true)
        }
        other => match ctx.host.iter_items(other, false)? {
            Some(xs) => (xs, false),
            None => {
                return Err(NativeError::Core(Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    ctx.host.type_name(other)
                ))));
            }
        },
    };
    match items.len() {
        2 => {
            let mut it = items.into_iter();
            Ok((it.next().expect("two"), it.next().expect("two")))
        }
        n if n < 2 => Err(value_error(format!(
            "not enough values to unpack (expected 2, got {n})"
        ))),
        n if sized => Err(value_error(format!(
            "too many values to unpack (expected 2, got {n})"
        ))),
        _ => Err(value_error("too many values to unpack (expected 2)".into())),
    }
}

/// The `(old, new)` pairs of `subs`'s arguments, and whether they came
/// unordered (from a mapping or a set).
fn pairs(ctx: &Ctx<'_>, arg1: &Value, arg2: &Value) -> Result<(Vec<(Value, Value)>, bool)> {
    if !arg2.is_none() {
        return Ok((vec![(arg1.clone(), arg2.clone())], false));
    }
    let to_pairs = |items: Vec<Value>| -> Result<Vec<(Value, Value)>> {
        items.iter().map(|i| unpack2(ctx, i)).collect()
    };
    match ctx.items(arg1)? {
        Some(Items::Mapping(kv)) => Ok((kv, true)),
        Some(Items::Set(xs)) => Ok((to_pairs(xs)?, true)),
        Some(Items::Sequence(xs)) => Ok((to_pairs(xs)?, false)),
        // SymPy's `filldedent` wraps it.
        None => Err(value_error(
            "\nWhen a single argument is passed to subs it should be a dictionary of\nold: new \
             pairs or an iterable of (old, new) tuples."
                .into(),
        )),
    }
}

/// `old` of a pair: a name is a Symbol, a function class stays as it is,
/// anything else is sympified strictly.
fn old_arg(ctx: &Ctx<'_>, o: Value) -> Result<Value> {
    if let Some(name) = ctx.string_value(&o) {
        return Ok(Value::Expr(ctx.core.symbol(&name)));
    }
    if is_function_class(ctx, &o) || matches!(o, Value::Expr(_)) {
        return Ok(o);
    }
    strict(ctx, &o)
}

/// `new` of a pair: a string is parsed, a function class stays as it is.
fn new_arg(ctx: &Ctx<'_>, n: Value) -> Result<Value> {
    if is_function_class(ctx, &n) || matches!(n, Value::Expr(_)) {
        return Ok(n);
    }
    if ctx.string_value(&n).is_some() {
        return ctx.host.sympify(ctx.core, &n);
    }
    strict(ctx, &n)
}

fn strict(ctx: &Ctx<'_>, v: &Value) -> Result<Value> {
    let opts = SympifyOptions {
        strict: true,
        ..SympifyOptions::default()
    };
    ctx.host.sympify_with(ctx.core, v, &opts)
}

/// SymPy's `_aresame(old, new)` for the pairs it drops: the same object,
/// or equal objects of the same class.
fn same(ctx: &Ctx<'_>, a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Expr(x), Value::Expr(y)) => x == y,
        _ => ctx.host.same_object(a, b),
    }
}

/// An unordered collection's pairs as SymPy applies them: the function
/// classes first, then the expressions by decreasing size and sort key;
/// unless `simultaneous`, the replacements by an infinity or NaN moved to
/// the front (as SymPy's loop moves them).
fn order_pairs(
    ctx: &Ctx<'_>,
    seq: Vec<(Value, Value)>,
    simultaneous: bool,
) -> Result<Vec<(Value, Value)>> {
    let (mut out, exprs): (Vec<_>, Vec<_>) = seq
        .into_iter()
        .partition(|(o, _)| is_function_class(ctx, o));
    let olds = exprs
        .iter()
        .map(|(o, _)| ctx.convert(o))
        .collect::<Result<Vec<_>>>()?;
    let mut keys = bela_core::order::SortKeys;
    let nodes: Vec<f64> = olds.iter().map(bela_core::order::node_count).collect();
    let sk: Vec<_> = olds.iter().map(|e| keys.key(e)).collect();
    let mut idx: Vec<usize> = (0..olds.len()).collect();
    idx.sort_by(|&i, &j| {
        nodes[j]
            .partial_cmp(&nodes[i])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| sk[i].cmp(&sk[j]))
    });
    // A mapping keeps one replacement per key: equal keys from a set keep
    // the last one, as SymPy's `dict(sequence)`.
    let mut seen: Vec<&Expr> = vec![];
    let mut sorted = vec![];
    for &i in &idx {
        if seen.contains(&&olds[i]) {
            continue;
        }
        seen.push(&olds[i]);
        let last = (0..olds.len())
            .rev()
            .find(|&j| olds[j] == olds[i])
            .expect("itself");
        sorted.push(exprs[last].clone());
    }
    out.extend(sorted);
    if !simultaneous {
        let illegal = |v: &Value| {
            matches!(v, Value::Expr(e) if matches!(e.node(),
                Node::Special(Special::NaN | Special::Infinity
                    | Special::NegativeInfinity | Special::ComplexInfinity)))
        };
        let redo: Vec<usize> = (0..out.len()).filter(|&i| illegal(&out[i].1)).collect();
        for &i in redo.iter().rev() {
            let p = out.remove(i);
            out.insert(0, p);
        }
    }
    Ok(out)
}

/// `e.subs(arg1, arg2=None, **kwargs)`, with the hints `simultaneous` and
/// `hack2`.
pub fn subs(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let flag = |name: &str| -> Result<bool> {
        match crate::context::options::option(&a.varkw, name) {
            Some(v) => ctx.truthy(v),
            None => Ok(false),
        }
    };
    let simultaneous = flag("simultaneous")?;
    let hack2 = flag("hack2")?;
    let (items, unordered) = pairs(ctx, &a.value(1), &a.value(2))?;
    let mut seq = Vec::with_capacity(items.len());
    for (o, n) in items {
        let (o, n) = (old_arg(ctx, o)?, new_arg(ctx, n)?);
        if same(ctx, &o, &n) {
            continue;
        }
        seq.push((o, n));
    }
    if unordered {
        seq = order_pairs(ctx, seq, simultaneous)?;
    }
    let mut rv = a.value(0);
    if seq.is_empty() {
        return Ok(rv);
    }
    let c = ctx.core;
    if simultaneous {
        let m = c.dummy(Some("subs_m"), &[], None)?;
        let mut placeholders = bela_core::build::Placeholders::default();
        let mut heads = Vec::new();
        for (old, new) in &seq {
            let old_exp =
                matches!(old, Value::Expr(o) if matches!(o.node(), Node::Special(Special::E)));
            if is_function_class(ctx, old) || (old_exp && is_function_class(ctx, new)) {
                let source = if old_exp {
                    Some(FunctionRef::Builtin(Func::Exp))
                } else {
                    ctx.host.function_reference(old)?
                };
                let target = if let Some(head) = ctx.host.function_reference(new)? {
                    Some(HeadTarget::Function(head))
                } else if let Value::Expr(e) = new
                    && bela_core::lambda::is_lambda(e)
                {
                    Some(HeadTarget::Lambda(
                        e.clone(),
                        c.lambda_signature(e)?.args().len(),
                    ))
                } else {
                    None
                };
                let (Some(source), Some(target)) = (source, target) else {
                    return Err(NativeError::Core(Error::Type(
                        "simultaneous function substitution requires a function or Lambda".into(),
                    )));
                };
                heads.push((source, target));
                continue;
            }
            if is_function_class(ctx, new) {
                return Err(NativeError::Core(Error::Type(format!(
                    "cannot substitute the function {} for the expression {}",
                    ctx.host.to_str(new)?,
                    ctx.host.to_str(old)?
                ))));
            }
            let com = match new {
                Value::Expr(e) => {
                    bela_core::assume::ask(e, bela_core::assume::Fact::Commutative) != Some(false)
                }
                _ => true,
            };
            let given: &[(bela_core::assume::Fact, bool)] = if com {
                &[]
            } else {
                &[(bela_core::assume::Fact::Commutative, false)]
            };
            let d = c.dummy(Some("subs_d"), given, None)?;
            let dm = Value::Expr(c.mul([d.clone(), m.clone()])?);
            rv = step(ctx, &rv, old, &dm, true)?;
            let old = match old {
                Value::Expr(old) => Some(old),
                _ => None,
            };
            placeholders.insert(d, ctx.basic(new)?, old);
        }
        placeholders.insert(m, c.one(), None);
        let root = ctx.convert(&rv)?;
        return Ok(Value::Expr(ctx.detached(|| {
            let root = replace_heads(c, root, &heads)?;
            placeholders.release(&root, true)
        })?));
    }
    let for_matrix = |(old, new): &(Value, Value)| {
        matches!(old, Value::Expr(o) if matches!(o.node(), Node::Symbol(_))
            && ask(o, Fact::Commutative) == Some(false))
            && matches!(new, Value::Expr(n) if is_explicit(n))
    };
    if seq.iter().filter(|pair| for_matrix(pair)).count() > 1 {
        return matrices_together(ctx, rv, &seq, for_matrix, hack2);
    }
    for (old, new) in &seq {
        rv = step(ctx, &rv, old, new, hack2)?;
    }
    Ok(rv)
}

/// The substitution with matrices for several noncommutative symbols. A
/// matrix takes the other factors of its product into its entries, where the
/// next matrix would come in as an entry: symbols stand for the matrices until
/// all are there.
fn matrices_together(
    ctx: &Ctx<'_>,
    mut rv: Value,
    seq: &[(Value, Value)],
    for_matrix: impl Fn(&(Value, Value)) -> bool,
    hack2: bool,
) -> Result<Value> {
    let c = ctx.core;
    let mut held: Vec<(Expr, Value)> = vec![];
    for pair in seq {
        let (old, new) = pair;
        for (_, matrix) in &mut held {
            *matrix = step(ctx, matrix, old, new, hack2)?;
        }
        if for_matrix(pair) {
            let placeholder = c.dummy(Some("M"), &[(Fact::Commutative, false)], None)?;
            rv = step(ctx, &rv, old, &Value::Expr(placeholder.clone()), hack2)?;
            held.push((placeholder, new.clone()));
        } else {
            rv = step(ctx, &rv, old, new, hack2)?;
        }
    }
    let mut placeholders = bela_core::build::Placeholders::default();
    for (placeholder, matrix) in held {
        placeholders.insert(placeholder, ctx.basic(&matrix)?, None);
    }
    let root = ctx.convert(&rv)?;
    Ok(Value::Expr(
        ctx.detached(|| placeholders.release(&root, true))?,
    ))
}

enum HeadTarget {
    Function(FunctionRef),
    Lambda(Expr, usize),
}

impl HeadTarget {
    fn accepts(&self, n: usize) -> bool {
        match self {
            Self::Function(f) => f.accepts(n),
            Self::Lambda(_, arity) => n == *arity,
        }
    }
}

/// Replace heads on the input tree, never on applications produced by a
/// replacement. Expression slots are still masked, so their new contents
/// are not visited either.
fn replace_heads(
    c: &bela_core::Context,
    mut root: Expr,
    heads: &[(FunctionRef, HeadTarget)],
) -> bela_core::Result<Expr> {
    use bela_core::build::binder::NewFunction;
    if heads.is_empty() {
        return Ok(root);
    }
    for (old, new) in heads {
        let new = match new {
            HeadTarget::Function(f) => NewFunction::Function(f),
            HeadTarget::Lambda(l, _) => NewFunction::Lambda(l),
        };
        root = c.function_scopes_apart(&root, old, new)?;
    }
    let mut rebuilt = std::collections::HashMap::<Expr, Expr>::new();
    for node in bela_core::traverse::post_order(std::slice::from_ref(&root)) {
        let original = bela_core::order::sympy_args(&node);
        let args: Vec<_> = original
            .iter()
            .map(|a| rebuilt.get(a).unwrap_or(a).clone())
            .collect();
        let replacement = heads.iter().find_map(|(old, new)| {
            let exp_power = matches!(old, FunctionRef::Builtin(Func::Exp))
                && matches!(node.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)));
            let applied_args = if exp_power { &args[1..] } else { &args[..] };
            (new.accepts(applied_args.len()) && (exp_power || old.applied_in(&node)))
                .then_some((new, applied_args))
        });
        let result = match replacement {
            Some((HeadTarget::Function(f), a)) => f.apply(c, a)?,
            Some((HeadTarget::Lambda(l, _), a)) => c.lambda_call(l, a)?,
            None if args != original => c.rebuild(node.node(), args)?,
            None => node.clone(),
        };
        rebuilt.insert(node, result);
    }
    Ok(rebuilt.remove(&root).unwrap_or(root))
}

/// `e` with the variables of binders kept apart from what the replacement
/// of the function `old` by `new` makes:
/// `Integral(f(x), (x, 0, 1)).subs(f, Lambda(t, t*x))`,
/// `ConditionSet(f(x), f(x) < g(x)).subs(f, g)`.
fn scopes_apart(ctx: &Ctx<'_>, e: &Value, old: &Value, new: &Value) -> Result<Value> {
    use bela_core::build::binder::NewFunction;
    let Value::Expr(root) = e else {
        return Ok(e.clone());
    };
    let Some(old) = ctx.host.function_reference(old)? else {
        return Ok(e.clone());
    };
    let class = ctx.host.function_reference(new)?;
    let new = match (&class, new) {
        (Some(f), _) => NewFunction::Function(f),
        (None, Value::Expr(l)) if bela_core::lambda::is_lambda(l) => NewFunction::Lambda(l),
        _ => NewFunction::Other,
    };
    let apart = ctx.detached(|| ctx.core.function_scopes_apart(root, &old, new))?;
    Ok(Value::Expr(apart))
}

/// `e._subs(old, new)`; a function class as `old` (`f(x).subs(f, g)`)
/// replaces its applications (through the host, which calls the classes).
fn step(ctx: &Ctx<'_>, e: &Value, old: &Value, new: &Value, hack2: bool) -> Result<Value> {
    let new_fc = is_function_class(ctx, new);
    let old_e = matches!(old, Value::Expr(o) if matches!(o.node(), Node::Special(Special::E)));
    if is_function_class(ctx, old) || (new_fc && old_e) {
        let e = scopes_apart(ctx, e, old, new)?;
        return ctx.host.subs_function(&e, old, new);
    }
    if new_fc {
        return Err(NativeError::Core(Error::Type(format!(
            "cannot substitute the function {} for the expression {}",
            ctx.host.to_str(new)?,
            ctx.host.to_str(old)?
        ))));
    }
    let (e, old, new) = (ctx.convert(e)?, ctx.convert(old)?, ctx.convert(new)?);
    let c = ctx.core;
    let r = ctx.detached(|| {
        if hack2 {
            c.subs_hack2(&e, &old, &new)
        } else {
            c.subs(&e, &old, &new)
        }
    })?;
    Ok(Value::Expr(r))
}

/// The pairs `e.subs(*args, **kwargs)` applies one after another, as
/// engine expressions in [`subs`]'s order, with its `hack2` flag; None
/// when it would do anything else (`simultaneous`, a function class, a
/// value that is not an expression, an argument error). For running
/// many entries' `subs` at once (`crate::par`).
pub fn subs_pairs(
    ctx: &Ctx<'_>,
    args: &[Value],
    kwargs: &[(&str, Value)],
) -> Result<Option<(Vec<(Expr, Expr)>, bool)>> {
    let mut hack2 = false;
    for (k, v) in kwargs {
        match (*k, v) {
            ("simultaneous", Value::Bool(false)) => {}
            ("hack2", Value::Bool(b)) => hack2 = *b,
            _ => return Ok(None),
        }
    }
    let (arg1, arg2) = match args {
        [a] => (a, &Value::None),
        [a, b] => (a, b),
        _ => return Ok(None),
    };
    let Ok((items, unordered)) = pairs(ctx, arg1, arg2) else {
        return Ok(None);
    };
    let mut seq = Vec::with_capacity(items.len());
    for (o, n) in items {
        let (Ok(o), Ok(n)) = (old_arg(ctx, o), new_arg(ctx, n)) else {
            return Ok(None);
        };
        if is_function_class(ctx, &o) || is_function_class(ctx, &n) {
            return Ok(None);
        }
        if same(ctx, &o, &n) {
            continue;
        }
        seq.push((o, n));
    }
    if unordered {
        seq = order_pairs(ctx, seq, false)?;
    }
    let mut out = Vec::with_capacity(seq.len());
    for (o, n) in seq {
        let (Value::Expr(o), Value::Expr(n)) = (o, n) else {
            return Ok(None);
        };
        out.push((o, n));
    }
    Ok(Some((out, hack2)))
}

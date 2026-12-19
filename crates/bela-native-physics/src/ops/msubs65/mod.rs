//! Mechanics substitutions through live source helpers and existing expression protocols.
//!
//! `_crawl(expr, _sub_func, sub_dict)` of native expressions, with the
//! source helpers unchanged, is the engine's memoised [`Crawl`]: SymPy's
//! walk of the expression tree, without walking a shared subexpression
//! once per path to it. One `msubs` call shares that memo across the
//! entries of its matrix.
use std::cell::RefCell;

use crate::object::{attr, base, callable, generator, iter, slot};
use crate::op::{Lit, Op, Ty, kwonly, pos, varargs, varkw};
use crate::{Args, Ctx, Items, Result, Value};
use bela_core::Expr;
use bela_core::hash::ExprMap;
use bela_physics::mechanics::{Crawl, native_nodes};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
const HOME: &str = "sympy.physics.mechanics.functions";
fn next(c: &Ctx<'_>, iterator: &Value) -> Result<Option<Value>> {
    crate::with_iter_host(c.host, || c.host.next_item(iterator))
}
fn collect(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = iter::of(c, value)?;
    let mut values = vec![];
    while let Some(value) = next(c, &iterator)? {
        values.push(value);
    }
    Ok(values)
}
fn construct(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Class(name) = function
    {
        if matches!(name.as_ref(), "Mul" | "sin" | "cos") {
            let args = args
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(match name.as_ref() {
                "Mul" => c.core.mul(args)?,
                "sin" => c.core.func(bela_core::Func::Sin, &args)?,
                _ => c.core.func(bela_core::Func::Cos, &args)?,
            }));
        }
    }
    base::construct(c, function, args, vec![])
}
fn rebuild(c: &Ctx<'_>, expr: &Value, constructor: &Value, args: Vec<Value>) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Expr(expr) = expr
    {
        let owner = expr.context();
        let args = args
            .iter()
            .map(|v| owner.import(&c.sympify_expr(v)?).map_err(Into::into))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(owner.rebuild(expr.node(), args)?));
    }
    base::construct(c, constructor, args, vec![])
}
fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    let default = match name {
        "Matrix" => Value::Class("MutableDenseMatrix".into()),
        "Vector" => Value::ClassIdentity(crate::ops::physics_vector_owner108::CLASS.identity()),
        "Dyadic" => {
            Value::ClassIdentity(crate::ops::physics_vector_records::dyadic_state::CLASS.identity())
        }
        "tan" | "sin" | "cos" | "Mul" => Value::Class(name.into()),
        _ => Value::Builtin(name),
    };
    base::global_value(c, HOME, name, default)
}
fn invoke(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let function = global(c, name)?;
    construct(c, &function, args)
}
fn unpack(c: &Ctx<'_>, value: &Value, count: usize) -> Result<Vec<Value>> {
    let iterator = iter::of(c, value)?;
    let mut values = Vec::with_capacity(count);
    for got in 0..count {
        let Some(value) = next(c, &iterator)? else {
            return Err(bela_core::Error::InvalidArgument(format!(
                "not enough values to unpack (expected {count}, got {got})"
            ))
            .into());
        };
        values.push(value);
    }
    if next(c, &iterator)?.is_some() {
        return Err(bela_core::Error::InvalidArgument(format!(
            "too many values to unpack (expected {count})"
        ))
        .into());
    }
    Ok(values)
}
fn arg(c: &Ctx<'_>, value: &Value, index: i64) -> Result<Value> {
    slot::get_item(c, &attr::get(c, value, "args")?, &Value::int(index))
}
fn flag(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    c.truthy(&attr::get(c, value, name)?)
}
fn comparison(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare(op, left, right)?)
}
fn sub_func(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    let mapping = a.value(1);
    if if matches!(mapping, Value::Dict(_)) {
        c.host.mapping_contains(&mapping, &expr)?
    } else {
        slot::contains(c, &mapping, &expr)?
    } {
        return slot::get_item(c, &mapping, &expr);
    }
    if !c.truthy(&attr::get(c, &expr, "args")?)? || flag(c, &expr, "is_Derivative")? {
        return Ok(expr);
    }
    Ok(Value::None)
}
fn tan_replace(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    if c.host.instance_of(&expr, &global(c, "tan")?)? {
        let sin = global(c, "sin")?;
        let args = collect(c, &attr::get(c, &expr, "args")?)?;
        let numerator = construct(c, &sin, args)?;
        let cos = global(c, "cos")?;
        let args = collect(c, &attr::get(c, &expr, "args")?)?;
        let denominator = construct(c, &cos, args)?;
        return c.host.div(c.core, &numerator, &denominator);
    }
    if !c.truthy(&attr::get(c, &expr, "args")?)? || flag(c, &expr, "is_Derivative")? {
        return Ok(expr);
    }
    Ok(Value::None)
}
fn fraction(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expr = a.value(0);
    if !c.host.instance_of(&expr, &global(c, "Mul")?)? {
        return Ok(Value::Tuple(vec![expr, Value::int(1)]));
    }
    let mut numerator = vec![];
    let mut denominator = vec![];
    let iterator = iter::of(c, &attr::get(c, &expr, "args")?)?;
    while let Some(value) = next(c, &iterator)? {
        if flag(c, &value, "is_Pow")? && comparison(c, "<", &arg(c, &value, 1)?, &Value::int(0))? {
            denominator.push(c.host.div(c.core, &Value::int(1), &value)?);
        } else {
            numerator.push(value);
        }
    }
    if denominator.is_empty() {
        return Ok(Value::Tuple(vec![expr, Value::int(1)]));
    }
    let numerator = invoke(c, "Mul", numerator)?;
    let denominator = invoke(c, "Mul", denominator)?;
    Ok(Value::Tuple(vec![numerator, denominator]))
}
thread_local! {
    /// The memoised crawl of the `msubs` call running on this thread, so
    /// its matrix entries share their common parts; `None` between calls.
    static SCOPE: RefCell<Option<Crawl>> = const { RefCell::new(None) };
}

/// Restores the enclosing `msubs` call's crawl when a call ends.
struct Scope(Option<Crawl>);
impl Scope {
    fn enter(crawl: Option<Crawl>) -> Self {
        Self(SCOPE.with(|s| std::mem::replace(&mut *s.borrow_mut(), crawl)))
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let outer = self.0.take();
        SCOPE.with(|s| *s.borrow_mut() = outer);
    }
}

/// Whether `f` is the table operation `op` (`name` on a host without a
/// runtime), not a replacement.
fn is_op(c: &Ctx<'_>, f: &Value, op: &'static Op, name: &str) -> bool {
    matches!(f, Value::Builtin(n) if *n == name)
        || c.host.native_function(f).is_some_and(|o| std::ptr::eq(o, op))
}

/// The native expression `v` is, without coercion; `None` for any other
/// object, including an instance of a Python subclass of a native class
/// (its own methods may answer differently).
fn native_expr(c: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    if let Value::Expr(e) = v {
        return Ok(Some(e.clone()));
    }
    let Some(e) = c.host.native_expression(v)? else {
        return Ok(None);
    };
    Ok((c.host.type_name(v) == bela_core::order::class_name(&e)).then_some(e))
}

/// `sub_dict` as the engine's map, when looking a native expression up in
/// it is exactly Python's `expr in sub_dict`: a plain dict whose keys and
/// values are native expressions (values may be Python numbers, which the
/// rebuild sympifies). `None` otherwise.
fn expr_map(c: &Ctx<'_>, mapping: &Value) -> Result<Option<ExprMap<Expr>>> {
    let owned;
    let pairs = match mapping {
        Value::Dict(pairs) => pairs,
        _ if c.host.builtin_type_is(mapping, "dict", true)? => match c.host.items(mapping)? {
            Some(Items::Mapping(pairs)) => {
                owned = pairs;
                &owned
            }
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };
    let mut map = ExprMap::default();
    for (key, value) in pairs {
        let Some(key) = native_expr(c, key)? else {
            return Ok(None);
        };
        let value = match value {
            Value::Int(_) | Value::Float(_) => c.sympify_expr(value)?,
            _ => match native_expr(c, value)? {
                Some(value) => value,
                None => return Ok(None),
            },
        };
        if !native_nodes(&key) || !native_nodes(&value) {
            return Ok(None);
        }
        map.insert(key, value);
    }
    Ok(Some(map))
}

/// `_crawl(expr, _sub_func, sub_dict)` by the engine's [`Crawl`], when the
/// source helpers are unchanged and every node it rebuilds is native;
/// `None` for the source's own walk.
fn native_crawl(c: &Ctx<'_>, a: &Args) -> Result<Option<Value>> {
    let Some(expr) = native_expr(c, &a.value(0))? else {
        return Ok(None);
    };
    if a.varargs.len() != 1
        || !a.varkw.is_empty()
        || !is_op(c, &a.value(1), &SUB_FUNC, "_sub_func")
        || !matches!(c.host.module_operation(HOME, "_crawl")?, Value::Builtin(_))
    {
        return Ok(None);
    }
    let Some(map) = expr_map(c, &a.varargs[0])? else {
        return Ok(None);
    };
    // `_sub_func` returns the dictionary's own value object.
    if map.contains_key(&expr) {
        return Ok(None);
    }
    let shared = SCOPE.with(|s| {
        let mut s = s.try_borrow_mut().ok()?;
        let crawl = s.as_mut().filter(|crawl| *crawl.map() == map)?;
        Some(crawl.apply(&expr))
    });
    let image = match shared {
        Some(image) => image,
        None => Crawl::new(map).apply(&expr),
    };
    Ok(image.map(Value::Expr))
}

/// Source generator: globals and node callbacks are looked up on each next().
fn crawl(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if let Some(image) = native_crawl(c, a)? {
        return Ok(image);
    }
    let expr = a.value(0);
    let function = a.value(1);
    let mut args = vec![expr.clone()];
    args.extend(a.varargs.clone());
    let value = base::construct(c, &function, args, a.varkw.clone())?;
    if !c.host.same_object(&value, &Value::None) {
        return Ok(value);
    }
    let iterator = iter::of(c, &attr::get(c, &expr, "args")?)?;
    let captures = vec![
        iterator,
        function,
        Value::Tuple(a.varargs.clone()),
        Value::Tuple(
            a.varkw
                .iter()
                .map(|(k, v)| Value::Tuple(vec![Value::str(k), v.clone()]))
                .collect(),
        ),
    ];
    let arguments = generator::generator(captures, |c, captures| {
        let Some(node) = next(c, &captures[0])? else {
            return Ok(None);
        };
        let function = global(c, "_crawl")?;
        let mut args = vec![node, captures[1].clone()];
        args.extend(collect(c, &captures[2])?);
        let kwargs = collect(c, &captures[3])?
            .into_iter()
            .map(|pair| {
                let pair = unpack(c, &pair, 2)?;
                Ok((c.host.to_str(&pair[0])?, pair[1].clone()))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(base::construct(c, &function, args, kwargs)?))
    });
    let constructor = attr::get(c, &expr, "func")?;
    let args = collect(c, &arguments)?;
    rebuild(c, &expr, &constructor, args)
}
/// The source _smart_subs local recursion; no additional callable owner model.
fn recur(c: &Ctx<'_>, expr: Value, mapping: &Value) -> Result<Value> {
    let pair = invoke(c, "_fraction_decomp", vec![expr.clone()])?;
    let pair = unpack(c, &pair, 2)?;
    let mut expr = expr;
    if comparison(c, "!=", &pair[1], &Value::int(1))? {
        let denominator = recur(c, pair[1].clone(), mapping)?;
        // Verified SymPy defect: a Python integer replacement has no evalf.
        // Box the local denominator for the probe and exact quotient, without
        // changing the dictionary or ordinary substitution-value identity.
        let denominator = if c.host.type_name(&denominator) == "int" {
            c.sympify(&denominator)?
        } else {
            denominator.clone()
        };
        let evaluated = attr::call(c, &denominator, "evalf", vec![])?;
        if comparison(c, "==", &evaluated, &Value::int(0))? {
            expr = invoke(c, "simplify", vec![expr])?;
        } else {
            let numerator = recur(c, pair[0].clone(), mapping)?;
            return c.host.div(c.core, &numerator, &denominator);
        }
    }
    let value = invoke(c, "_sub_func", vec![expr.clone(), mapping.clone()])?;
    if !c.host.same_object(&value, &Value::None) {
        return Ok(value);
    }
    let iterator = iter::of(c, &attr::get(c, &expr, "args")?)?;
    let arguments = generator::generator(vec![iterator, mapping.clone()], |c, captures| {
        let Some(node) = next(c, &captures[0])? else {
            return Ok(None);
        };
        recur(c, node, &captures[1]).map(Some)
    });
    let constructor = attr::get(c, &expr, "func")?;
    rebuild(c, &expr, &constructor, collect(c, &arguments)?)
}
fn smart(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let crawl = global(c, "_crawl")?;
    let replace = global(c, "_tan_repl_func")?;
    let expr = base::construct(c, &crawl, vec![a.value(0), replace], vec![])?;
    recur(c, expr, &a.value(1))
}
/// The two actual source lambdas, using the established GC-visible function API.
fn local(op: &'static Op, captures: Vec<Value>, names: &'static [&'static str]) -> Value {
    callable::function(callable::Function {
        op,
        captures: Value::Tuple(captures),
        capture_names: names,
        defaults: vec![],
        name: "<lambda>",
        qualname: "msubs.<locals>.<lambda>",
        module: HOME,
    })
}
fn regular(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let crawl = global(c, "_crawl")?;
    let substitute = global(c, "_sub_func")?;
    base::construct(c, &crawl, vec![a.value(1), substitute, a.value(2)], vec![])
}
fn element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let captures = unpack(c, &a.value(0), 2)?;
    base::construct(
        c,
        &captures[0],
        vec![a.value(1), captures[1].clone()],
        vec![],
    )
}
fn msubs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mapping = invoke(c, "dict_merge", a.varargs.clone())?;
    let mut expr = a.value(0);
    // C's immutable matrix snapshot is the same mathematical Basic as its
    // expression codec; mutable handles must retain their container slots.
    if !c.host.exports_containers()
        && let Some(matrix) = matrix_owner::get(&(&expr))
        && matches!(
            matrix.1,
            crate::MatrixClass::ImmutableDense | crate::MatrixClass::ImmutableSparse
        )
    {
        expr = Value::Expr(c.sympify_expr(&expr)?);
    }
    let smart = c.truthy(&a.value(2))?;
    let function = if smart {
        global(c, "_smart_subs")?
    } else if attr::has(c, &expr, "msubs")? {
        return attr::call(c, &expr, "msubs", vec![mapping]);
    } else {
        local(&REGULAR, vec![], &[])
    };
    // Every entry's `_crawl` shares one memo (see `native_crawl`).
    let _scope = Scope::enter(if smart {
        None
    } else {
        expr_map(c, &mapping)?.map(Crawl::new)
    });
    let classes = [
        global(c, "Matrix")?,
        global(c, "Vector")?,
        global(c, "Dyadic")?,
    ];
    let mut is_container = false;
    for class in classes {
        if c.host.instance_of(&expr, &class)? {
            is_container = true;
            break;
        }
    }
    if is_container {
        let method = attr::get(c, &expr, "applyfunc")?;
        let callback = local(&ELEMENT, vec![function, mapping], &["func", "sub_dict"]);
        base::construct(c, &method, vec![callback], vec![])
    } else {
        base::construct(c, &function, vec![expr, mapping], vec![])
    }
}
pub static MSUBS: Op = Op::function(
    "msubs",
    "sympy.physics.mechanics.functions.msubs",
    &[
        pos("expr", Ty::Any),
        varargs("sub_dicts", Ty::Any),
        kwonly("smart", Ty::Any, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    msubs,
)
.borrow_objects();
pub static CRAWL: Op = Op::function(
    "_crawl",
    "sympy.physics.mechanics.functions._crawl",
    &[
        pos("expr", Ty::Any),
        pos("func", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    crawl,
)
.borrow_objects();
pub static SUB_FUNC: Op = Op::function(
    "_sub_func",
    "sympy.physics.mechanics.functions._sub_func",
    &[pos("expr", Ty::Any), pos("sub_dict", Ty::Any)],
    Ty::Any,
    sub_func,
)
.borrow_objects();
pub static TAN_REPL_FUNC: Op = Op::function(
    "_tan_repl_func",
    "sympy.physics.mechanics.functions._tan_repl_func",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    tan_replace,
)
.borrow_objects();
pub static FRACTION_DECOMP: Op = Op::function(
    "_fraction_decomp",
    "sympy.physics.mechanics.functions._fraction_decomp",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    fraction,
)
.borrow_objects();
pub static SMART_SUBS: Op = Op::function(
    "_smart_subs",
    "sympy.physics.mechanics.functions._smart_subs",
    &[pos("expr", Ty::Any), pos("sub_dict", Ty::Any)],
    Ty::Any,
    smart,
)
.borrow_objects();
// Source-local lambda bodies have no source docstring or independent public home.
static REGULAR: Op = Op::function(
    "_msubs_regular65",
    "sympy_bela._runtime.msubs_regular65",
    &[
        pos("captures", Ty::Any),
        pos("expr", Ty::Any),
        pos("sub_dict", Ty::Any),
    ],
    Ty::Any,
    regular,
)
.borrow_objects();
static ELEMENT: Op = Op::function(
    "_msubs_element65",
    "sympy_bela._runtime.msubs_element65",
    &[pos("captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    element,
)
.borrow_objects();
crate::register_ops! {MSUBS, CRAWL, SUB_FUNC, TAN_REPL_FUNC, FRACTION_DECOMP, SMART_SUBS, REGULAR, ELEMENT}

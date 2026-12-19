//! Host-neutral boundary codecs shared by the tensor slimming operations.
//! Mathematical algorithms stay in bela-tensor; callbacks use the existing
//! object protocol, including the caller's context (never a fresh NativeHost).
use crate::context::readers::{type_error, value_error};
use crate::object::{attr, base};
use crate::{Ctx, Result, SympifyOptions, Value};
use bela_core::Expr;

/// Collect without the legacy `next_item` expression codec: callback-owned
/// subclasses/None must remain the exact yielded runtime objects until the
/// kernel chooses a scalar conversion.
pub fn list(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(v) | Value::Tuple(v) | Value::Set(v) | Value::FrozenSet(v) => Ok(v.clone()),
        Value::Dict(v) => Ok(v.iter().map(|(k, _)| k.clone()).collect()),
        Value::Str(s) => Ok(s.chars().map(|ch| Value::str(&ch.to_string())).collect()),
        _ => {
            let iterator = c.host.iterator(v)?;
            let mut out = Vec::new();
            while let Some(value) = c.host.next_object(&iterator)? {
                out.push(value);
            }
            Ok(out)
        }
    }
}
pub fn owned_array(v: &Value) -> bool {
    bela_native_tensor_support::ARRAY.get(v).is_some()
        || matches!(v, Value::Expr(e) if bela_tensor::array::expr::is_native(e))
}
pub fn none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}
pub fn sym(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if owned_array(v) {
        return c.convert(v);
    }
    if let Some(e) = c.host.basic_expr(v)? {
        return Ok(e);
    }
    let v = c.host.sympify_with(
        c.core,
        v,
        &SympifyOptions {
            strict: true,
            ..Default::default()
        },
    )?;
    c.convert(&v)
}
pub fn exprs(c: &Ctx<'_>, v: &[Value]) -> Result<Vec<Expr>> {
    v.iter().map(|v| sym(c, v)).collect()
}
pub fn sequence(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    exprs(c, &list(c, v)?)
}
pub fn expressions(v: Vec<Expr>) -> Value {
    Value::List(v.into_iter().map(Value::Expr).collect())
}
pub fn optional(v: Option<Expr>) -> Value {
    v.map(Value::Expr).unwrap_or(Value::None)
}
pub fn integer(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.host.int(v)?.to_i64().ok_or_else(|| {
        bela_core::Error::Overflow("Python int too large to convert to C long".into()).into()
    })
}
pub fn usize_value(c: &Ctx<'_>, v: &Value, error: &str) -> Result<usize> {
    usize::try_from(integer(c, v)?).map_err(|_| value_error(error))
}
pub fn axes(c: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    list(c, v)?
        .iter()
        .map(|v| usize_value(c, v, "negative axis"))
        .collect()
}
pub fn groups(c: &Ctx<'_>, v: &[Value]) -> Result<Vec<Vec<usize>>> {
    v.iter().map(|v| axes(c, v)).collect()
}
pub fn ints(v: impl IntoIterator<Item = usize>) -> Value {
    Value::List(v.into_iter().map(|i| Value::int_u64(i as u64)).collect())
}
pub fn int_tuple(v: impl IntoIterator<Item = usize>) -> Value {
    Value::Tuple(v.into_iter().map(|i| Value::int_u64(i as u64)).collect())
}
pub fn tuples(v: Vec<Vec<usize>>) -> Value {
    Value::List(v.into_iter().map(int_tuple).collect())
}
pub fn keyword(kw: &[(String, Value)], key: &str) -> Option<Value> {
    kw.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}
pub fn flag(c: &Ctx<'_>, kw: &[(String, Value)], key: &str) -> Result<bool> {
    keyword(kw, key)
        .map(|v| c.host.truthy(&v))
        .unwrap_or(Ok(false))
}
pub fn text(c: &Ctx<'_>, v: &Value) -> Result<String> {
    c.string_value(v).ok_or_else(|| type_error("expected str"))
}
pub fn instance(c: &Ctx<'_>, v: &Value, module: &str, name: &str) -> Result<bool> {
    if name == "MatrixBase"
        && module.starts_with("sympy.matrices")
        && bela_native_matrix_support::get(v).is_some()
    {
        return Ok(true);
    }
    // Builtin C containers have concrete layouts rather than Python ABC
    // registrations. This is their actual iteration protocol, not a caller tag.
    if module == "collections.abc" && name == "Iterable" {
        if matches!(
            v,
            Value::List(_)
                | Value::Tuple(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
                | Value::Str(_)
                | Value::Bytes(_)
                | Value::Iter(_)
        ) || bela_native_matrix_support::get(v).is_some()
            || bela_native_tensor_support::ARRAY.get(v).is_some()
        {
            return Ok(true);
        }
        if let Value::Expr(e) = v
            && (matches!(
                e.node(),
                bela_core::Node::Compound(
                    bela_core::Compound::Tuple | bela_core::Compound::FiniteSet,
                    _
                )
            ) || bela_tensor::array::expr::is_native(e)
                || bela_tensor::array::expr::is_native_dict(e))
        {
            return Ok(true);
        }
    }
    let cls = base::global_value(c, module, name, Value::Class(name.into()))?;
    c.host.instance_of(v, &cls)
}
pub fn constructor(c: &Ctx<'_>, module: &str, name: &str, args: Vec<Value>) -> Result<Value> {
    let cls = base::global_value(c, module, name, Value::Class(name.into()))?;
    if !c.host.exports_containers() && matches!(&cls,Value::Class(n) if n.as_ref()==name) {
        let flags = match name {
            "Array" | "ImmutableDenseNDimArray" => Some((false, true)),
            "ImmutableSparseNDimArray" => Some((true, true)),
            "MutableDenseNDimArray" => Some((false, false)),
            "MutableSparseNDimArray" => Some((true, false)),
            _ => None,
        };
        if let Some((sparse, immutable)) = flags {
            return super::slim_te1_array_storage::create(
                c,
                args.first().cloned().unwrap_or(Value::None),
                args.get(1).cloned().unwrap_or(Value::None),
                sparse,
                immutable,
            );
        }
        if matches!(name, "Indexed" | "IndexedBase" | "Idx") {
            return call_table(
                c,
                "_slim_te1_indexed_new",
                vec![
                    Value::str(name),
                    args.first().cloned().unwrap_or(Value::None),
                    Value::List(args.get(1..).unwrap_or(&[]).to_vec()),
                ],
                vec![],
            );
        }
    }
    base::construct(c, &cls, args, vec![])
}
pub fn permutation(c: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    if !c.host.exports_containers() {
        if let Some(array) = (crate::kernel::combinatorics().try_af)(c, v)? {
            return Ok(array);
        }
        if matches!(v, Value::List(_) | Value::Tuple(_)) {
            return axes(c, v);
        }
    }
    let p = if instance(c, v, "sympy.combinatorics.permutations", "Permutation")? {
        v.clone()
    } else {
        constructor(
            c,
            "sympy.combinatorics.permutations",
            "Permutation",
            vec![v.clone()],
        )?
    };
    axes(c, &attr::get(c, &p, "array_form")?)
}
pub fn names(c: &Ctx<'_>, v: &Value) -> Result<Vec<String>> {
    if c.string_value(v).is_none() {
        return Err(value_error("expecting a string"));
    }
    let op = crate::ops::find("symbols").ok_or_else(|| type_error("missing symbols operation"))?;
    let args = crate::bind(op, vec![v.clone()], vec![("seq", Value::Bool(true))])?;
    list(c, &op.run(c, &args)?)?
        .iter()
        .map(|x| text(c, &attr::get(c, x, "name")?))
        .collect()
}
pub fn call_table(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> Result<Value> {
    let op =
        crate::ops::find(name).ok_or_else(|| type_error(format!("missing operation {name}")))?;
    op.run(c, &crate::bind(op, args, kwargs)?)
}
pub fn deprecation(c: &Ctx<'_>, msg: &str, version: &str, target: &str) -> Result<()> {
    let f = base::global_value(
        c,
        "sympy.utilities.exceptions",
        "sympy_deprecation_warning",
        Value::None,
    )?;
    if !none(c, &f) {
        c.host.call_kw_preserving(
            &f,
            vec![Value::str(msg)],
            vec![
                ("deprecated_since_version".into(), Value::str(version)),
                ("active_deprecations_target".into(), Value::str(target)),
                ("stacklevel".into(), Value::int(3)),
            ],
        )?;
    }
    Ok(())
}

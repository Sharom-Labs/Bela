//! Array differentiation policy over the common derivative parser/decisions
//! and explicit gradient kernel. Runtime hooks only invoke actual overrides.
use super::*;
use crate::derivative_policy;
use crate::op::{varargs, varkw};
use bela_core::{Compound, Expr, Node};
use bela_tensor::array::snapshot::Class;

pub static DIFF: Op = Op::method(
    "NDimArray.diff",
    "sympy.tensor.array.ndim_array.NDimArray.diff",
    "NDimArray",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    diff,
)
.borrow_objects();

fn optional_array(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Arc<ArrayValue>>> {
    if let Some(a) = bela_native_tensor_support::ARRAY.retain(value) {
        return Ok(Some(a));
    }
    if let Some(a) = bela_native_tensor_support::owner::snapshot(ctx, value)? {
        return Ok(Some(a));
    }
    if let Value::Expr(e) = value
        && ar::expr::is_array(e)
    {
        return Ok(Some(Arc::new(ArrayValue {
            live: Default::default(),
            snapshot: Snapshot::from_packed(e)?,
            raw: Default::default(),
            source: None,
        })));
    }
    Ok(None)
}

fn frozen(ctx: &Ctx<'_>, value: Value) -> Result<Value> {
    if let Some(a) = optional_array(ctx, &value)? {
        if let Some(source) = &a.source
            && ctx.host.array_member_override(source, "as_immutable")
        {
            return ctx.host.call_method(source, "as_immutable", vec![], vec![]);
        }
        return Ok(bela_native_tensor_support::value(Arc::new(a.freeze(ctx)?)));
    }
    if ctx.host.has_attr(&value, "as_immutable") {
        return ctx.host.call_method(&value, "as_immutable", vec![], vec![]);
    }
    Ok(value)
}

fn expression(ctx: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Some(a) = bela_native_tensor_support::ARRAY.get(value) {
        if let Some(source) = &a.source
            && let Some(e) = ctx.host.basic_expr(source)?
        {
            return Ok(e);
        }
        return Ok(ar::expr::pack_stored(ctx.core, a.materialize(ctx)?)?);
    }
    ctx.sympify_expr(value)
}

fn sequence(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    Ok(match value {
        Value::Tuple(v) | Value::List(v) => Some(v.clone()),
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(Value::Expr).collect())
        }
        Value::Foreign(_)
            if matches!(
                ctx.host.type_name(value).as_str(),
                "tuple" | "list" | "Tuple"
            ) =>
        {
            // Borrowed symbolic Tuples and Python lists are sequences too,
            // not necessarily actual CPython tuple objects.
            Some(crate::object::iter::items(ctx, value)?)
        }
        _ => None,
    })
}

fn variable(ctx: &Ctx<'_>, value: Value) -> Result<Value> {
    if let Some(items) = sequence(ctx, &value)? {
        if let Some(first) = items.first()
            && sequence(ctx, first)?.is_some()
        {
            let tree = sequence_expression(ctx, first)?;
            let array = ar::expr::scan(&tree)?;
            let snapshot = Snapshot::checked(array, vec![], Class::ImmutableDense, false)?;
            return Ok(Value::Tuple(vec![
                bela_native_tensor_support::value(Arc::new(ArrayValue {
                    live: Default::default(),
                    snapshot,
                    source: None,
                    raw: Default::default(),
                })),
                items.get(1).cloned().unwrap_or(Value::int(1)),
            ]));
        }
        return Ok(Value::Tuple(
            items
                .into_iter()
                .map(|item| frozen(ctx, item))
                .collect::<Result<_>>()?,
        ));
    }
    frozen(ctx, value)
}
fn sequence_expression(ctx: &Ctx<'_>, value: &Value) -> Result<Expr> {
    if let Some(items) = sequence(ctx, value)? {
        let args = items
            .iter()
            .map(|v| sequence_expression(ctx, v))
            .collect::<Result<Vec<_>>>()?;
        Ok(ctx.core.tuple(&args)?)
    } else {
        expression(ctx, value)
    }
}

fn scalar_diff(ctx: &Ctx<'_>, value: Value, variable: &Expr) -> Result<Value> {
    if value.is_none() || matches!(&value, Value::Expr(e) if bela_core::indexed::is_null(e)) {
        return Err(Error::Attribute("'NoneType' object has no attribute 'diff'".into()).into());
    }
    if ctx.host.overrides(&value, "diff") {
        return ctx
            .host
            .call_method(&value, "diff", vec![Value::Expr(variable.clone())], vec![]);
    }
    derivative_policy::derivative_new(
        ctx,
        value,
        vec![Value::Expr(variable.clone())],
        vec![("evaluate".into(), Value::Bool(true))],
        false,
    )
}

fn zero_like(ctx: &Ctx<'_>, value: &Value) -> Result<Value> {
    let Some(array) = optional_array(ctx, value)? else {
        return Ok(Value::Expr(ctx.core.zero()));
    };
    if let Some(source) = &array.source
        && ctx.host.has_array_constructor(source)
    {
        let shape = array
            .snapshot
            .array
            .shape
            .iter()
            .map(|n| Value::int_u64(*n as u64))
            .collect();
        return ctx.host.call_method(source, "zeros", shape, vec![]);
    }
    let shape = &array.snapshot.array.shape;
    let sparse = array.snapshot.class.sparse();
    if sparse && shape.is_empty() {
        return Err(
            Error::InvalidArgument("arrays without shape need one scalar value".into()).into(),
        );
    }
    if !sparse && shape == &[0] {
        return Err(Error::InvalidArgument(
            "if array shape is (0,) there cannot be elements".into(),
        )
        .into());
    }
    let storage = if sparse {
        Storage::Sparse(Default::default())
    } else {
        Storage::Dense(vec![
            ctx.core.zero();
            ar::size(shape).map_err(Error::InvalidArgument)?
        ])
    };
    let snapshot = Snapshot::checked(
        ar::Array {
            shape: shape.clone(),
            storage,
        },
        vec![],
        array.snapshot.class,
        false,
    )?;
    Ok(bela_native_tensor_support::value(Arc::new(ArrayValue {
        live: Default::default(),
        snapshot,
        source: array.source.clone(),
        raw: Default::default(),
    })))
}

fn once(ctx: &Ctx<'_>, value: Value, variable: &Expr) -> Result<Option<Value>> {
    if let Some(array) = optional_array(ctx, &value)? {
        if !ar::expr::is_array(variable) && !bela_matrices::is_matrix(variable) {
            let source = array.source.as_ref();
            let callback = if source.is_some_and(|v| {
                ctx.host.array_member_override(v, "applyfunc") || ctx.host.has_array_constructor(v)
            }) {
                Some(
                    ctx.host
                        .method_caller("diff", vec![Value::Expr(variable.clone())])?,
                )
            } else {
                None
            };
            if let Some(source) = source
                && ctx.host.array_member_override(source, "applyfunc")
            {
                return ctx
                    .host
                    .call_method(
                        source,
                        "applyfunc",
                        vec![callback.expect("override callable")],
                        vec![],
                    )
                    .map(Some);
            }
            return map_with_constructor(ctx, &array, callback.as_ref(), |v| {
                scalar_diff(ctx, v, variable)
            })
            .map(Some);
        }
        if ar::expr::is_array(variable) || bela_matrices::expressions::is_explicit(variable) {
            let variables = ar::expr::scan(variable)?;
            // The installed reference converts sparse array variables through
            // their dictionary keys, which are not differentiation variables.
            if ar::expr::is_array(variable)
                && matches!(variables.storage, Storage::Sparse(_))
                && ar::size(&variables.shape).map_err(Error::InvalidArgument)? != 0
            {
                return Err(Error::InvalidArgument("cannot derive by this array".into()).into());
            }
            // Validate the reference's outer iteration before any derivative
            // callback. Higher-rank rows advertise _diff_wrt as arrays.
            if variables.shape.len() <= 1 {
                for v in ar::expr::dense(ctx.core, &variables)? {
                    if !ctx.core.diff_wrt(&v)? {
                        return Err(
                            Error::InvalidArgument("cannot derive by this array".into()).into()
                        );
                    }
                }
            }
            let expression = array.materialize(ctx)?;
            let derived = if array.snapshot.class.sparse() {
                ar::derivative::sparse_blocks(&expression.shape, &variables, |v| {
                    let bound = crate::bind::bind::<String>(
                        &DIFF,
                        vec![value.clone(), Value::Expr(v.clone())],
                        vec![],
                    )?;
                    let block = DIFF.run(ctx, &bound)?;
                    array_of(ctx, &block)?.materialize(ctx)
                })?
            } else {
                ar::derivative::derive_by_array(
                    ctx.core,
                    &expression,
                    &variables,
                    true,
                    |_| Ok::<_, NativeError>(true),
                    |e, v| {
                        let result = scalar_diff(ctx, Value::Expr(e.clone()), v)?;
                        ctx.convert(&result)
                    },
                )?
            };
            let order = match &derived.storage {
                Storage::Sparse(v) => v.keys().copied().collect(),
                _ => vec![],
            };
            let snapshot =
                Snapshot::checked(derived, order, array.snapshot.class.immutable(), false)?;
            return Ok(Some(bela_native_tensor_support::value(Arc::new(
                ArrayValue {
                    live: Default::default(),
                    snapshot,
                    source: None,
                    raw: Default::default(),
                },
            ))));
        }
        // Preserve the already-supported native mixed matrix/array slice.
        // The engine retains unknown-dimensional cases as None; this adds no
        // symbolic tensor-index algorithm at the adapter boundary.
        struct Packed<'a>(&'a bela_core::Context);
        impl bela_tensor::array_expr::derivative::ExplicitBackend for Packed<'_> {
            fn array_literal(&self, array: ar::Array) -> bela_core::Result<Expr> {
                ar::expr::pack_stored(self.0, array)
            }
        }
        let packed = ar::expr::pack_stored(ctx.core, array.materialize(ctx)?)?;
        let result = bela_tensor::array_expr::derivative::DerivativeEngine::new(&Packed(ctx.core))
            .mixed_matrix_derivative(&packed, variable)?;
        return result
            .map(|e| {
                if ar::expr::is_array(&e) {
                    Ok(bela_native_tensor_support::value(Arc::new(ArrayValue {
                        live: Default::default(),
                        snapshot: Snapshot::from_packed(&e)?,
                        source: None,
                        raw: Default::default(),
                    })))
                } else {
                    Ok(Value::Expr(e))
                }
            })
            .transpose();
    }
    if ar::expr::is_array(variable) {
        let variables = array_of(ctx, &Value::Expr(variable.clone()))?;
        return map_values(ctx, &variables, |v| {
            scalar_diff(ctx, value.clone(), &expression(ctx, &v)?)
        })
        .map(Some);
    }
    scalar_diff(ctx, value, variable).map(Some)
}

fn diff(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let receiver = array_of(ctx, &args.value(0))?;
    let result = frozen(ctx, bela_native_tensor_support::value(receiver))?;
    differentiate(ctx, result, &args.varargs, &args.varkw)
}

fn differentiate(
    ctx: &Ctx<'_>,
    mut result: Value,
    variables: &[Value],
    kwargs: &[(String, Value)],
) -> Result<Value> {
    if let Some(array) = optional_array(ctx, &result)? {
        let custom_symbols = array
            .source
            .as_ref()
            .is_some_and(|source| ctx.host.array_member_override(source, "free_symbols"));
        let null = match &array.snapshot.array.storage {
            Storage::Dense(v) => v.iter().any(bela_core::indexed::is_null),
            Storage::Sparse(v) => v.values().any(bela_core::indexed::is_null),
        };
        if null && !custom_symbols {
            let shown = array.format_with(&mut |v| ctx.host.to_str(&v))?;
            return Err(Error::InvalidArgument(bela_core::error_text::filldedent(&format!("Since there are no variables in the expression {shown}, it cannot be differentiated."))).into());
        }
    }
    let e = expression(ctx, &result)?;
    let mut variables = variables
        .iter()
        .cloned()
        .map(|v| variable(ctx, v))
        .collect::<Result<Vec<_>>>()?;
    if variables.is_empty() {
        let free = ctx.core.free_symbols(&e);
        if free.len() != 1 {
            let shown = ctx.host.to_str(&result)?;
            let reason = if free.is_empty() {
                "there are no variables"
            } else {
                "there is more than one variable"
            };
            return Err(Error::InvalidArgument(bela_core::error_text::filldedent(&format!("Since {reason} in the expression, the variable(s) of differentiation must be supplied to differentiate {shown}"))).into());
        }
        variables = free.into_iter().map(Value::Expr).collect();
    }
    let vc = derivative_policy::variable_counts(ctx, &variables)?;
    let held = ctx.core.derivative(&e, &vc, false)?;
    if !matches!(held.node(), Node::Compound(Compound::Derivative, _)) {
        return Ok(
            if let Some(a) = bela_native_tensor_support::ARRAY.get(&result) {
                a.source.clone().unwrap_or(result)
            } else {
                result
            },
        );
    }
    let mut vc: Vec<_> = held.args()[1..]
        .iter()
        .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
        .collect();
    let evaluate = kwargs
        .iter()
        .find(|(k, _)| k == "evaluate")
        .map(|(_, v)| ctx.truthy(v))
        .transpose()?
        .unwrap_or(true);
    if !evaluate {
        return held_value(ctx, e, &vc);
    }
    if ctx.core.derivative_is_independent(&e, &vc)? {
        return zero_like(ctx, &result);
    }
    vc = ctx.core.derivative_sort_variable_count(vc)?;
    for (index, (v, count)) in vc.iter().enumerate() {
        let n = count.as_number().and_then(|n| match n {
            bela_core::Number::Integer(n) => n.to_i64(),
            _ => None,
        });
        let Some(n) = n.filter(|n| *n >= 0) else {
            return held_value(ctx, expression(ctx, &result)?, &vc[index..]);
        };
        for _ in 0..n {
            let Some(next) = once(ctx, result.clone(), v)? else {
                return held_value(ctx, expression(ctx, &result)?, &vc[index..]);
            };
            result = next;
        }
    }
    Ok(result)
}

/// Evaluate the held representation through the same default kernel. The
/// Python compatibility method only decodes fields/hints and boxes this value.
pub fn evaluate_deferred(
    ctx: &Ctx<'_>,
    e: &Expr,
    mut hints: Vec<(String, Value)>,
) -> Result<Value> {
    let deep = hints
        .iter()
        .find(|(k, _)| k == "deep")
        .map(|(_, v)| ctx.truthy(v))
        .transpose()?
        .unwrap_or(true);
    let mut value = Value::Expr(e.args()[0].clone());
    if deep {
        if let Some(array) = optional_array(ctx, &value)?
            && let Some(source) = &array.source
            && ctx.host.array_member_override(source, "doit")
        {
            value = ctx
                .host
                .call_method(source, "doit", vec![], hints.clone())?;
        } else {
            value = Value::Expr(ctx.core.doit(&expression(ctx, &value)?)?);
        }
    }
    if let Some(array) = optional_array(ctx, &value)? {
        value = bela_native_tensor_support::value(array);
    }
    let variables: Vec<_> = e.args()[1..].iter().cloned().map(Value::Expr).collect();
    hints.retain(|(k, _)| k != "evaluate");
    hints.push(("evaluate".into(), Value::Bool(true)));
    differentiate(ctx, value, &variables, &hints)
}

/// Shape is representation metadata: scalar variables do not require their
/// (possibly symbolic) count to be an index. Array variables contribute axes.
pub fn deferred_shape(ctx: &Ctx<'_>, e: &Expr) -> Result<Value> {
    fn shape(ctx: &Ctx<'_>, e: &Expr) -> Result<Option<Vec<Value>>> {
        let value = Value::Expr(e.clone());
        if let Some(array) = optional_array(ctx, &value)? {
            if let Some(source) = &array.source
                && ctx.host.array_member_override(source, "shape")
            {
                let shape = ctx.host.get_attr(source, "shape")?;
                return Ok(Some(ctx.host.tuple_items(&shape)?));
            }
            return Ok(Some(
                array
                    .snapshot
                    .array
                    .shape
                    .iter()
                    .map(|n| Value::Expr(ctx.core.integer(num_bigint::BigInt::from(*n))))
                    .collect(),
            ));
        }
        if bela_matrices::is_matrix(e) {
            let (r, c) = bela_matrices::expressions::shape(e)?;
            return Ok(Some(vec![Value::Expr(r), Value::Expr(c)]));
        }
        if ctx.host.has_attr(&value, "shape") {
            return Ok(Some(
                ctx.host.tuple_items(&ctx.host.get_attr(&value, "shape")?)?,
            ));
        }
        Ok(None)
    }
    let mut output = Vec::new();
    for pair in &e.args()[1..] {
        if let Some(axes) = shape(ctx, &pair.args()[0])? {
            let count = ctx
                .host
                .index_integer(&Value::Expr(pair.args()[1].clone()))?;
            let n = count.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C ssize_t".into())
            })?;
            for _ in 0..n {
                output.extend(axes.clone());
            }
        }
    }
    if let Some(axes) = shape(ctx, &e.args()[0])? {
        output.extend(axes);
    }
    Ok(Value::Tuple(output))
}

fn held_value(ctx: &Ctx<'_>, expression: Expr, counts: &[(Expr, Expr)]) -> Result<Value> {
    let e = ar::deferred::new(ctx.core, expression, counts)?;
    deferred_shape(ctx, &e)?;
    Ok(Value::Expr(e))
}

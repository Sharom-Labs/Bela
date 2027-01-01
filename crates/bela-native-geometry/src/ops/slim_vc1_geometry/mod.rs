//! Geometry argument policy and the legacy variadic call contract. Typed
//! binding codecs project primitives only; traversal and dispatch are shared.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Ctx, Result, Value};
use bela_core::{Expr, matrix_data::Matrix};
use bela_geometry::prelude::*;
use bela_geometry::{GArg, NONE_RESULT, take_warnings};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

/// Primitive projections which cannot erase a runtime's conversion failures.
/// This is a call-local codec, not an extension to the shared Host service ABI.
pub trait ArgumentCodec {
    fn converted(&self, value: &Value) -> Result<Option<Expr>>;
    fn text(&self, value: &Value) -> Result<Option<String>>;
    fn strict_text(&self, value: &Value) -> Result<Option<String>> {
        self.text(value)
    }
    fn expression_object(&self, value: &Value) -> bool;
    fn matrix(&self, value: &Value) -> Result<Matrix>;
    /// Iterator-next projection must retain nested runtime containers, rather
    /// than eagerly walking them before the next conversion callback.
    fn next(&self, iterator: &Value) -> Result<Option<Value>>;
    /// Project an expression through the runtime before requesting its iterator.
    fn iterator(&self, c: &Ctx<'_>, value: &Value) -> Result<Value> {
        iter::of(c, value)
    }
}
// prep-N9: borrowed call-local codec shared with vector/codegen, not a Host extension.
pub struct NativeCodec<'a, 'b>(pub &'a Ctx<'b>);
impl ArgumentCodec for NativeCodec<'_, '_> {
    fn converted(&self, value: &Value) -> Result<Option<Expr>> {
        Ok(self.0.convert(value).ok())
    }
    fn text(&self, value: &Value) -> Result<Option<String>> {
        if self.0.host.native_expression(value)?.is_some() {
            return Ok(None);
        }
        Ok(self.0.string_value(value))
    }
    fn expression_object(&self, value: &Value) -> bool {
        matches!(value, Value::Expr(_))
    }
    fn matrix(&self, value: &Value) -> Result<Matrix> {
        self.0.host.matrix(value)
    }
    fn next(&self, iterator: &Value) -> Result<Option<Value>> {
        self.0.host.next_item(iterator)
    }
}
fn builtin(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    let class = base::global_value(c, "builtins", name, Value::Class(name.into()))?;
    c.host.instance_of(value, &class)
}
fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}

pub fn argument_with(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<GArg> {
    // A list can contain itself.
    bela_core::recursion::nested(|| argument_inner(c, value, codec))?
}

fn argument_inner(c: &Ctx<'_>, value: &Value, codec: &dyn ArgumentCodec) -> Result<GArg> {
    if none(c, value) {
        return Ok(GArg::None);
    }
    if builtin(c, value, "bool")? {
        return Ok(GArg::Bool(c.host.strict_bool(value, "value")?));
    }
    if let Some(text) = codec.text(value)? {
        return Ok(GArg::Str(text));
    }
    if builtin(c, value, "tuple")? || builtin(c, value, "list")? {
        let iterator = iter::of(c, value)?;
        let mut items = Vec::new();
        while let Some(item) = codec.next(&iterator)? {
            items.push(argument_with(c, &item, codec)?);
        }
        return Ok(if builtin(c, value, "list")? {
            GArg::List(items)
        } else {
            GArg::Seq(items)
        });
    }
    if builtin(c, value, "dict")? {
        let items = if c.host.exports_containers() {
            // Call the builtin descriptor, not an overridden d.items().
            let dict = base::global_value(c, "builtins", "dict", Value::Class("dict".into()))?;
            let method = attr::get(c, &dict, "items")?;
            c.host.call_object(&method, vec![value.clone()])?
        } else if matches!(value, Value::Dict(_)) {
            crate::container_protocol::mapping_iter(
                value,
                crate::container_protocol::Projection::Items,
            )?
        } else {
            attr::call(c, value, "items", vec![])?
        };
        let iterator = iter::of(c, &items)?;
        let mut entries = Vec::new();
        while let Some(pair) = codec.next(&iterator)? {
            let pair = c.host.tuple_items(&pair)?;
            entries.push((
                argument_with(c, &pair[0], codec)?,
                argument_with(c, &pair[1], codec)?,
            ));
        }
        return Ok(GArg::Mapping(entries));
    }
    if attr::has(c, value, "_rs")? && !codec.expression_object(value) {
        return Ok(GArg::Matrix(codec.matrix(value)?));
    }
    if let Some(matrix) = matrix_owner::get(&(value)) {
        return Ok(GArg::Matrix(matrix.0.clone()));
    }
    if let Some(expression) = codec.converted(value)? {
        return Ok(if bela_matrices::expressions::is_explicit(&expression) {
            GArg::Matrix(bela_vector::coordsys::matrix_of(&expression))
        } else {
            GArg::Expr(expression)
        });
    }
    // Only sympification failures are deliberately swallowed by this contract.
    let converted = if c.host.exports_containers() {
        c.host
            .call_function("sympy.core.sympify", "sympify", vec![value.clone()], vec![])
    } else {
        c.sympify(value)
    };
    if let Ok(converted) = converted {
        if let Some(expression) = codec.converted(&converted)? {
            return Ok(GArg::Expr(expression));
        }
    }
    // Any other object that can be read by index is a list of coordinates.
    if c.host.is_sequence(value)? {
        let iterator = iter::of(c, value)?;
        let mut items = Vec::new();
        while let Some(item) = codec.next(&iterator)? {
            items.push(argument_with(c, &item, codec)?);
        }
        return Ok(GArg::Seq(items));
    }
    Ok(GArg::Other(c.host.type_name(value)))
}

pub fn argument(c: &Ctx<'_>, value: &Value) -> Result<GArg> {
    // An existing typed service reaches the primitive binding codec. Its
    // implementation calls argument_with, so there is no policy recursion.
    if matches!(value, Value::Foreign(_)) {
        Ok(c.host
            .geometry_argument(value)?
            .map(|value| value.into_inner::<GArg>())
            .unwrap_or_else(|| GArg::Other(c.host.type_name(value))))
    } else {
        argument_with(c, value, &NativeCodec(c))
    }
}

fn finish(c: &Ctx<'_>, result: bela_core::Result<Value>, level: usize) -> Result<Value> {
    let warnings = take_warnings();
    if let Some(error) = bela_core::take_pending_error() {
        return Err(error.into());
    }
    for warning in warnings {
        c.host.warning("builtins", "UserWarning", &warning, level)?;
    }
    match result {
        Ok(value) => Ok(value),
        Err(bela_core::Error::InvalidArgument(message)) if message == NONE_RESULT => {
            Ok(Value::None)
        }
        Err(error) => Err(error.into()),
    }
}
pub fn construct(
    c: &Ctx<'_>,
    class: &str,
    args: &[GArg],
    kwargs: &[(String, GArg)],
    warning_level: usize,
) -> Result<Value> {
    finish(
        c,
        c.core.geom_new(class, args, kwargs).map(Value::Expr),
        warning_level,
    )
}
pub fn invoke(
    c: &Ctx<'_>,
    name: &str,
    receiver: &GArg,
    args: &[GArg],
    kwargs: &[(String, GArg)],
    warning_level: usize,
) -> Result<Value> {
    finish(
        c,
        c.core
            .geom_call(name, receiver, args, kwargs, None)
            .map(super::geometry::value),
        warning_level,
    )
}
fn positional(c: &Ctx<'_>, args: &[Value]) -> Result<Vec<GArg>> {
    args.iter().map(|v| argument(c, v)).collect()
}
fn keywords(c: &Ctx<'_>, kwargs: &[(String, Value)]) -> Result<Vec<(String, GArg)>> {
    kwargs
        .iter()
        .map(|(key, value)| Ok((key.clone(), argument(c, value)?)))
        .collect()
}
pub static NEW: Op = Op::function(
    "_slim_vc1_geometry_new",
    "sympy_bela._runtime._slim_vc1_geometry_new",
    &[
        pos("class_", Ty::Str),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let class = c.string(&a.value(0), "class")?;
        let args = positional(c, &a.varargs)?;
        let kwargs = keywords(c, &a.varkw)?;
        construct(c, &class, &args, &kwargs, 2)
    },
)
.borrow_objects();
pub static CALL: Op = Op::function(
    "_slim_vc1_geometry_call",
    "sympy_bela._runtime._slim_vc1_geometry_call",
    &[
        pos("name", Ty::Str),
        pos("obj", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "name")?;
        let receiver = argument(c, &a.value(1))?;
        let args = positional(c, &a.varargs)?;
        let kwargs = keywords(c, &a.varkw)?;
        invoke(c, &name, &receiver, &args, &kwargs, 2)
    },
)
.borrow_objects();
crate::register_ops! { NEW, CALL }

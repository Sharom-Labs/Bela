//! Mathematical tensor projections for native object lookup (A6.4).
//! These read existing expression nodes, never a second mutable-state carrier.
use crate::object::value::ValueAttrs;
use crate::{Ctx, Result, Value};
use bela_core::Expr;
use bela_tensor::tens as tn;
use bela_tensor::tens::expr as te;

/// Tensor name properties read `args[field].name`; printing an arbitrary
/// expression is not attribute lookup (and must not make malformed names valid).
pub fn name_field(c: &Ctx<'_>, value: &Value, field: usize) -> Result<Value> {
    crate::object::attr::get(
        c,
        &Value::Expr(c.convert(value)?.args()[field].clone()),
        "name",
    )
}

pub fn sequence(values: Vec<Expr>) -> Value {
    Value::List(values.into_iter().map(Value::Expr).collect())
}
pub fn rank(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let e = c.convert(value)?;
    Ok(Value::int_u64(te::rank(&e)? as u64))
}
pub fn free(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::List(
        te::free(&c.convert(value)?)?
            .into_iter()
            .map(|(i, p)| Value::Tuple(vec![Value::Expr(i), Value::int_u64(p as u64)]))
            .collect(),
    ))
}
pub fn dum(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::List(
        te::dum(&c.convert(value)?)?
            .into_iter()
            .map(|(i, j)| Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]))
            .collect(),
    ))
}
macro_rules! attrs {
    ($id:ident, $class:literal, [$($name:literal => $get:expr),* $(,)?]) => {
        static $id: ValueAttrs = ValueAttrs { class: $class, attrs: &[$(($name, $get)),*] };
    };
}
attrs!(HEAD, "TensorHead", [
    "rank" => |c,v| Ok(Value::int_u64(tn::head::head_rank(&c.convert(v)?) as u64)),
    "index_types" => |c,v| Ok(sequence(tn::head_index_types(&c.convert(v)?))),
    "symmetry" => |c,v| Ok(Value::Expr(tn::head_symmetry(&c.convert(v)?).clone())),
]);
attrs!(INDEX_TYPE, "TensorIndexType", [
    "name" => |c,v| name_field(c,v,0),
    "dummy_name" => |c,v| name_field(c,v,1),
    "dim" => |c,v| Ok(Value::Expr(tn::dim(&c.convert(v)?).clone())),
    "metric" => |c,v| Ok(tn::index::metric(&c.convert(v)?)?.map(Value::Expr).unwrap_or(Value::None)),
]);
attrs!(INDEX, "TensorIndex", [
    "name" => |c,v| name_field(c,v,0),
    "tensor_index_type" => |c,v| Ok(Value::Expr(tn::index_type(&c.convert(v)?).clone())),
    "is_up" => |c,v| Ok(Value::Expr(c.convert(v)?.args()[2].clone())),
]);
attrs!(SYMMETRY, "TensorSymmetry", [
    "rank" => |c,v| Ok(Value::int(tn::symmetry::rank(&c.convert(v)?)?)),
    "generators" => |c,v| Ok(Value::Expr(c.convert(v)?.args()[1].clone())),
]);
macro_rules! indexed_expr_attrs {
    ($id:ident, $class:literal) => {
        attrs!($id, $class, [
            "rank" => rank,
            "free" => free,
            "dum" => dum,
            "ext_rank" => |c,v| Ok(Value::int_u64(te::ext_rank(&c.convert(v)?)? as u64)),
            "components" => |c,v| Ok(sequence(te::components(&c.convert(v)?)?)),
            "free_args" => |c,v| Ok(sequence(te::free_args(&c.convert(v)?)?)),
        ]);
    };
}
indexed_expr_attrs!(TENSOR_INDICES, "Tensor");
indexed_expr_attrs!(MUL_INDICES, "TensMul");
attrs!(ADD, "TensAdd", [
    "rank" => rank,
    "free_args" => |c,v| Ok(sequence(te::free_args(&c.convert(v)?)?)),
]);
attrs!(TENSOR, "Tensor", [
    "component" => |c,v| Ok(Value::Expr(tn::component(&c.convert(v)?).clone())),
]);
crate::register_value_attrs! { HEAD, INDEX_TYPE, INDEX, SYMMETRY, TENSOR_INDICES, MUL_INDICES, ADD, TENSOR, }

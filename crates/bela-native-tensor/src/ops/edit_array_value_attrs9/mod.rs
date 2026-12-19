//! Native mathematical projections used by the editable contraction class.
//! The expression node remains the only mathematical representation.
use crate::object::value::ValueAttrs;
use crate::{Ctx, Result, Value};
use bela_tensor::array_expr as ae;

fn subranks(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::List(
        ae::subranks(&c.convert(value)?)?
            .into_iter()
            .map(Value::int)
            .collect(),
    ))
}
fn expr(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::Expr(c.convert(value)?.args()[0].clone()))
}
fn groups(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    // Keep the actual Tuple nodes, not a second mutable record of indices.
    Ok(Value::Tuple(
        c.convert(value)?.args()[1..]
            .iter()
            .cloned()
            .map(Value::Expr)
            .collect(),
    ))
}
static CONTRACTION: ValueAttrs = ValueAttrs {
    class: "ArrayContraction",
    attrs: &[
        ("subranks", subranks),
        ("expr", expr),
        ("contraction_indices", groups),
    ],
};
static DIAGONAL: ValueAttrs = ValueAttrs {
    class: "ArrayDiagonal",
    attrs: &[
        ("subranks", subranks),
        ("expr", expr),
        ("diagonal_indices", groups),
    ],
};
static PRODUCT: ValueAttrs = ValueAttrs {
    class: "ArrayTensorProduct",
    attrs: &[("subranks", subranks)],
};
crate::register_value_attrs! { CONTRACTION, DIAGONAL, PRODUCT, ARRAY_EXPR, CODEGEN, PERMUTE, ELEMENTWISE, RESHAPE, MATRIX, NDIM, SYMBOL, }

fn shape(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if let Some(array) = bela_native_tensor_support::ARRAY.get(value ) {
        return Ok(Value::Tuple(
            array
                .snapshot
                .array
                .shape
                .iter()
                .map(|n| Value::int_u64(*n as u64))
                .collect(),
        ));
    }
    Ok(match ae::shape::get_shape(&c.convert(value)?)? {
        Some(shape) => Value::Tuple(shape.into_iter().map(Value::Expr).collect()),
        None => Value::None,
    })
}
fn second(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    Ok(Value::Expr(c.convert(value)?.args()[1].clone()))
}
static SYMBOL: ValueAttrs = ValueAttrs {
    class: "ArraySymbol",
    attrs: &[("shape", second)],
};
static MATRIX: ValueAttrs = ValueAttrs {
    class: "MatrixExpr",
    attrs: &[("shape", shape)],
};
static NDIM: ValueAttrs = ValueAttrs {
    class: "NDimArray",
    attrs: &[("shape", shape)],
};
static ARRAY_EXPR: ValueAttrs = ValueAttrs {
    class: "_ArrayExpr",
    attrs: &[("shape", shape)],
};
static CODEGEN: ValueAttrs = ValueAttrs {
    class: "_CodegenArrayAbstract",
    attrs: &[("shape", shape)],
};
static PERMUTE: ValueAttrs = ValueAttrs {
    class: "PermuteDims",
    attrs: &[("expr", expr), ("permutation", second)],
};
static ELEMENTWISE: ValueAttrs = ValueAttrs {
    class: "ArrayElementwiseApplyFunc",
    attrs: &[("expr", second), ("function", expr)],
};
static RESHAPE: ValueAttrs = ValueAttrs {
    class: "Reshape",
    attrs: &[("expr", expr)],
};

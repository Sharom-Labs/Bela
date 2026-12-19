use crate::objects::array_methods::*;
#[allow(unused_imports)]
use crate::prelude::*;

pub(in crate::objects) fn method(
    c: &Context,
    e: &Expr,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    method_kind(c, e, name, args, kw, None)
}

pub(super) fn method_kind(
    c: &Context,
    e: &Expr,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
    mutable: Option<&crate::objects::values::ArrayState>,
) -> Result<Option<Value>> {
    if !native::is_array(e) {
        return Ok(None);
    }
    if name == "applyfunc" {
        let state = apply_callback(c, &native::read(e)?, None, None, false, args, kw)?;
        return Ok(Some(Value::Expr(native::pack_stored(c, state.array)?)));
    }
    if matches!(name, "__eq__" | "__ne__") {
        return Ok(Some(equality(
            c,
            &native::read(e)?,
            false,
            None,
            name,
            args,
            kw,
        )?));
    }
    if matches!(
        name,
        "__add__" | "__sub__" | "__mul__" | "__rmul__" | "__truediv__" | "__rtruediv__"
    ) {
        let display = match name {
            "__add__" => "NDimArray.__add__",
            "__sub__" => "NDimArray.__sub__",
            "__mul__" => "NDimArray.__mul__",
            "__rmul__" => "NDimArray.__rmul__",
            "__truediv__" => "NDimArray.__truediv__",
            _ => "NDimArray.__rtruediv__",
        };
        let bound = bind_method(c, display, &[p("other", D::Required)], args, kw)?;
        if name == "__rtruediv__" {
            return Err(Error::NotImplemented(
                "unsupported operation on NDimArray".into(),
            ));
        }
        let other = &bound[0];
        let right_state = if let Value::Array(array) = other {
            Some(array.parts()?)
        } else {
            None
        };
        let b = match other {
            Value::Array(_) => right_state.as_ref().map(|state| state.array.clone()),
            Value::Expr(e) if native::is_array(e) => Some(native::read(e)?),
            _ => None,
        };
        let add = matches!(name, "__add__" | "__sub__");
        if add && b.is_none() {
            return Ok(Some(Value::NotImplemented));
        }
        if !add && (b.is_some() || crate::objects::iteration::iterable_instance(other)) {
            return Err(value(if name == "__truediv__" {
                "scalar expected"
            } else {
                "scalar expected, use tensorproduct(...) for tensorial product"
            }));
        }
        use ar::arithmetic::{CellKind, Operand, Operation, elementwise_binary_typed};
        let a = native::read(e)?;
        if matches!(other, Value::None) {
            let sparse = matches!(a.storage, Storage::Sparse(_));
            if sparse && name != "__truediv__" {
                return Err(Error::Attribute(
                    "'NoneType' object has no attribute 'is_zero'".into(),
                ));
            }
            if let Some((_, first)) = native::entries(&a).first() {
                if matches!(first.node(), crate::Node::Special(s) if s.is_boolean()) {
                    return Err(Error::Type(
                        "BooleanAtom not allowed in this context.".into(),
                    ));
                }
                let class = crate::order::class_name(first);
                let (left, right) = if name == "__rmul__" {
                    ("NoneType", class)
                } else {
                    (class, "NoneType")
                };
                return Err(Error::Type(format!(
                    "unsupported operand type(s) for {}: '{left}' and '{right}'",
                    if name == "__truediv__" { "/" } else { "*" }
                )));
            }
            if sparse {
                return arithmetic_result(c, a, mutable.is_some()).map(Some);
            }
            return Ok(Some(Value::Expr(e.clone())));
        }
        let scalar = if b.is_none() {
            Some(
                crate::objects::to_expr(c, other)?
                    .ok_or_else(|| Error::Type("scalar expected".into()))?,
            )
        } else {
            None
        };
        let operand = if let Some(b) = &b {
            Operand::Array(b)
        } else {
            Operand::Scalar(scalar.as_ref().expect("scalar converted above"))
        };
        let op = match name {
            "__add__" => Operation::Add,
            "__sub__" => Operation::Subtract,
            "__truediv__" => Operation::Divide,
            "__rmul__" => Operation::ReverseMultiply,
            _ => Operation::Multiply,
        };
        let classify = |state: Option<&crate::objects::values::ArrayState>, index| match state
            .and_then(|state| {
                state
                    .raw
                    .as_ref()
                    .and_then(|cells| cells.get(index))
                    .or_else(|| state.raw_sparse.get(&index))
            }) {
            Some(Value::Bool(value)) => CellKind::Boolean(*value),
            Some(Value::Int(_) | Value::BigInt(_)) => CellKind::Primitive,
            Some(Value::Float(value)) => CellKind::Float(*value),
            Some(Value::Complex(value)) => CellKind::Complex(*value),
            _ => CellKind::Symbolic,
        };
        let mut result = elementwise_binary_typed(
            c,
            &a,
            operand,
            op,
            |index| classify(mutable, index),
            |index| classify(right_state.as_ref(), index),
        )?;
        if matches!(a.storage, Storage::Sparse(_)) {
            let values = native::entries(&result).into_iter().collect();
            result.storage = Storage::Sparse(values);
        }
        return arithmetic_result(c, result, mutable.is_some()).map(Some);
    }
    if !matches!(
        name,
        "shape"
            | "rank"
            | "__len__"
            | "tolist"
            | "reshape"
            | "__getitem__"
            | "transpose"
            | "conjugate"
            | "adjoint"
            | "as_immutable"
            | "as_mutable"
            | "__neg__"
    ) {
        return Ok(None);
    }
    let mut a = native::read(e)?;
    let sparse = matches!(a.storage, Storage::Sparse(_));
    let display = match name {
        "shape" => "NDimArray.shape",
        "rank" => "NDimArray.rank",
        "__len__" => "NDimArray.__len__",
        "tolist" => "NDimArray.tolist",
        "as_immutable" => "ImmutableNDimArray.as_immutable",
        "as_mutable" => "ImmutableNDimArray.as_mutable",
        "transpose" => "NDimArray.transpose",
        "conjugate" => "NDimArray.conjugate",
        "adjoint" => "NDimArray.adjoint",
        "__neg__" => "NDimArray.__neg__",
        "__getitem__" => {
            if sparse {
                "SparseNDimArray.__getitem__"
            } else {
                "DenseNDimArray.__getitem__"
            }
        }
        "reshape" => {
            if sparse {
                "SparseNDimArray.reshape"
            } else {
                "DenseNDimArray.reshape"
            }
        }
        _ => unreachable!(),
    };
    let bound;
    let args = if name == "reshape" {
        crate::objects::geometry_methods::validate_variadic_method(c, display, args, kw)?;
        args
    } else {
        let params = if name == "__getitem__" {
            &[p("index", D::Required)][..]
        } else {
            &[]
        };
        bound = bind_method(c, display, params, args, kw)?;
        &bound
    };
    Ok(Some(match name {
        "shape" => Value::Expr(
            c.tuple(
                &a.shape
                    .iter()
                    .map(|&n| c.integer(crate::Integer::from_big(n.into())))
                    .collect::<Vec<_>>(),
            )?,
        ),
        "rank" => Value::integer(a.shape.len().into()),
        "__len__" => Value::Expr(c.integer(crate::Integer::from_big(
            ar::size(&a.shape).map_err(value)?.into(),
        ))),
        "tolist" => nested(&native::dense(c, &a)?, &a.shape, &mut 0),
        "as_immutable" => Value::Expr(e.clone()),
        "as_mutable" => Value::array_state(crate::objects::values::ArrayState {
            array: a.clone(),
            valueless: false,
            raw_sparse: Default::default(),
            raw: None,
            shape_value: Some(if sparse {
                Value::Expr(e.args()[1].clone())
            } else {
                Value::Tuple(
                    e.args()[1]
                        .args()
                        .iter()
                        .cloned()
                        .map(Value::Expr)
                        .collect(),
                )
            }),
        }),
        "__getitem__" => get(c, e, &a, &args[0])?,
        "reshape" => {
            let shape = args
                .iter()
                .map(|v| {
                    indexing::integer(v)?
                        .to_usize()
                        .ok_or_else(|| value("negative shape"))
                })
                .collect::<Result<Vec<_>>>()?;
            if ar::size(&shape).map_err(value)? != ar::size(&a.shape).map_err(value)? {
                if matches!(a.storage, Storage::Sparse(_)) {
                    return Err(Error::Type(
                        "can only concatenate str (not \"tuple\") to str".into(),
                    ));
                }
                let dims = Value::Tuple(args.to_vec());
                return Err(value(format!(
                    "Expecting reshape size to {} but got prod({}) = {}",
                    ar::size(&a.shape).map_err(value)?,
                    indexing::repr(&dims)?,
                    ar::size(&shape).map_err(value)?
                )));
            }
            a.shape = shape;
            pack(c, a)?
        }
        "__neg__" => pack(c, ar::negate(c, &a)?)?,
        "transpose" | "conjugate" | "adjoint" => {
            if name != "conjugate" {
                if a.shape.len() != 2 {
                    return Err(value("array rank not 2"));
                }
                a = ar::ops::permute(c, &a, &[1, 0])?;
            }
            if name != "transpose" {
                a.storage = match a.storage {
                    Storage::Dense(data) => {
                        Storage::Dense(data.into_iter().map(|v| c.conjugate_(&v)).collect())
                    }
                    Storage::Sparse(data) => Storage::Sparse(
                        data.into_iter()
                            .map(|(i, v)| (i, c.conjugate_(&v)))
                            .collect(),
                    ),
                };
            }
            pack(c, a)?
        }
        _ => unreachable!(),
    }))
}

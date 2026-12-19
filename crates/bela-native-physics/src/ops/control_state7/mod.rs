//! Owned StateSpace fields, including the original immutable Basic arguments.
use crate::class_identity::{Class, Constructor, Identity, Info, OwnedMetadata};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value, record};
use std::sync::{Arc, LazyLock};
use bela_core::Expr;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::control::ControlClass;
#[allow(unused_imports)]
use bela_physics::prelude::*;

fn declared(name: &str, bases: Vec<Class>) -> Class {
    Identity::new(
        Arc::new(OwnedMetadata {
            info: Info {
                name: name.into(),
                qualname: name.into(),
                module: "sympy.physics.control.lti".into(),
            },
            bases,
        }),
        Constructor::Unavailable,
    )
}
fn clstype(siso: bool) -> Class {
    static CLASSES: LazyLock<[Class; 2]> = LazyLock::new(|| {
        let base = declared("LinearTimeInvariant", vec![]);
        [
            declared("SISOLinearTimeInvariant", vec![base.clone()]),
            declared("MIMOLinearTimeInvariant", vec![base]),
        ]
    });
    CLASSES[usize::from(!siso)].clone()
}

pub fn native_class_name(class: &Class) -> Option<&'static str> {
    [true, false].into_iter().find_map(|siso| {
        Arc::ptr_eq(class, &clstype(siso)).then_some(if siso {
            "SISOLinearTimeInvariant"
        } else {
            "MIMOLinearTimeInvariant"
        })
    })
}

pub fn own(ctx: &Ctx<'_>, node: Expr) -> Result<Value> {
    if matches!(
        node.node(),
        bela_core::Node::Compound(bela_physics::control::head::TRANSFER_FUNCTION_MATRIX, _)
    ) {
        let matrix = ctx.core.control_matrix_of(&node)?;
        return Ok(Value::Shared(
            record::new(
                "TransferFunctionMatrix",
                vec![
                    ("_node".into(), Value::Expr(node)),
                    ("_expr_mat".into(), Value::Expr(matrix)),
                    ("is_StateSpace_object".into(), Value::Bool(false)),
                ],
            )?
            .object(),
        ));
    }
    let args = node.args();
    let matrix = ctx.host.matrix(&Value::Expr(args[3].clone()))?;
    let siso = matrix.rows == 1 && matrix.cols == 1;
    let mut fields = vec![
        ("_node".into(), Value::Expr(node.clone())),
        ("_is_SISO".into(), Value::Bool(siso)),
        (
            "_clstype".into(),
            ctx.host.class_metadata_value(ctx.host.module_value(
                "sympy.physics.control.lti",
                if siso {
                    "SISOLinearTimeInvariant"
                } else {
                    "MIMOLinearTimeInvariant"
                },
                Value::ClassIdentity(clstype(siso)),
            )?)?,
        ),
        ("is_StateSpace_object".into(), Value::Bool(true)),
    ];
    fields.extend(
        ["_A", "_B", "_C", "_D"]
            .into_iter()
            .zip(args)
            .map(|(key, value)| (key.into(), Value::Expr(value.clone()))),
    );
    Ok(Value::Shared(record::new("StateSpace", fields)?.object()))
}

pub static NEW: Op = Op::function(
    "_control_state_new",
    "sympy_bela._runtime._control_state_new",
    &[
        pos("A", Ty::Any),
        pos("B", Ty::Any),
        pos("C", Ty::Any),
        pos("D", Ty::Any),
    ],
    Ty::Any,
    |ctx, args| {
        let values = (0..4)
            .map(|index| ctx.sympify_expr(&args.value(index)))
            .collect::<Result<Vec<_>>>()?;
        own(ctx, ctx.core.control_new(ControlClass::StateSpace, values)?)
    },
);

fn build(ctx: &Ctx<'_>, values: &[Value]) -> Result<Value> {
    let args = values
        .iter()
        .map(|value| match value {
            Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
                let matrix = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
                Ok(bela_core::matrix_node::from_matrix(ctx.core, &matrix.0))
            }
            _ => ctx.sympify_expr(value),
        })
        .collect::<Result<Vec<_>>>()?;
    own(ctx, ctx.core.control_new(ControlClass::StateSpace, args)?)
}

fn dimension(ctx: &Ctx<'_>, value: &Value) -> Result<usize> {
    if matches!(value, Value::Bool(_)) {
        return Err(bela_core::Error::InvalidArgument(format!(
            "{} is not an integer",
            ctx.host.to_str(value)?
        ))
        .into());
    }
    let count = ctx.index(value, "dimension").map_err(|error| {
        if matches!(error, crate::NativeError::Core(bela_core::Error::Type(_))) {
            match ctx.host.to_str(value) {
                Ok(text) => {
                    bela_core::Error::InvalidArgument(format!("{text} is not an integer")).into()
                }
                Err(error) => error,
            }
        } else {
            error
        }
    })?;
    usize::try_from(count).map_err(|_| {
        bela_core::Error::InvalidArgument("Cannot create a matrix with negative dimensions".into())
            .into()
    })
}

fn add_counts(ctx: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if let Some(value) = ctx.host.binary_operator("+", left, right)? {
        return Ok(value);
    }
    if let (Value::Int(a), Value::Int(b)) = (left, right) {
        return Ok(Value::Int(bela_core::Integer::from_big(
            a.to_big() + b.to_big(),
        )));
    }
    Ok(Value::Expr(ctx.core.add([
        ctx.sympify_expr(left)?,
        ctx.sympify_expr(right)?,
    ])?))
}

fn bound(ctx: &Ctx<'_>, count: Value, length: usize, upper: bool) -> Result<usize> {
    use num_traits::ToPrimitive;
    let slice = crate::slice::Slice {
        start: if upper { Value::None } else { count.clone() },
        stop: if upper { count } else { Value::None },
        step: Value::None,
        original: None,
    };
    let (start, stop, _) = slice.indices(ctx, &length.into())?;
    Ok(if upper { stop } else { start }
        .to_usize()
        .expect("slice bounds are nonnegative"))
}

fn assign(
    ctx: &Ctx<'_>,
    target: &mut bela_core::matrix_data::Matrix,
    receiver: &Value,
    source: &Value,
    field: &str,
    rows: &str,
    cols: &str,
    leading: bool,
) -> Result<()> {
    // Assignment evaluates its RHS before the target subscription. Every
    // occurrence of a dimension property is a fresh live metadata read.
    let value = ctx.host.get_attr(source, field)?;
    let row_value = ctx.host.get_attr(receiver, rows)?;
    let col_value = ctx.host.get_attr(receiver, cols)?;
    let row = bound(ctx, row_value, target.rows, leading)?;
    let col = bound(ctx, col_value, target.cols, leading)?;
    let (r0, r1, c0, c1) = if leading {
        (0, row, 0, col)
    } else {
        (row, target.rows, col, target.cols)
    };
    let matrix = crate::matrix_support::matrix_of(ctx, &value)?;
    if matrix.rows != r1.saturating_sub(r0) || matrix.cols != c1.saturating_sub(c0) {
        return Err(bela_core::Error::Shape("\nThe Matrix `value` doesn't have the same dimensions as the in sub-\nMatrix given by `key`.".into()).into());
    }
    for i in 0..matrix.rows {
        for j in 0..matrix.cols {
            target.data[(r0 + i) * target.cols + c0 + j] = ctx.core.import(matrix.get(i, j))?;
        }
    }
    Ok(())
}

fn append(ctx: &Ctx<'_>, args: &crate::Args) -> Result<Value> {
    use bela_core::matrix_data::Matrix;
    let left = args.value(0);
    let right = args.value(1);
    let mut counts = Vec::new();
    for name in ["num_states", "num_inputs", "num_outputs"] {
        let a = ctx.host.get_attr(&left, name)?;
        let b = ctx.host.get_attr(&right, name)?;
        counts.push(add_counts(ctx, &a, &b)?);
    }
    // Source allocates A, B, C and D in this order before reading any block.
    let mut matrices = Vec::new();
    for (r, c) in [(0, 0), (0, 1), (2, 0), (2, 1)] {
        if ctx.host.compare("<", &counts[r], &Value::int(0))?
            || ctx.host.compare("<", &counts[c], &Value::int(0))?
        {
            return Err(bela_core::Error::InvalidArgument(format!(
                "Cannot create a {} x {} matrix. Both dimensions must be positive",
                ctx.host.to_str(&counts[r])?,
                ctx.host.to_str(&counts[c])?
            ))
            .into());
        }
        matrices.push(Matrix::zeros(
            ctx.core,
            dimension(ctx, &counts[r])?,
            dimension(ctx, &counts[c])?,
        ));
    }
    for (index, (field, rows, cols)) in [
        ("_A", "num_states", "num_states"),
        ("_B", "num_states", "num_inputs"),
        ("_C", "num_outputs", "num_states"),
        ("_D", "num_outputs", "num_inputs"),
    ]
    .into_iter()
    .enumerate()
    {
        assign(
            ctx,
            &mut matrices[index],
            &left,
            &left,
            field,
            rows,
            cols,
            true,
        )?;
        assign(
            ctx,
            &mut matrices[index],
            &left,
            &right,
            field,
            rows,
            cols,
            false,
        )?;
    }
    let values = matrices
        .into_iter()
        .map(|matrix| {
            matrix_owner::values::from_arc(Arc::new((matrix, crate::MatrixClass::MutableDense)))
        })
        .collect::<Vec<_>>();
    ctx.host.construct_control_state(ctx, &values, build)
}

pub static APPEND: Op = Op::method(
    "StateSpace.append",
    "sympy.physics.control.lti.StateSpace.append",
    "StateSpace",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    append,
)
.borrow_objects();

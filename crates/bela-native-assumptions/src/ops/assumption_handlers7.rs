//! Assumption handler combinators over intrinsic or caller predicate heads.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value, bind};
use bela_core::Error;

pub fn query(
    c: &Ctx<'_>,
    predicate: &Value,
    argument: Value,
    assumptions: &Value,
) -> Result<Value> {
    let callable = c
        .host
        .function_reference(predicate)?
        .map(Value::Function)
        .unwrap_or_else(|| predicate.clone());
    if !c.host.is_callable(&callable) {
        return Err(Error::Type(format!(
            "'{}' object is not callable",
            c.host.type_name(predicate)
        ))
        .into());
    }
    let applied = if c.host.same_object(predicate, &Value::Class("bool".into())) {
        Value::Bool(c.truthy(&argument)?)
    } else if c.host.same_object(predicate, &Value::Class("int".into())) {
        Value::Int(c.host.int(&argument)?)
    } else {
        crate::ops::n11_assumptions_calls::invoke().run(
            c,
            &bind(
                crate::ops::n11_assumptions_calls::invoke(),
                vec![callable, argument],
                Vec::<(&str, Value)>::new(),
            )?,
        )?
    };
    super::assumptions::ASK.run(
        c,
        &bind(
            &super::assumptions::ASK,
            vec![applied, assumptions.clone()],
            Vec::<(&str, Value)>::new(),
        )?,
    )
}

pub fn group(
    c: &Ctx<'_>,
    iterator: &Value,
    assumptions: &Value,
    predicate: &Value,
) -> Result<Value> {
    let mut other = false;
    while let Some(argument) = c.host.next_object(iterator)? {
        match query(c, predicate, argument, assumptions)? {
            Value::Bool(true) => (),
            Value::None => return Ok(Value::None),
            _ if other => return Ok(Value::None),
            _ => other = true,
        }
    }
    Ok(Value::Bool(!other))
}

pub fn closed(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = c.host.borrow_attr(&a.value(0), "args")?;
    let iterator = c.host.iterator(&args)?;
    group(c, &iterator, &a.value(1), &a.value(2))
}
pub fn block_elements(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let blocks = c.host.borrow_attr(&a.value(1), "blocks")?;
    let iterator = c.host.iterator(&blocks)?;
    while let Some(block) = c.host.next_object(&iterator)? {
        if !c.truthy(&query(c, &a.value(0), block, &a.value(2))?)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}
pub fn slice_elements(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let parent = c.host.borrow_attr(&a.value(1), "parent")?;
    query(c, &a.value(0), parent, &a.value(2))
}
pub fn multiplication_elements(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = c.host.borrow_attr(&a.value(2), "args")?;
    let iterator = c.host.iterator(&args)?;
    let mut scalars = Vec::new();
    let mut matrices = Vec::new();
    while let Some(argument) = c.host.next_object(&iterator)? {
        if c.host
            .instance_of(&argument, &Value::Class("MatrixExpr".into()))?
        {
            matrices.push(argument);
        } else {
            scalars.push(argument);
        }
    }
    let scalar_iterator = c.host.iterator(&Value::Tuple(scalars))?;
    let scalar = group(c, &scalar_iterator, &a.value(3), &a.value(1))?;
    // The source builds a list before fuzzy_and: both groups are evaluated,
    // even when the scalar result already determines the final False.
    let matrix_iterator = c.host.iterator(&Value::Tuple(matrices))?;
    let matrix = group(c, &matrix_iterator, &a.value(3), &a.value(0))?;
    Ok(
        if matches!(scalar, Value::Bool(false)) || matches!(matrix, Value::Bool(false)) {
            Value::Bool(false)
        } else if scalar.is_none() || matrix.is_none() {
            Value::None
        } else {
            Value::Bool(true)
        },
    )
}

pub static CLOSED: Op = Op::function(
    "test_closed_group",
    "sympy.assumptions.handlers.common.test_closed_group",
    &[
        pos("expr", Ty::Any),
        pos("assumptions", Ty::Any),
        pos("key", Ty::Any),
    ],
    Ty::Any,
    closed,
)
.borrow_objects();
pub static BLOCK: Op = Op::function(
    "BM_elements",
    "sympy.assumptions.handlers.matrices.BM_elements",
    &[
        pos("predicate", Ty::Any),
        pos("expr", Ty::Any),
        pos("assumptions", Ty::Any),
    ],
    Ty::Any,
    block_elements,
)
.borrow_objects();
pub static SLICE: Op = Op::function(
    "MS_elements",
    "sympy.assumptions.handlers.matrices.MS_elements",
    &[
        pos("predicate", Ty::Any),
        pos("expr", Ty::Any),
        pos("assumptions", Ty::Any),
    ],
    Ty::Any,
    slice_elements,
)
.borrow_objects();
pub static MUL: Op = Op::function(
    "MatMul_elements",
    "sympy.assumptions.handlers.matrices.MatMul_elements",
    &[
        pos("matrix_predicate", Ty::Any),
        pos("scalar_predicate", Ty::Any),
        pos("expr", Ty::Any),
        pos("assumptions", Ty::Any),
    ],
    Ty::Any,
    multiplication_elements,
)
.borrow_objects();

// The default blocks property is an engine computation (BlockDiagMatrix
// creates off-diagonal zero blocks), not a frontend mathematical callback.
pub static BLOCKS_VIEW: Op = Op::function(
    "_block_blocks",
    "sympy_bela._runtime.block_blocks",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(
            bela_matrices::expressions::blockmatrix::blocks_expr(&a.expr(c, 0)?)?,
        ))
    },
);

// Typed literal construction for C: no expression-parser constructor extension.
pub static SLICE_VALUE: Op = Op::function(
    "_matrix_slice",
    "sympy_bela._runtime.matrix_slice",
    &[
        pos("parent", Ty::Basic),
        pos("rows", Ty::Basic),
        pos("cols", Ty::Basic),
    ],
    Ty::Basic,
    |c, a| {
        use bela_matrices::expressions::slice::Index;
        use bela_matrices::expressions::slice::new;
        let bounds = |value: bela_core::Expr| -> Result<Index> {
            let values = value.args();
            if values.len() != 3 {
                return Err(
                    Error::InvalidArgument("matrix slice data needs three bounds".into()).into(),
                );
            }
            Ok(Index::Slice(
                Some(values[0].clone()),
                Some(values[1].clone()),
                Some(values[2].clone()),
            ))
        };
        Ok(Value::Expr(new(
            c.core,
            &a.expr(c, 0)?,
            &bounds(a.expr(c, 1)?)?,
            &bounds(a.expr(c, 2)?)?,
        )?))
    },
);

//! Common tensor factories over the existing names and tensor-index kernels.
use crate::op::pos;
use crate::{Ctx, Op, Ty, Value};
use bela_core::Error;
use bela_tensor::tens::index;

pub static INDICES: Op = Op::function(
    "tensor_indices",
    "sympy.tensor.tensor.tensor_indices",
    &[pos("s", Ty::Any), pos("typ", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a| {
        let names = a.value(0);
        if c.string_value(&names).is_none() {
            return Err(Error::InvalidArgument("expecting a string".into()).into());
        }
        static SYMBOLS: crate::operation_ref::OperationRef =
            crate::operation_ref::OperationRef::new("symbols");
        let op = &*SYMBOLS;
        let args = crate::bind(op, vec![names], vec![("seq", Value::Bool(true))])?;
        let symbols = op.run(c, &args)?;
        let Value::Tuple(symbols) = symbols else {
            unreachable!()
        };
        if symbols.is_empty() {
            return Ok(Value::List(vec![]));
        }
        let typ = c.sympify_expr(&a.value(1))?;
        let mut result = symbols
            .iter()
            .map(|name| {
                Ok(Value::Expr(index::tensor_index(
                    c.core,
                    index::IndexName::Name(c.sympify_expr(name)?),
                    &typ,
                    true,
                    None,
                )?))
            })
            .collect::<crate::Result<Vec<_>>>()?;
        if result.len() == 1 {
            Ok(result.pop().unwrap())
        } else {
            Ok(Value::List(result))
        }
    },
);
crate::register_ops! { INDICES, }

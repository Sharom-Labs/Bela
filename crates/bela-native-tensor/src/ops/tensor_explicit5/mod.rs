//! Array leaf expansion and indexed conformance, using owned array values.
use crate::arrays::ArrayValue;
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use std::sync::Arc;
use bela_core::{Error, indexed::index_methods as im};
use bela_tensor::array as ar;
use bela_tensor::array::Array;
use bela_tensor::array::Storage;
use bela_tensor::array::snapshot::Class;
use bela_tensor::array::snapshot::Snapshot;
use bela_tensor::array_expr as ae;
use bela_tensor::array_expr::ArrClass;
use bela_tensor::array_expr::elements;
fn explicit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.sympify_expr(&a.value(0))?;
    let class = ae::class(&e).ok_or_else(|| Error::Type("not an array expression".into()))?;
    let raw = if class == ArrClass::ArraySymbol {
        e.args()[1].args()
    } else {
        e.args()
    };
    let message = if class == ArrClass::ArraySymbol {
        "cannot express explicit array with symbolic shape"
    } else {
        "Cannot return explicit form for symbolic shape."
    };
    let shape = raw
        .iter()
        .map(|e| {
            e.as_number()
                .and_then(|n| match n {
                    bela_core::Number::Integer(i) => i.to_i64(),
                    _ => None,
                })
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| Error::InvalidArgument(message.into()))
        })
        .collect::<bela_core::Result<Vec<_>>>()?;
    let count = ar::size(&shape).map_err(Error::InvalidArgument)?;
    let mut data = Vec::with_capacity(count);
    for k in 0..count {
        data.push(match class {
            ArrClass::ArraySymbol => elements::getitem(
                &e,
                ar::coordinates(k, &shape)
                    .into_iter()
                    .map(|i| c.core.integer(i as i64))
                    .collect(),
            )?,
            ArrClass::OneArray => c.core.one(),
            ArrClass::ZeroArray => c.core.zero(),
            _ => unreachable!(),
        });
    }
    Ok(bela_native_tensor_support::value(Arc::new(ArrayValue { live: Default::default(),
        snapshot: Snapshot::checked(
            Array {
                shape,
                storage: Storage::Dense(data),
            },
            vec![],
            Class::ImmutableDense,
            false,
        )?,
        raw: Default::default(),
        source: None,
    })))
}
macro_rules! expansions{($($id:ident,$owner:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".as_explicit"),concat!("sympy.tensor.array.expressions.array_expressions.",$owner,".as_explicit"),$owner,&[pos("self",Ty::Any)],Ty::Any,explicit);
 )*};}
expansions! {SYMBOL,"ArraySymbol";ZERO,"ZeroArray";ONE,"OneArray";}
pub static INDICES: Op = Op::function(
    "index_methods.get_indices",
    "sympy.tensor.index_methods.get_indices",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let raw = a.value(0);
        let indices = if raw.is_none() {
            vec![]
        } else {
            let basic = c.host.basic_expr(&raw)?;
            if basic.is_none() {
                c.host.get_attr(&raw, "is_Atom")?;
            }
            im::get_indices(&basic.map(Ok).unwrap_or_else(|| c.convert(&raw))?)?
        };
        Ok(Value::Tuple(vec![
            Value::Set(indices.into_iter().map(Value::Expr).collect()),
            Value::Dict(vec![]),
        ]))
    },
);

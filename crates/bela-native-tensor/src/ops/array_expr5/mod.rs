//! Array-expression conversion and structural method shapes.
use crate::context::readers::list;
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr};
use bela_tensor::array_expr::contraction;
use bela_tensor::array_expr::from_indexed;
use bela_tensor::array_expr::from_matrix;
use bela_tensor::array_expr::permute;
use bela_tensor::array_expr::to_matrix;
fn unary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if a.op.name == "nest_permutation"
        && !matches!(a.value(0),Value::Expr(ref e) if bela_tensor::array_expr::is(e,bela_tensor::array_expr::ArrClass::PermuteDims))
    {
        return Ok(a.value(0));
    }
    let e = c.sympify_expr(&a.value(0))?;
    let name = a.op.name.rsplit('.').next().unwrap();
    let e = match name {
        "convert_matrix_to_array" => from_matrix::convert_matrix_to_array(&e)?,
        "convert_array_to_matrix" => {
            return Ok(to_matrix::convert_array_to_matrix(&e)?
                .map(Value::Expr)
                .unwrap_or(Value::None));
        }
        "identify_removable_identity_matrices" => {
            to_matrix::recognize::identify_removable_identity_matrices(&e)?
        }
        "identify_hadamard_products" => to_matrix::recognize::identify_hadamard_products(&e)?,
        "remove_identity_matrices" => {
            let (expr, removed) = to_matrix::recognize::remove_identity_matrices(&e)?;
            return Ok(Value::Tuple(vec![
                Value::Expr(expr),
                Value::List(
                    removed
                        .into_iter()
                        .map(|i| Value::int_u64(i as u64))
                        .collect(),
                ),
            ]));
        }
        "nest_permutation" => permute::nest_permutation(&e)?,
        "split_multiple_contractions" => contraction::split_multiple_contractions(&e)?,
        "flatten_contraction_of_diagonal" => contraction::flatten_contraction_of_diagonal(&e)?,
        "sort_args_by_name" => contraction::sort_args_by_name(&e)?,
        _ => unreachable!(),
    };
    Ok(Value::Expr(e))
}
macro_rules! functions{($($id:ident,$home:literal,$name:literal;)*)=>{$(
 pub static $id:Op=Op::function($name,concat!("sympy.tensor.array.expressions.",$home,".",$name),&[pos("expr",Ty::Any)],Ty::Any,unary);
 )*};}
functions! {
 FROM_MATRIX,"from_matrix_to_array","convert_matrix_to_array";
 TO_MATRIX,"from_array_to_matrix","convert_array_to_matrix";
 IDENTIFY_IDENTITIES,"from_array_to_matrix","identify_removable_identity_matrices";
 IDENTIFY_HADAMARD,"from_array_to_matrix","identify_hadamard_products";
 REMOVE_IDENTITIES,"from_array_to_matrix","remove_identity_matrices";
 NEST_PERMUTATION,"array_expressions","nest_permutation";
}
macro_rules! methods{($($id:ident,$owner:literal,$name:literal;)*)=>{$(
 pub static $id:Op=Op::method(concat!($owner,".",$name),concat!("sympy.tensor.array.expressions.array_expressions.",$owner,".",$name),$owner,&[pos("self",Ty::Any)],Ty::Any,unary);
 )*};}
methods! {
 PERMUTE_NEST,"PermuteDims","nest_permutation";
 SPLIT_CONTRACTIONS,"ArrayContraction","split_multiple_contractions";
 FLATTEN_DIAGONAL,"ArrayContraction","flatten_contraction_of_diagonal";
 SORT_ARGS,"ArrayContraction","sort_args_by_name";
}
pub static TO_INDEXED: Op = Op::function(
    "convert_array_to_indexed",
    "sympy.tensor.array.expressions.from_array_to_indexed.convert_array_to_indexed",
    &[pos("expr", Ty::Any), pos("indices", Ty::Any)],
    Ty::Any,
    |c, a| super::array_to_indexed13::public_convert(c, a.value(0), a.value(1)),
)
.borrow_objects();
pub static FROM_INDEXED: Op = Op::function(
    "convert_indexed_to_array",
    "sympy.tensor.array.expressions.from_indexed_to_array.convert_indexed_to_array",
    &[
        pos("expr", Ty::Any),
        opt("first_indices", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let first = a.value(1);
        let first = if first.is_none() {
            None
        } else {
            Some(
                list(c, &first)?
                    .iter()
                    .map(|v| c.sympify_expr(v))
                    .collect::<Result<Vec<_>>>()?,
            )
        };
        Ok(Value::Expr(from_indexed::convert_indexed_to_array(
            &c.sympify_expr(&a.value(0))?,
            first,
        )?))
    },
);

/// Genuine checked array-expression constructors, used by the shared fixture
/// codec alongside the abstract tensor constructors.
pub fn construct(c: &Ctx<'_>, name: &str, args: &[Value]) -> Result<Expr> {
    if name != "TensorProduct" && bela_tensor::array_expr::ArrClass::from_name(name).is_some() {
        let mut values = vec![Value::str(name)];
        values.extend_from_slice(args);
        let operation = &super::slim_te1_array_new::NEW;
        let bound = crate::bind::<&str>(operation, values, vec![])?;
        return c.sympify_expr(&operation.run(c, &bound)?);
    }
    // TensorProduct fixture fields describe the unevaluated node, including
    // evaluate=False; unlike its public constructor this codec must not fold.
    if name == "TensorProduct" {
        return Ok(bela_tensor::array_expr::raw(
            c.core,
            bela_tensor::array_expr::ArrClass::TensorProduct,
            args.iter()
                .map(|value| c.sympify_expr(value))
                .collect::<Result<Vec<_>>>()?,
        ));
    }
    Err(Error::Type(format!("unsupported tensor codec class {name}")).into())
}

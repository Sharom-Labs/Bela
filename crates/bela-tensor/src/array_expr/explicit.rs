//! Explicit evaluation of symbolic arrays, independent of a binding runtime.
//! The protocol supplies representations and scalar/user callbacks only.
use crate::array_expr::{self as ae, ArrClass, elements};
use bela_core::{Error, Expr, Result};

pub trait Protocol {
    type Value: Clone;
    fn expression(&self, e: &Expr) -> Result<Self::Value>;
    fn scalar(&self, v: &Self::Value) -> Result<Expr>;
    fn explicit(&self, v: Self::Value) -> Result<Self::Value>;
    fn is_array(&self, v: &Self::Value) -> Result<bool>;
    fn is_matrix(&self, v: &Self::Value) -> Result<bool>;
    fn is_matrix_expr(&self, v: &Self::Value) -> Result<bool>;
    fn array(&self, v: Self::Value) -> Result<Self::Value>;
    fn operation(&self, name: &str, args: Vec<Self::Value>) -> Result<Self::Value>;
    fn add(&self, a: Self::Value, b: Self::Value) -> Result<Self::Value>;
    fn scalar_cell(&self, v: Self::Value) -> Result<Self::Value>;
    fn apply(&self, v: Self::Value, function: &Expr) -> Result<Self::Value>;
    fn reshape(&self, v: Self::Value, shape: &[Expr]) -> Result<Self::Value>;
}

pub fn evaluate<P: Protocol>(p: &P, object: P::Value, e: &Expr) -> Result<P::Value> {
    let class =
        ae::class(e).ok_or_else(|| Error::InvalidArgument("not an array expression".into()))?;
    let a = e.args();
    let sub = |e: &Expr| p.explicit(p.expression(e)?);
    match class {
        ArrClass::ArraySum => {
            let result = sub(&ae::sum::explicit_body(e)?)?;
            if p.is_array(&result)? {
                Ok(result)
            } else {
                p.array(result)
            }
        }
        ArrClass::ArrayTensorProduct => {
            p.operation("tensorproduct", a.iter().map(sub).collect::<Result<_>>()?)
        }
        ArrClass::ArrayAdd => {
            let terms = a.iter().map(sub).collect::<Result<Vec<_>>>()?;
            let mut normalize = false;
            for v in &terms {
                normalize |= p.is_array(v)?;
            }
            let mut acc = None;
            for mut v in terms {
                if normalize && !p.is_array(&v)? {
                    v = p.array(v)?;
                }
                acc = Some(match acc {
                    None => v,
                    Some(sum) => p.add(sum, v)?,
                });
            }
            acc.ok_or_else(|| {
                Error::Type("reduce() of empty iterable with no initial value".into())
            })
        }
        ArrClass::PermuteDims => {
            p.operation("permutedims", vec![sub(&a[0])?, p.expression(&a[1])?])
        }
        ArrClass::ArrayDiagonal | ArrClass::ArrayContraction => {
            if class == ArrClass::ArrayDiagonal {
                if let Some(normalized) = ae::diagonal::explicit_form(e)? {
                    return sub(&normalized);
                }
            }
            let mut args = vec![sub(&a[0])?];
            for group in &a[1..] {
                args.push(p.expression(group)?);
            }
            p.operation(
                if class == ArrClass::ArrayDiagonal {
                    "tensordiagonal"
                } else {
                    "tensorcontraction"
                },
                args,
            )
        }
        ArrClass::ArrayElementwiseApplyFunc => {
            let mut x = sub(&a[1])?;
            if let Some(function) = elements::explicit_scalar_function(e)? {
                if p.is_array(&x)? {
                    x = p.scalar_cell(x)?;
                }
                return p.expression(&bela_matrices::expressions::applyfunc::apply(
                    &function,
                    &p.scalar(&x)?,
                )?);
            }
            p.apply(x, &a[0])
        }
        ArrClass::Reshape => {
            let mut x = sub(&a[0])?;
            if p.is_matrix(&x)? {
                x = p.array(x)?;
            } else if p.is_matrix_expr(&x)? {
                return Ok(object);
            }
            p.reshape(x, a[1].args())
        }
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'as_explicit'",
            class.name()
        ))),
    }
}

/// Flatten nested held tensor products after their eager coefficient has been
/// calculated. This is representation-independent constructor mathematics.
pub fn tensor_product_items(ctx: &bela_core::Context, coefficient: Expr, rest: Vec<Expr>) -> Expr {
    let mut items = Vec::new();
    if !coefficient.is_one() {
        items.push(coefficient);
    }
    items.extend(rest);
    let mut flat = Vec::new();
    for x in items {
        if ae::is(&x, ArrClass::TensorProduct) {
            flat.extend(x.args().iter().cloned());
        } else {
            flat.push(x);
        }
    }
    ae::raw(ctx, ArrClass::TensorProduct, flat)
}

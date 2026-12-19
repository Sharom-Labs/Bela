//! Core random-number helpers over the shared CPython stream.
use super::polys::elements::operators::{Arith, binary};
use crate::{
    Value,
    bind::{Args, bind},
    context::Ctx,
    error::Result,
    op::{Lit, Op, Ty, opt},
};
static NSIMPLIFY: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("nsimplify");

fn uniform(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    // Python evaluates the span before drawing. An invalid span must not
    // consume a random value, nor may failure of the first interval draw B.
    let span = binary(c, Arith::Sub, b, a)?;
    let draw = Value::Float(
        bela_native_ntheory_support::primitive_source::typed(
            c.host.random_source(&Value::Builtin("_sympy_random"))?,
        )
        .draw()?,
    );
    binary(c, Arith::Add, a, &binary(c, Arith::Mul, &span, &draw)?)
}
pub static COMPLEX: Op = Op::function(
    "random_complex_number",
    "sympy.core.random.random_complex_number",
    &[
        opt("a", Ty::Any, Lit::Int(2)),
        opt("b", Ty::Any, Lit::Int(-1)),
        opt("c", Ty::Any, Lit::Int(3)),
        opt("d", Ty::Any, Lit::Int(1)),
        opt("rational", Ty::Any, Lit::Bool(false)),
        opt("tolerance", Ty::Any, Lit::None),
    ],
    Ty::Any,
    complex,
);
fn complex(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (mut re, mut im) = (
        uniform(c, &a.value(0), &a.value(2))?,
        uniform(c, &a.value(1), &a.value(3))?,
    );
    if a.truthy(c, 4)? {
        let op = &NSIMPLIFY;
        let simplify = |v| {
            op.run(
                c,
                &bind::<String>(
                    op,
                    vec![v],
                    vec![
                        ("rational".into(), Value::Bool(true)),
                        ("tolerance".into(), a.value(5)),
                    ],
                )?,
            )
        };
        re = simplify(re)?;
        im = simplify(im)?;
    }
    let imaginary = binary(
        c,
        Arith::Mul,
        &Value::Expr(c.core.special(bela_core::Special::ImaginaryUnit)),
        &im,
    )?;
    let result = binary(c, Arith::Add, &re, &imaginary)?;
    // The complex constructor canonicalizes an entirely zero number to S.Zero,
    // including the Float-zero component case (not an assumed-zero symbol).
    if matches!(&result, Value::Expr(e) if e.as_number().is_some_and(bela_core::Number::is_zero)) {
        return Ok(Value::Expr(c.core.zero()));
    }
    Ok(result)
}

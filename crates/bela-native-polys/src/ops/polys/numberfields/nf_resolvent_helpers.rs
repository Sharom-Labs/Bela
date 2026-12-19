//! Small resolvent presentation helpers, independent of resolvent state.
use crate::op::{Lit, opt, pos};
use crate::{Ctx, Op, Result, Ty, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_traits::{Signed, ToPrimitive};
use bela_core::Error;

pub static S_VARS: Op = Op::function(
    "s_vars",
    "sympy.polys.numberfields.galois_resolvents.s_vars",
    &[pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let n = ctx.host.index_integer(&a.value(0))?.to_big();
        if n.is_negative() {
            return Ok(Value::List(Vec::new()));
        }
        let n = n.to_usize().ok_or(Error::Memory)?;
        let mut values = Vec::new();
        values.try_reserve(n).map_err(|_| Error::Memory)?;
        for i in 0..n {
            values.push(Value::Expr(ctx.core.symbol(&format!("s{}", i + 1))));
        }
        Ok(Value::List(values))
    },
);

fn append(ctx: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    if let (Value::Str(a), Value::Str(b)) = (&a, &b) {
        return Ok(Value::str(&format!("{a}{b}")));
    }
    if let Some(v) = ctx.host.binary_operator("+", &a, &b)? {
        return Ok(v);
    }
    Err(Error::Type(format!(
        "can only concatenate str (not \"{}\") to str",
        ctx.host.type_name(&b)
    ))
    .into())
}
pub static WRAP: Op = Op::function(
    "wrap",
    "sympy.polys.numberfields.galois_resolvents.wrap",
    &[pos("text", Ty::Any), opt("width", Ty::Any, Lit::Int(80))],
    Ty::Any,
    |ctx, a| {
        let width = a.value(1);
        let text = a.value(0);
        // Keep the common string path linear in the output length.
        if let Value::Str(text) = text {
            let mut output = String::with_capacity(text.len());
            let mut column = 0usize;
            for c in text.chars() {
                if c == ' '
                    && ctx
                        .host
                        .compare(">", &Value::int_u64(column as u64), &width)?
                {
                    output.push('\n');
                    column = 0;
                } else {
                    output.push(c);
                    column += 1;
                }
            }
            return Ok(Value::str(&output));
        }
        let it = ctx.host.iterator(&text)?;
        let mut output = Value::str("");
        let mut column = 0usize;
        while let Some(c) = ctx.host.next_object(&it)? {
            if ctx.host.eq(&c, &Value::str(" "))?
                && ctx
                    .host
                    .compare(">", &Value::int_u64(column as u64), &width)?
            {
                output = append(ctx, output, Value::str("\n"))?;
                column = 0;
            } else {
                output = append(ctx, output, c)?;
                column += 1;
            }
        }
        Ok(output)
    },
);

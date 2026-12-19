//! Small matrix conveniences composed from the existing shared operations.
use super::{call_method, matrix_of};
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos, varkw},
};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
const SELF: crate::op::Param = pos("self", Ty::Matrix);
macro_rules! method {
    ($id:ident,$name:literal,$params:expr,$kernel:expr) => {
        pub static $id: Op = super::method(
            concat!("MatrixBase.", $name),
            concat!("sympy.matrices.matrixbase.MatrixBase.", $name),
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
fn permutation(c: &Ctx<'_>, a: &Args, direction: &str) -> Result<Value> {
    call_method(
        c,
        &super::PERMUTE_ROWS,
        a.value(0),
        vec![a.value(1)],
        vec![("direction", Value::str(direction))],
    )
}
method!(
    PERMUTE_FWD,
    "permuteFwd",
    &[SELF, pos("perm", Ty::Any)],
    |c, a| permutation(c, a, "forward")
);
method!(
    PERMUTE_BKWD,
    "permuteBkwd",
    &[SELF, pos("perm", Ty::Any)],
    |c, a| permutation(c, a, "backward")
);
method!(
    BERKOWITZ_EIGENVALS,
    "berkowitz_eigenvals",
    &[SELF, varkw("flags")],
    |c, a| call_method(
        c,
        &super::EIGENVALS,
        a.value(0),
        vec![],
        a.varkw
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect()
    )
);
method!(
    JORDAN_CELL_METHOD,
    "jordan_cell",
    &[SELF, pos("eigenval", Ty::Any), pos("n", Ty::Any)],
    |c, a| call_method(
        c,
        &super::JORDAN_BLOCK,
        a.value(0),
        vec![],
        vec![("size", a.value(2)), ("eigenvalue", a.value(1))]
    )
);
method!(
    JORDAN_CELLS,
    "jordan_cells",
    &[SELF, opt("calc_transformation", Ty::Any, Lit::Bool(true))],
    |c, a| {
        // The source deliberately ignores calc_transformation, without bool conversion.
        let pair = call_method(c, &super::JORDAN_FORM, a.value(0), vec![], vec![])?;
        let pair = crate::context::readers::list(c, &pair)?;
        if pair.len() != 2 {
            return Err(bela_core::Error::InvalidArgument(if pair.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    pair.len()
                )
            } else {
                "too many values to unpack (expected 2)".into()
            })
            .into());
        }
        let blocks = call_method(c, &super::GET_DIAG_BLOCKS, pair[1].clone(), vec![], vec![])?;
        Ok(Value::Tuple(vec![pair[0].clone(), blocks]))
    }
);
fn parts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = |name| {
        Value::Function(crate::function_classes::known(name).expect("builtin complex-part head"))
    };
    let re = call_method(c, &super::APPLYFUNC, a.value(0), vec![f("re")], vec![])?;
    let im = call_method(c, &super::APPLYFUNC, a.value(0), vec![f("im")], vec![])?;
    Ok(Value::Tuple(vec![re, im]))
}
method!(
    AS_REAL_IMAG,
    "as_real_imag",
    &[SELF, opt("deep", Ty::Any, Lit::Bool(true)), varkw("hints")],
    |c, a| {
        let s = a.value(0);
        if c.host.has_class_member(&s, "_eval_as_real_imag")?
            && c.host.overrides(&s, "_eval_as_real_imag")
        {
            return c.host.call_method(&s, "_eval_as_real_imag", vec![], vec![]);
        }
        parts(c, a)
    }
);
pub static OPERATIONS_AS_REAL_IMAG: Op = Op::alias(
    &AS_REAL_IMAG,
    "MatrixOperations.as_real_imag",
    "sympy.matrices.common.MatrixOperations.as_real_imag",
    "MatrixOperations",
);

// Principal leading minors are exactly the signed constant coefficients of
// Berkowitz's leading characteristic polynomials (including the empty minor).
method!(BERKOWITZ_MINORS, "berkowitz_minors", &[SELF], |c, a| {
    let receiver = a.value(0);
    let mut sign = if c.host.has_class_member(&receiver, "one")? {
        c.host.get_attr(&receiver, "one")?
    } else {
        Value::Expr(c.core.one())
    };
    if c.host.has_class_member(&receiver, "berkowitz")? && c.host.overrides(&receiver, "berkowitz")
    {
        let polys = c.host.call_method(&receiver, "berkowitz", vec![], vec![])?;
        let mut out = Vec::new();
        for poly in crate::context::readers::list(c, &polys)? {
            let xs = crate::context::readers::list(c, &poly)?;
            let last = xs
                .last()
                .ok_or_else(|| bela_core::Error::Index("tuple index out of range".into()))?;
            out.push(c.host.mul(c.core, &sign, last)?);
            sign = negated(c, &sign)?;
        }
        return Ok(Value::Tuple(out));
    }
    let m = matrix_of(c, &receiver)?;
    if !m.is_square() {
        return Err(bela_core::matrix_data::MatrixError::NonSquare(String::new()).into());
    }
    let mut out = vec![c.host.mul(c.core, &sign, &Value::Expr(c.core.one()))?];
    for n in 1..=m.rows {
        let leading = bela_core::matrix_data::Matrix::new(
            n,
            n,
            (0..n)
                .flat_map(|i| (0..n).map(move |j| (i, j)))
                .map(|(i, j)| m.get(i, j).clone())
                .collect(),
        );
        out.push(
            c.host.mul(
                c.core,
                &sign,
                &Value::Expr(
                    c.core
                        .matrix_det(&leading, bela_core::matrix_data::DetMethod::Berkowitz)?,
                ),
            )?,
        );
    }
    Ok(Value::Tuple(out))
});
macro_rules! alias {
    ($id:ident,$base:ident,$name:literal) => {
        pub static $id: Op = Op::alias(
            &$base,
            concat!("MatrixDeprecated.", $name),
            concat!("sympy.matrices.matrices.MatrixDeprecated.", $name),
            "MatrixDeprecated",
        );
    };
}
alias!(DEPRECATED_PERMUTE_FWD, PERMUTE_FWD, "permuteFwd");
alias!(DEPRECATED_PERMUTE_BKWD, PERMUTE_BKWD, "permuteBkwd");
alias!(
    DEPRECATED_BERKOWITZ_EIGENVALS,
    BERKOWITZ_EIGENVALS,
    "berkowitz_eigenvals"
);
alias!(
    DEPRECATED_BERKOWITZ_MINORS,
    BERKOWITZ_MINORS,
    "berkowitz_minors"
);
alias!(DEPRECATED_JORDAN_CELL, JORDAN_CELL_METHOD, "jordan_cell");
alias!(DEPRECATED_JORDAN_CELLS, JORDAN_CELLS, "jordan_cells");

fn negated(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    Ok(match v {
        Value::Expr(e) => Value::Expr(c.core.neg(e)?),
        Value::Int(n) => Value::Int((-n.to_big()).into()),
        Value::Float(f) => Value::Float(-f),
        Value::Bool(b) => Value::int(-i64::from(*b)),
        _ => return c.host.call_method(v, "__neg__", vec![], vec![]),
    })
}

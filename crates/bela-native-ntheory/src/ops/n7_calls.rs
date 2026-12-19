// native-module: private
//! Existing operation pointers, selected once outside owner loops.
use crate::Op;
use std::sync::OnceLock;

pub(super) fn poly_new() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Poly.__new__").expect("registered Poly.__new__"))
}

pub(super) fn is_polynomial() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Expr.is_polynomial").expect("registered Expr.is_polynomial"))
}

pub(super) fn solve() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("solve").expect("registered solve"))
}

// Source Domain arithmetic deliberately falls through to its original raw operator
// when there is no domain receiver. Bind only: running the method's receiver
// conversion would reject this internal frame before reaching that same kernel.
#[derive(Clone, Copy)]
pub(super) enum Arith { Add, Sub, Mul }

pub(super) fn binary(c: &crate::Ctx<'_>, kind: Arith, a: &crate::Value, b: &crate::Value) -> crate::Result<crate::Value> {
    let op = match kind {
        Arith::Add => domain_add(),
        Arith::Sub => domain_sub(),
        Arith::Mul => domain_mul(),
    };
    let args = crate::bind(op, vec![crate::Value::None, a.clone(), b.clone()], Vec::<(&str, crate::Value)>::new())?;
    (op.kernel)(c, &args)
}

fn domain_add() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Domain.add").expect("registered Domain.add"))
}

fn domain_sub() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Domain.sub").expect("registered Domain.sub"))
}

fn domain_mul() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| crate::ops::find("Domain.mul").expect("registered Domain.mul"))
}

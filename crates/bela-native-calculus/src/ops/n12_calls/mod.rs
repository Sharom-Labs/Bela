// native-module: private
//! Cold references to existing descriptors, never new public operations.
use crate::{Ctx, Op, Result, Value};
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub enum Arith {
    Add,
    Sub,
    Mul,
}

pub fn binary(c: &Ctx<'_>, kind: Arith, a: &Value, b: &Value) -> Result<Value> {
    let op = match kind {
        Arith::Add => domain_add(),
        Arith::Sub => domain_sub(),
        Arith::Mul => domain_mul(),
    };
    // No domain receiver: the existing kernel takes its raw arithmetic fallback.
    let args = crate::bind(
        op,
        vec![Value::None, a.clone(), b.clone()],
        Vec::<(&str, Value)>::new(),
    )?;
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
pub(crate) fn evalf() -> &'static Op {
    static OP: OnceLock<&'static Op> = OnceLock::new();
    OP.get_or_init(|| {
        crate::ops::find("EvalfMixin.evalf").expect("registered EvalfMixin.evalf")
    })
}

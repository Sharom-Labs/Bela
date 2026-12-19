//! Held explicit-array differentiation. Counts and frozen operands are owned
//! expression arguments; this is representation, not a second derivative engine.
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr, Node, Result};
use std::sync::OnceLock;

struct Deferred;
impl OpaqueDef for Deferred {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        let ctx = e.context();
        let mut symbols = ctx.free_symbols(&e.args()[0]);
        for pair in &e.args()[1..] {
            symbols.extend(ctx.free_symbols(&pair.args()[1]));
        }
        Some(symbols.into_iter().collect())
    }
    fn str(&self, e: &Expr) -> Option<String> {
        let mut parts = vec![crate::display::to_str(&e.args()[0])];
        for pair in &e.args()[1..] {
            parts.push(if pair.args()[1].is_one() {
                crate::display::to_str(&pair.args()[0])
            } else {
                crate::display::to_str(pair)
            });
        }
        Some(format!("Derivative({})", parts.join(", ")))
    }
}

pub fn is_native(e: &Expr) -> bool {
    matches!(e.node(), Node::Opaque(c, _) if c.def().as_any().is::<Deferred>())
}

pub fn new(ctx: &Context, expression: Expr, counts: &[(Expr, Expr)]) -> Result<Expr> {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    let class = CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "ArrayDerivative".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Expr,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::STR | hooks::NOT_SCALAR | hooks::FREE_SYMBOLS,
            },
            Box::new(Deferred),
        )
        .expect("array derivative has no assumptions")
    });
    let mut args = vec![expression];
    for (variable, count) in counts {
        args.push(ctx.tuple(&[variable.clone(), count.clone()])?);
    }
    ctx.opaque(class, &args)
}

use crate::{Ctx, Result, Value, bind, find};
use bela_core::{Context, Expr};

pub(super) fn call(ctx: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(name).unwrap();
    op.run(ctx, &bind::<&str>(op, args, [])?)
}

pub(super) fn expr(ctx: &Ctx<'_>, name: &str, args: &[Expr]) -> Expr {
    call(ctx, name, args.iter().cloned().map(Value::Expr).collect())
        .unwrap()
        .as_expr()
        .unwrap()
        .clone()
}

pub(super) fn context() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

pub(super) fn restricted_line(ctx: &Ctx<'_>, x: &Expr) -> (Expr, Expr) {
    let c = ctx.core;
    let guard = expr(ctx, "native.NotEqual", &[x.clone(), c.one()]);
    let line = c.add([x.clone(), c.one()]).unwrap();
    let branch = Value::Tuple(vec![Value::Expr(line), Value::Expr(guard.clone())]);
    let piece = call(ctx, "native.Piecewise", vec![branch]).unwrap();
    (piece.as_expr().unwrap().clone(), guard)
}

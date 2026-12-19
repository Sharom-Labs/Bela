//! Construction cost of canonical Mul/Pow with fresh
//! (non-interned) operands. Run under `/usr/bin/time -l` for instructions.
use bela_core::{Context, Expr, Func};

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(20000);
    let rounds: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    let ctx = Context::new();
    let y = ctx.symbol("y");
    let two = ctx.integer(2);
    let half = ctx.rational(1, 2).unwrap();
    let mut keep: Vec<Expr> = Vec::with_capacity(n * 10);
    let t = std::time::Instant::now();
    for r in 0..rounds {
        for i in 0..n {
            let x = ctx.symbol(&format!("x{r}_{i}"));
            let a = ctx.mul([x.clone(), y.clone()]).unwrap();
            let b = ctx.pow(&x, &two).unwrap();
            let c = ctx.pow(&a, &y).unwrap();
            let d = ctx
                .mul([two.clone(), x.clone(), x.clone(), b.clone()])
                .unwrap();
            let e = ctx
                .pow(&ctx.add([x.clone(), y.clone()]).unwrap(), &half)
                .unwrap();
            let f = ctx.mul([d.clone(), c.clone(), e.clone()]).unwrap();
            let g = ctx.func(Func::Sin, std::slice::from_ref(&f)).unwrap();
            let h = ctx.pow(&g, &two).unwrap();
            keep.extend([a, b, c, d, e, f, g, h]);
        }
    }
    eprintln!("{} nodes kept, {:?}", keep.len(), t.elapsed());
}

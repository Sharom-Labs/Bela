//! Same ordinary engine entry points in parent and instrumented builds.
use std::time::Instant;
use bela_core::{Context, Func};
fn main() {
    bela_logic::install();
    bela_sets::install();
    bela_special::install();
    bela_codegen::install();
    bela_simplify::install();
    bela_series::install();
    bela_polys_factor::install();
    bela_polytools::install();
    bela_assumptions::install();
    bela_matrix::install();
    bela_matrices::install();
    let c = Context::new();
    let mut times = vec![];
    let mut output = String::new();
    for batch in 0..13 {
        let start = Instant::now();
        for index in 0..48 {
            let x = c.symbol(&format!("q_{batch}_{index}"));
            let sin = c.func_(Func::Sin, vec![x.clone()]);
            let cos = c.func_(Func::Cos, vec![x.clone()]);
            let pow = |v: &bela_core::Expr, n: i64| c.pow_(v, &c.integer(n));
            let mut forms = vec![];
            for k in 1..=6 {
                let arg = c.mul_(vec![c.integer(k), x.clone()]);
                let s = c.func_(Func::Sin, vec![arg.clone()]);
                let t = c.func_(Func::Cos, vec![arg]);
                forms.push(c.mul_(vec![c.add_(vec![pow(&s, 2), pow(&t, 2)]), pow(&x, k)]));
            }
            forms.push(c.add_(vec![
                c.div_(
                    &c.sub_(&pow(&sin, 4), &pow(&cos, 4)),
                    &c.sub_(&pow(&sin, 2), &pow(&cos, 2)),
                ),
                c.mul_(vec![c.func_(Func::Tan, vec![x.clone()]), cos]),
            ]));
            forms.push(c.div_(
                &c.sub_(
                    &c.add_(vec![pow(&x, 3), pow(&x, 2)]),
                    &c.add_(vec![x.clone(), c.integer(1)]),
                ),
                &c.add_(vec![
                    pow(&x, 2),
                    c.mul_(vec![c.integer(2), x]),
                    c.integer(1),
                ]),
            ));
            for e in forms {
                let r = c
                    .simplify(&e, bela_simplify::settings::SimplifyOpts::default())
                    .unwrap();
                std::hint::black_box(&r);
                if batch == 0 && index == 0 {
                    output.push_str(&format!("{r};"));
                }
            }
        }
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    println!("{output}");
    for t in times {
        print!("{t:.6} ");
    }
    println!();
}

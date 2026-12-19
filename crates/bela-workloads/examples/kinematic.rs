//! Size and time of building the kinematic workload and its Jacobian, with
//! and without flattening, in forward and reverse mode, plus the size of the
//! generated program.
//!
//! `cargo run --release -p bela-workloads --example kinematic [joints]`

use std::time::Instant;

use bela_codegen::JacobianMode;
use bela_codegen::Program;
use bela_codegen::jacobian;
use bela_core::stats::stats;
use bela_core::{Context, Options};
use bela_workloads::kinematic::build;

fn main() {
    let joints: usize = std::env::args().nth(1).map_or(11, |a| a.parse().unwrap());
    for flatten in [true, false] {
        let c = Context::with_options(Options { flatten });
        let t = Instant::now();
        let (inputs, outputs) = build(&c, joints, 2);
        let build_ms = t.elapsed().as_secs_f64() * 1e3;
        let s = stats(&outputs);
        println!(
            "flatten={flatten:5} joints={joints} inputs={}  f: build {build_ms:7.3} ms  dag nodes {:6}  dag ops {:6}  tree ops {:>22}",
            inputs.len(),
            s.dag_nodes,
            s.dag_ops(),
            s.tree_ops()
        );
        for mode in [JacobianMode::Forward, JacobianMode::Reverse] {
            let t = Instant::now();
            let jac = jacobian(&outputs, &inputs, mode).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let flat: Vec<_> = jac.into_iter().flatten().collect();
            let s = stats(&flat);
            let t = Instant::now();
            let prog = Program::new(&inputs, &flat).unwrap();
            let cg_ms = t.elapsed().as_secs_f64() * 1e3;
            let f = prog.flops();
            println!(
                "    J {mode:?}: {ms:9.3} ms  dag nodes {:7}  dag ops {:7}  tree ops {:>22}",
                s.dag_nodes,
                s.dag_ops(),
                s.tree_ops()
            );
            println!(
                "        program: {cg_ms:7.3} ms  temps {:6}  flops {:6} (add {} sub {} mul {} div {} neg {} sqrt {} pow {} call {})",
                prog.temps.len(),
                f.total(),
                f.add,
                f.sub,
                f.mul,
                f.div,
                f.neg,
                f.sqrt,
                f.pow,
                f.call
            );
        }
    }
}

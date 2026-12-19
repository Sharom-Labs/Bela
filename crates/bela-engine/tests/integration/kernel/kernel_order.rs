//! Kernel unit tests of `bela_core::order` that reach subsystems through
//! kernel hooks (simplify, the solvers, summation): they run here, with
//! every subsystem installed, since a kernel unit test cannot depend on
//! the subsystem crates.
#![allow(unused_imports)]

fn install() {
    bela_engine::install_all();
}

/// From `crates/bela-core/src/order/terms.rs`.
mod order_terms {
    use super::install;
    use bela_core::order::terms::*;
    use bela_core::*;
    use bela_core::{Context, Func};

    #[test]
    fn unevaluated_numeric_parts_are_nan_coefficients() {
        install();
        let c = Context::new();
        let f = c.func_(Func::Erfi, vec![c.special(Special::ComplexInfinity)]);
        let e = c.add_(vec![c.int(7), c.mul_(vec![c.int(3), f.clone()])]);
        for v in [f, e] {
            let z = python_complex(&v).expect("real/imaginary parts convert to floats");
            assert!(z.re.is_nan() && z.im.is_nan());
            assert!(bela_core::build::take_pending_error().is_none());
        }
    }
}

//! Kernel unit tests of `bela_sets` that reach subsystems through
//! kernel hooks (simplify, the solvers, summation): they run here, with
//! every subsystem installed, since a kernel unit test cannot depend on
//! the subsystem crates.
#![allow(unused_imports)]

fn install() {
    bela_engine::install_all();
}

/// From `crates/bela-core/src/sets/tests.rs`.
mod sets_tests {
    use super::install;
    use bela_core::*;
    use bela_core::{Compound, Context, Expr};

    fn s(e: &Expr) -> String {
        e.to_string()
    }

    #[test]
    fn relational_as_set() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let one = c.integer(1);
        let gt = c.relational(Compound::StrictGreaterThan, &x, &one).unwrap();
        assert_eq!(s(&c.as_set(&gt).unwrap()), "Interval.open(1, oo)");
        let x2 = c.pow(&x, &c.integer(2)).unwrap();
        let r = c
            .relational(Compound::StrictGreaterThan, &x2, &one)
            .unwrap();
        assert_eq!(
            s(&c.as_set(&r).unwrap()),
            "Union(Interval.open(-oo, -1), Interval.open(1, oo))"
        );
    }
}

//! Legacy `ask`/`satask` inference, compiled only into this crate's tests and,
//! with the `shadow-reference` feature, the checked crate's shadow driver.
//! The thread-local flag also covers recursive calls through installed hooks.
use std::cell::Cell;

use crate::cnf::{Cnf, Encoded};
use crate::{Error, Result};

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn active() -> bool {
    ACTIVE.get()
}

pub fn run<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.set(self.0);
        }
    }
    let _restore = Restore(ACTIVE.replace(true));
    f()
}

pub(crate) fn check_satisfiability(
    prop: &Cnf,
    nprop: &Cnf,
    factbase: &Encoded,
) -> Result<Option<bool>> {
    let mut sat_true = factbase.clone();
    let mut sat_false = factbase.clone();
    sat_true.add_cnf(prop);
    sat_false.add_cnf(nprop);
    let can_be_true = sat_true.satisfiable();
    let can_be_false = sat_false.satisfiable();
    match (can_be_true, can_be_false) {
        (true, true) => Ok(None),
        (true, false) => Ok(Some(true)),
        (false, true) => Ok(Some(false)),
        (false, false) => Err(Error::InvalidArgument("Inconsistent assumptions".into())),
    }
}

#[test]
fn reference_scope_is_unwind_safe() {
    assert!(!active());
    let result = std::panic::catch_unwind(|| {
        run(|| {
            assert!(active());
            run(|| assert!(active()));
            assert!(active());
            panic!("exercise restoration");
        });
    });
    assert!(result.is_err());
    assert!(!active());
}

#[test]
fn public_satask_matches_reference_with_and_without_known_facts() {
    use crate::satask::SataskContext;
    use crate::{Context, predicate::Pred};

    crate::test_support::install_subsystems();
    let ctx = Context::new();
    let x = ctx.symbol("satask_shadow_x");
    let q = |pred| ctx.q(pred, std::slice::from_ref(&x));
    let positive = q(Pred::Positive);
    let not_positive = ctx.not(&positive).unwrap();
    for known in [false, true] {
        for (assumptions, context, expected) in [
            (&positive, &[][..], Ok(Some(true))),
            (&not_positive, &[][..], Ok(Some(false))),
            (&ctx.boolean(true), &[][..], Ok(None)),
            (
                &positive,
                std::slice::from_ref(&not_positive),
                Err("Inconsistent assumptions"),
            ),
        ] {
            let query = || {
                ctx.satask(&positive, assumptions, context, known)
                    .map_err(|e| e.to_string())
            };
            assert_eq!(query(), expected.map_err(str::to_owned));
            assert_eq!(query(), run(query));
        }
    }
}

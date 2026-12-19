//! Integration of owner scopes with the kernel's unchanged worker capsule.
use bela_core::{Context, par, parameters};
use bela_simplify::settings;

#[test]
fn a_custom_measure_keeps_real_regions_on_the_calling_thread() {
    use std::rc::Rc;
    bela_engine::install_all();
    struct Restore(Option<usize>);
    impl Drop for Restore {
        fn drop(&mut self) {
            par::set_thread_override(self.0);
        }
    }
    let _restore = Restore(par::set_thread_override(Some(2)));
    let c = Context::new();
    let items: Vec<_> = (0..8).map(|i| c.integer(i)).collect();
    settings::with_simplify_measure(Rc::new(|_| 123.0), || {
        let result = par::map_exprs(&items, |e| {
            assert!(!par::in_worker());
            assert_eq!(c.simplify_measure(e), 123.0);
            Ok(e.clone())
        })
        .unwrap();
        assert_eq!(result, items);
    });
}

#[test]
fn ratio_diagnostics_and_packed_settings_cross_real_worker_regions() {
    bela_engine::install_all();
    struct Restore(Option<usize>, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            par::set_thread_override(self.0);
            parameters::set_evaluate(self.1);
        }
    }
    let _restore = Restore(par::set_thread_override(Some(2)), parameters::evaluate());
    let c = Context::new();
    let items: Vec<_> = (0..8).map(|i| c.integer(i)).collect();
    parameters::set_evaluate(false);
    let before = par::regions_run();
    settings::with_ratio_error(Some("caller diagnostic".into()), || {
        let result = par::map_exprs(&items, |e| {
            assert!(par::in_worker());
            assert!(!parameters::evaluate());
            assert_eq!(
                settings::ratio_error().as_deref(),
                Some("caller diagnostic")
            );
            settings::with_ratio_error(Some("nested".into()), || {
                assert_eq!(settings::ratio_error().as_deref(), Some("nested"));
            });
            assert_eq!(
                settings::ratio_error().as_deref(),
                Some("caller diagnostic")
            );
            Ok(e.clone())
        })
        .unwrap();
        assert_eq!(result, items);
    });
    assert!(
        par::regions_run() > before,
        "a ratio error must not force serial execution"
    );
    assert_eq!(settings::ratio_error(), None);
    par::map_exprs(&items, |e| {
        assert!(par::in_worker());
        assert_eq!(settings::ratio_error(), None);
        Ok(e.clone())
    })
    .unwrap();
}

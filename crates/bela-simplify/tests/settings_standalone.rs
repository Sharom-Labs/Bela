//! A fresh process with no engine/composition-root install.
use bela_core::{Context, par};
use bela_simplify::settings;

#[test]
fn a_direct_ratio_setter_installs_worker_capture_before_setting_state() {
    struct Restore(Option<usize>, Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            par::set_thread_override(self.0);
            settings::replace_ratio_error(self.1.take());
        }
    }
    let previous = settings::replace_ratio_error(Some("standalone".into()));
    let _restore = Restore(par::set_thread_override(Some(2)), previous);
    let c = Context::new();
    let items: Vec<_> = (0..8).map(|i| c.integer(i)).collect();
    let before = par::regions_run();
    let result = par::map_exprs(&items, |e| {
        assert!(par::in_worker());
        assert_eq!(settings::ratio_error().as_deref(), Some("standalone"));
        Ok(e.clone())
    })
    .unwrap();
    assert_eq!(result, items);
    assert!(par::regions_run() > before);
    settings::replace_ratio_error(None);
    par::map_exprs(&items, |e| {
        assert!(par::in_worker());
        assert_eq!(settings::ratio_error(), None);
        Ok(e.clone())
    })
    .unwrap();
}

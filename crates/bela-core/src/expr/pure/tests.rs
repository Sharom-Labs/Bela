use super::*;
use crate::function::{FunctionDef, FunctionHead};

struct HostHook(bool);
impl FunctionDef for HostHook {
    fn is_pure(&self) -> bool {
        self.0
    }
}

#[test]
fn pure_hooks_walks_keep_memos_without_granting_thread_permission() {
    for pure in [false, true] {
        let c = Context::new();
        let h = FunctionHead::new("pure_walk_F", None, &[], Box::new(HostHook(pure))).unwrap();
        let f = c.apply_unevaluated(&h, &[c.symbol("pure_walk_x")]).unwrap();
        assert!(f.needs_host());
        assert_eq!(f.has_impure_opaque(), !pure);
        let e = c
            .tuple(&[f.clone(), f.clone(), f.clone(), f.clone()])
            .unwrap();
        let mut visits = 0;
        let out = c
            .replace_bottom_up_pure(&e, &mut |node| {
                visits += usize::from(*node == f);
                Ok(None)
            })
            .unwrap();
        assert_eq!(out, e);
        assert_eq!(visits, if pure { 1 } else { 4 });
        // fu's `bu_pure` half of this test is in bela-simplify
        // (`pure_walk_tests.rs`).
    }
}

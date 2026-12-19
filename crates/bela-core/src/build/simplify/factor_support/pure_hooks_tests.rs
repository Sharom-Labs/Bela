use super::*;
use crate::function::{FunctionDef, FunctionHead};
struct HostHook(bool);
impl FunctionDef for HostHook {
    fn is_pure(&self) -> bool {
        self.0
    }
}
#[test]
fn pure_hooks_content_cache() {
    for pure in [false, true] {
        clear_memo();
        let c = Context::new();
        let h = FunctionHead::new("pure_content_F", None, &[], Box::new(HostHook(pure))).unwrap();
        let f = c
            .apply_unevaluated(&h, &[c.symbol("pure_content_x")])
            .unwrap();
        let e = c.mul_(vec![c.int(2), f.clone()]);
        let first = c.as_content_primitive_r(&e, false, true);
        assert_eq!(c.as_content_primitive_r(&e, false, true), first);
        let stored = CONTENT_PRIMITIVE.with(|m| m.borrow().keys().any(|(_, root, _)| *root == e));
        assert_eq!(stored, pure);
    }
}

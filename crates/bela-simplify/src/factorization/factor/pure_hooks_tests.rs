use super::*;
use crate::function::{FunctionDef, FunctionHead};
struct HostHook(bool);
impl FunctionDef for HostHook {
    fn is_pure(&self) -> bool {
        self.0
    }
}
#[test]
fn pure_hooks_factor_walk_cache() {
    crate::test_support::install_subsystems();
    for pure in [false, true] {
        let c = Context::new();
        let h = FunctionHead::new("pure_content_F", None, &[], Box::new(HostHook(pure))).unwrap();
        let f = c
            .apply_unevaluated(&h, &[c.symbol("pure_content_x")])
            .unwrap();
        let tuple = c.tuple(&[f.clone(), f.clone(), f.clone()]).unwrap();
        let mut memo = ExprMap::default();
        let opts = FtOpts {
            radical: false,
            clear: false,
            fraction: false,
            sign: true,
        };
        assert_eq!(c.factor_terms_guarded(&tuple, opts, &mut memo), tuple);
        assert_eq!(memo.contains_key(&f), pure);
    }
}

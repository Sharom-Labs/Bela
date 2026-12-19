use super::*;
use std::{cell::Cell, rc::Rc};

#[test]
fn a_cached_root_does_not_bypass_scoped_factor_hooks() {
    struct Observe(Rc<Cell<bool>>);
    impl crate::factor::Hooks for Observe {
        fn cache_get(&mut self, _: &BigInt) -> Option<BigInt> {
            self.0.set(true);
            None
        }
    }
    let p = crate::nextprime(&(BigInt::one() << 100usize));
    let root = primitive_root(&p).unwrap().unwrap();
    assert!(is_primitive_root(&root, &p).unwrap());
    assert_eq!(primitive_root(&p).unwrap(), Some(root.clone()));
    assert_eq!(PRIMITIVE_ROOTS.with_borrow(Vec::len), 1);
    let observed = Rc::new(Cell::new(false));
    let fresh = crate::factor::with_hooks(Box::new(Observe(observed.clone())), || {
        primitive_root(&p).unwrap()
    });
    assert_eq!(fresh, Some(root));
    assert!(observed.get());
    clear_primitive_root_memo();
    assert!(PRIMITIVE_ROOTS.with_borrow(Vec::is_empty));
}

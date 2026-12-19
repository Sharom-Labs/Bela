use super::*;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
#[test]
fn identity_is_allocation_not_ring_equality() {
    let a = PolyRing::new(vec![], Dom::ZZ);
    let b = PolyRing::new(vec![], Dom::ZZ);
    assert_eq!(a, b);
    let x = state(a.clone(), false);
    let y = state(b, false);
    assert!(!x.object().is(&y.object()));
    assert!(x.object().is(&state(a.clone(), false).object()));
    let weak = x.object().downgrade();
    drop(x);
    assert!(weak.upgrade().is_none());
    assert!(lookup(&a, false).is_none());
}

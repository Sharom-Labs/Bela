//! Kernel-only handle, keyed publication and lifetime invariants.
use super::*;

#[test]
fn handle_and_raw_ffi_roundtrip_retain_the_same_interner() {
    assert_eq!(std::mem::size_of::<Context>(), std::mem::size_of::<usize>());
    assert_eq!(std::mem::size_of::<Expr>(), std::mem::size_of::<usize>());
    let c = Context::new();
    assert_eq!(c.0.shards.len(), 64);
    assert_eq!(c.0.keyed_gens.len(), 64);
    let x = c.symbol("x");
    let pointer = c.clone().into_raw();
    let borrowed = unsafe { Context::clone_from_raw(pointer) };
    assert!(c.ptr_eq(&borrowed));
    assert_eq!(x.id(), borrowed.symbol("x").id());
    let reclaimed = unsafe { Context::from_raw(pointer) };
    assert!(c.ptr_eq(&reclaimed));
    let other = Context::new();
    assert!(!other.owns(&x));
    assert_eq!(other.check_owned(&x), Err(crate::Error::ContextMismatch));
    let imported = other.import(&x).unwrap();
    assert!(other.owns(&imported));
    assert_eq!(imported.id(), other.symbol("x").id());
}

#[test]
fn ordinary_publication_is_unique_across_threads() {
    let c = Context::new();
    let roots = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                let c = &c;
                scope.spawn(move || c.symbol("concurrent"))
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(roots.iter().all(|e| e.id() == roots[0].id()));
}

#[test]
fn kernel_measure_and_default_scope_work_without_an_owner_install() {
    let c = Context::new();
    let e = c.add([c.symbol("x"), c.one()]).unwrap();
    assert_eq!(c.simplify_measure(&e), c.count_ops(&e) as f64);
    assert!(crate::ext::simplify::enter_default_measure().is_none());
    assert_eq!(
        crate::build_simplify::with_default_simplify_measure(|| 7),
        7
    );
}

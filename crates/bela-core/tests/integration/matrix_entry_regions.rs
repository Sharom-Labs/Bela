//! The established entry mapper retains Dummy replay and deferred diagnostics.
use bela_core::{Context, Expr, par};
use std::collections::HashSet;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicUsize, Ordering},
};
use std::thread::ThreadId;

struct Probe(Expr, Arc<AtomicUsize>);
impl par::Exprs for Probe {
    fn each_expr(&self, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
        self.1.fetch_add(1, Ordering::Relaxed);
        f(&self.0)
    }
}

static PENDING: OnceLock<Mutex<HashSet<ThreadId>>> = OnceLock::new();
fn pending() -> &'static Mutex<HashSet<ThreadId>> {
    PENDING.get_or_init(Default::default)
}
struct Diagnostics;
impl bela_core::ext::lifecycle::Subsystem for Diagnostics {
    fn channels_pending(&self) -> bool {
        pending()
            .lock()
            .unwrap()
            .contains(&std::thread::current().id())
    }
    fn clear_channels(&self) {
        pending()
            .lock()
            .unwrap()
            .remove(&std::thread::current().id());
    }
}
static DIAGNOSTICS: Diagnostics = Diagnostics;

pub(super) fn matrix_entry_region_guards() {
    let previous = par::set_thread_override(Some(4));
    let c = Context::global();
    let old_dummy = c.dummy(Some("existing"), &[], None).unwrap();
    let items: Vec<_> = (0..16).map(|_| old_dummy.clone()).collect();
    let scans = Arc::new(AtomicUsize::new(0));
    let start = bela_core::dummy_count();
    let out = par::try_map(&items, || false, |e| Some(Probe(e.clone(), scans.clone())))
        .unwrap()
        .unwrap();
    assert_eq!(out.len(), items.len());
    assert!(out.iter().zip(&items).all(|(a, b)| a.0 == *b));
    assert_eq!(bela_core::dummy_count(), start);
    assert_eq!(
        scans.load(Ordering::Relaxed),
        items.len(),
        "retain the established output watermark check"
    );

    let out = par::try_map(
        &items,
        || false,
        |_| {
            Some(Probe(
                c.dummy(Some("fresh"), &[], None).ok()?,
                scans.clone(),
            ))
        },
    )
    .unwrap();
    assert!(
        out.is_none(),
        "new implicit Dummies must request serial replay"
    );
    assert_eq!(bela_core::dummy_count(), start);
    assert!(scans.load(Ordering::Relaxed) > 0);

    bela_core::ext::lifecycle::register(&DIAGNOSTICS);
    let visits = AtomicUsize::new(0);
    let out = par::try_map(
        &items,
        || false,
        |e| {
            visits.fetch_add(1, Ordering::Relaxed);
            pending()
                .lock()
                .unwrap()
                .insert(std::thread::current().id());
            // A successful-looking image with deferred diagnostics must still
            // request serial replay, with the worker channel cleared.
            Some(vec![e.clone()])
        },
    )
    .unwrap();
    assert!(out.is_none());
    assert_eq!(visits.load(Ordering::Relaxed), items.len());
    assert!(pending().lock().unwrap().is_empty());

    let scope = par::SerialScope::enter();
    let out = par::try_map(
        &items,
        || false,
        |_| -> Option<Expr> { panic!("a rejected region must not start its speculative job") },
    )
    .unwrap();
    assert!(out.is_none());
    drop(scope);

    par::set_thread_override(previous);
}

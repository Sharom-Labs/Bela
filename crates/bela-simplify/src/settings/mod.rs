//! Owner-scoped simplify callbacks, per-call memos and restoration guards.

pub use bela_core::ext::simplify::SimplifyOpts;
use bela_core::{Context, Expr};

mod parallel;
#[cfg(test)]
mod tests;
pub(crate) use parallel::capture;

/// The `measure` of the `simplify` call in progress (`count_ops` when
/// `None`).
pub type Measure = std::rc::Rc<dyn Fn(&Expr) -> f64>;

/// `simplify`'s options as a memo key: `ratio`'s bits, `inverse`, `doit`
/// and `rational`, and whether a quantity simplifier is installed.
pub type OptsKey = (Option<u64>, bool, bool, Option<bool>, bool);

thread_local! {
    static MEASURE: std::cell::RefCell<Option<Measure>> = const { std::cell::RefCell::new(None) };
}

pub type PureSimplifyMemo = std::rc::Rc<
    std::cell::RefCell<
        std::collections::HashMap<(bela_core::build::memo::Setting, Expr, OptsKey), Expr>,
    >,
>;
thread_local! {
    static PURE_MEASURE: std::cell::RefCell<Option<PureSimplifyMemo>> = const { std::cell::RefCell::new(None) };
}

/// A pure measure keeps per-call caches, never shared with another callable.
/// The callback remains caller-thread-only, just like an unmarked measure.
pub fn with_pure_simplify_measure<T>(measure: Measure, f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    struct Restore(Option<PureSimplifyMemo>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PURE_MEASURE.with(|m| *m.borrow_mut() = self.0.take());
        }
    }
    let memo = std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
    let values = std::rc::Rc::new(std::cell::RefCell::new(
        crate::hash::ExprMap::<f64>::default(),
    ));
    let cached = std::rc::Rc::new(move |e: &Expr| {
        if !crate::pure::verifying() {
            let hit = values.borrow().get(e).copied();
            if let Some(hit) = hit {
                crate::pure::hit();
                if crate::pure::debug() {
                    crate::pure::check(
                        &hit.to_bits(),
                        &crate::pure::verify(|| measure(e)).to_bits(),
                    );
                }
                return hit;
            }
        }
        let value = measure(e);
        if !crate::pure::verifying() {
            let old = if values.borrow().len() >= 4096 {
                Some(std::mem::take(&mut *values.borrow_mut()))
            } else {
                None
            };
            drop(old); // A host finalizer may re-enter the measure.
            values.borrow_mut().insert(e.clone(), value);
        }
        value
    });
    with_simplify_measure(cached, || {
        let _restore = Restore(PURE_MEASURE.with(|m| m.replace(Some(memo))));
        f()
    })
}

/// Run `f` with `measure` as `simplify`'s measure (SymPy's
/// `simplify(..., measure=measure)`).
pub fn with_simplify_measure<T>(measure: Measure, f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    struct Restore(Option<Measure>, Option<PureSimplifyMemo>);
    impl Drop for Restore {
        fn drop(&mut self) {
            MEASURE.with(|m| *m.borrow_mut() = self.0.take());
            PURE_MEASURE.with(|m| *m.borrow_mut() = self.1.take());
        }
    }
    let _restore = Restore(
        MEASURE.with(|m| m.borrow_mut().replace(measure)),
        PURE_MEASURE.with(|m| m.take()),
    );
    f()
}

/// Run `f` with `count_ops` as `simplify`'s measure: a `simplify(e)` call
/// made with SymPy's default arguments inside a `simplify` with a custom
/// measure (`simplify_logic`'s simplification of each relational).
pub(crate) fn enter_default_measure() -> Box<dyn std::any::Any> {
    struct Restore(Option<Measure>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            MEASURE.with(|m| *m.borrow_mut() = prev);
        }
    }
    Box::new(Restore(MEASURE.with(|m| m.borrow_mut().take())))
}

pub fn with_default_simplify_measure<T>(f: impl FnOnce() -> T) -> T {
    let _restore = enter_default_measure();
    f()
}

/// `a < b` between two choices, as `min(choices, key=None)` compares them.
pub type KeylessLess = std::rc::Rc<dyn Fn(&Expr, &Expr) -> bool>;

thread_local! {
    static KEYLESS: std::cell::RefCell<Option<KeylessLess>> = const { std::cell::RefCell::new(None) };
}

/// Run `f` with `shorter` choosing by comparing the choices themselves
/// (`less(c, best)`), as SymPy's `min(choices, key=measure)` does for
/// `simplify(..., measure=None)`.
pub fn with_keyless_shorter<T>(less: KeylessLess, f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    struct Restore(Option<KeylessLess>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            KEYLESS.with(|m| *m.borrow_mut() = prev);
        }
    }
    let _restore = Restore(KEYLESS.with(|m| m.borrow_mut().replace(less)));
    f()
}

thread_local! {
    /// The `TypeError` of `ratio*measure(original_expr)` for a `ratio`
    /// that can't multiply a number (`simplify(e, ratio=None)`).
    static RATIO_ERROR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Run `f` with `message` as the `TypeError` raised where `simplify`
/// compares measures with the ratio (passed as NaN).
pub fn with_ratio_error<T>(message: Option<String>, f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    struct Restore(Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            RATIO_ERROR.with(|m| *m.borrow_mut() = prev);
        }
    }
    let _restore = Restore(RATIO_ERROR.with(|m| m.replace(message)));
    f()
}

// Quantity properties belong to the embedding application's live unit registry.
// Transport its native unit-unification callback to the source pipeline stage.
pub type QuantitySimplifier = std::rc::Rc<dyn Fn(&Expr) -> Expr>;
thread_local! {
    static QUANTITY_SIMPLIFIER: std::cell::RefCell<Option<QuantitySimplifier>> = const { std::cell::RefCell::new(None) };
}

/// Whether a host callback is installed for `simplify` on this thread (a
/// custom measure, a keyless `shorter`, the units simplifier): a parallel
/// region then runs serially.
pub fn host_hooks_installed() -> bool {
    MEASURE.with(|m| m.borrow().is_some())
        || KEYLESS.with(|m| m.borrow().is_some())
        || QUANTITY_SIMPLIFIER.with(|q| q.borrow().is_some())
}

/// The ratio error in force (captured for a parallel region).
pub fn ratio_error() -> Option<String> {
    RATIO_ERROR.with(|m| m.borrow().clone())
}

/// Replace the ratio error, returning the old one.
pub fn replace_ratio_error(message: Option<String>) -> Option<String> {
    crate::install_residual();
    RATIO_ERROR.with(|m| m.replace(message))
}

pub fn with_quantity_simplifier<T>(callback: QuantitySimplifier, f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    struct Restore(Option<QuantitySimplifier>);
    impl Drop for Restore {
        fn drop(&mut self) {
            QUANTITY_SIMPLIFIER.with(|q| *q.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(QUANTITY_SIMPLIFIER.with(|q| q.borrow_mut().replace(callback)));
    f()
}

/// Temporarily remove only the units hook for a proven closed native domain.
/// The caller must establish that no input or transformation can reach a unit
/// stage. Measures/keyless hooks remain installed and still prevent workers.
pub(crate) fn without_unreachable_quantity_hook<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(Option<QuantitySimplifier>);
    impl Drop for Restore {
        fn drop(&mut self) {
            QUANTITY_SIMPLIFIER.with(|q| *q.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(QUANTITY_SIMPLIFIER.with(|q| q.borrow_mut().take()));
    f()
}

/// Whether a custom measure is in force.
pub fn measure_installed() -> bool {
    MEASURE.with(|m| m.borrow().is_some())
}

/// The keyless comparison in force (`simplify(..., measure=None)`).
pub fn keyless_shorter() -> Option<KeylessLess> {
    KEYLESS.with(|k| k.borrow().clone())
}

/// The units callback in force.
pub fn quantity_simplifier() -> Option<QuantitySimplifier> {
    QUANTITY_SIMPLIFIER.with(|q| q.borrow().clone())
}

/// The per-call memo of a pure measure in force.
pub fn pure_simplify_memo() -> Option<PureSimplifyMemo> {
    PURE_MEASURE.with(|m| m.borrow().clone())
}

/// `measure(e)`: `count_ops(e)`, or the measure given to `simplify`.
pub fn measure(c: &Context, e: &Expr) -> f64 {
    match MEASURE.with(|m| m.borrow().clone()) {
        Some(f) => f(e),
        None => c.count_ops(e) as f64,
    }
}

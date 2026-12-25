//! Integrals of a probability density over a part of its support.
use std::cell::Cell;

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Run `f`, whose integrands are densities between limits in their support.
/// A density is integrable there, so no pole lies between the limits, also
/// where their symbols don't show it.
pub fn of_density<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.set(self.0);
        }
    }
    let _restore = Restore(ACTIVE.replace(true));
    f()
}

/// Whether [`of_density`] is active.
pub fn is_density() -> bool {
    ACTIVE.get()
}

/// Set whether [`of_density`] is active, for another thread's part of its work.
pub fn set_density(active: bool) {
    ACTIVE.set(active);
}

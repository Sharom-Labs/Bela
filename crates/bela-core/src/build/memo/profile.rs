//! The construction profile: which set of construction rules the
//! constructors (`add_`, `mul_`, `pow_`, `func_`, ...) apply on this thread.
//!
//! Both views of an expression build through the same constructors on the
//! same context (audit `docs/notes/construction-rules-audit-2026-12-10.md`,
//! section 4). The SymPy profile is SymPy's automatic evaluation, byte for
//! byte; the native profile is the native construction rules (design
//! `docs/design/native-api-and-dialects.md`, "Construction rules"). A rule
//! that differs between them asks [`current`] (or [`is_native`]).
//!
//! The profile is a field of the per-thread construction flags (`Flags`),
//! so it is part of every construction memo key (through
//! [`Setting`](super::Setting) or `ContextKey`) and is
//! carried into parallel regions with the other flags. It is SymPy by
//! default and is changed only by a [`Scope`], which restores the previous
//! profile when dropped, also while a panic unwinds:
//!
//! - native entry points (the native `Expression` operators, native
//!   function objects, the C API's constructors) enter [`native`];
//! - host callbacks (Python hooks, C callbacks, host conversion) and
//!   assumption deduction enter [`sympy`], so code that the native profile
//!   did not audit never runs under it, and facts cached on shared nodes
//!   don't depend on which view asked first.
//!
//! Library algorithms (`expand`, `subs`, `diff`, ...) keep the SymPy profile
//! until each one is moved to the native profile with its own tests.

use super::{FLAGS, Field, field};

/// Which construction rules apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Profile {
    /// SymPy's automatic evaluation (the SymPy dialect).
    #[default]
    SymPy,
    /// The native construction rules (the native API and the C API).
    Native,
}

const PROFILE: Field<Profile> = field!(profile);

/// The profile the constructors on this thread apply.
#[inline]
pub fn current() -> Profile {
    FLAGS.get().profile
}

/// Whether the constructors on this thread apply the native rules.
#[inline]
pub fn is_native() -> bool {
    current() == Profile::Native
}

/// A change of this thread's profile, undone when dropped (also during a
/// panic's unwinding).
#[must_use = "the profile is restored when the scope is dropped"]
pub struct Scope(Option<Profile>);

impl Drop for Scope {
    #[inline]
    fn drop(&mut self) {
        if let Some(previous) = self.0 {
            PROFILE.set(previous);
        }
    }
}

/// Apply `profile` until the returned scope is dropped.
#[inline]
pub fn enter(profile: Profile) -> Scope {
    if current() == profile {
        return Scope(None);
    }
    Scope(Some(PROFILE.replace(profile)))
}

/// Apply the native rules until the returned scope is dropped: for native
/// entry points.
#[inline]
pub fn native() -> Scope {
    enter(Profile::Native)
}

/// Apply SymPy's rules until the returned scope is dropped: around host
/// callbacks and other code not audited for the native profile.
#[inline]
pub fn sympy() -> Scope {
    enter(Profile::SymPy)
}

/// `f()` under `profile`.
#[inline]
pub fn with<R>(profile: Profile, f: impl FnOnce() -> R) -> R {
    let _scope = enter(profile);
    f()
}

#[cfg(test)]
thread_local! {
    static TEST_RULE: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// Test-only construction rule at the memo named `site`: while that site
/// is enabled ([`enable_test_rule`]), a value it computes under the native
/// profile is `native()` instead of `computed`. A memo whose key missed the
/// profile would then hand one profile's value to the other.
#[cfg(test)]
pub(crate) fn test_rule<T>(site: &'static str, computed: T, native: impl FnOnce() -> T) -> T {
    if TEST_RULE.get() == Some(site) && is_native() {
        native()
    } else {
        computed
    }
}

/// Enable [`test_rule`] at `site` on this thread until the returned guard
/// is dropped.
#[cfg(test)]
pub(crate) fn enable_test_rule(site: &'static str) -> crate::unwind::OnDrop<impl FnMut()> {
    let previous = TEST_RULE.replace(Some(site));
    crate::unwind::OnDrop(move || TEST_RULE.set(previous))
}

#[cfg(test)]
#[path = "profile/tests.rs"]
mod tests;

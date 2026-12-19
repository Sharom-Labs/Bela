//! Per-thread memos of pure, costly computations that the solvers ask for
//! again and again with the same expression (SymPy's `@cacheit`).
//!
//! An entry is stored only when nothing cut the computation short (see
//! [`eval_stamp`](super::func::eval_stamp)), and its key records the
//! thread's settings that change what the engine builds ([`Setting`]).
//! `clear_cache()` (and a change of `distribute` or `exp_is_pow`) empties
//! the memos through [`super::clear_memos`].
//!
//! The context is keyed by address. That address can't be reused while an
//! entry lives: the entry's expressions hold their context alive.

mod kept_powers;
mod lru;
pub mod profile;
pub use kept_powers::KeptPowers;
pub(crate) use lru::Lru;
pub use profile::Profile;

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::thread::LocalKey;

use crate::expr::{Context, Expr};

/// The per-thread settings that can change what simplification,
/// expansion, factoring or differentiation return, kept together so that
/// a memo key reads them all at once. Each owning module reads and sets
/// its own field through the [`field`] handle it declares.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) kept: KeptPowers,
    pub(crate) sparse_exponents: bool,
    pub(crate) distribute: bool,
    pub(crate) exp_is_pow: bool,
    pub(crate) evaluate: bool,
    pub(crate) dotprodsimp: Option<bool>,
    pub(crate) distribute_order: bool,
    pub(crate) nonrep: bool,
    pub(crate) minpoly_hook: bool,
    pub(crate) dummy_generator: Option<usize>,
    /// Which construction rules apply (see [`profile`]).
    pub(crate) profile: Profile,
}

/// Two words rather than a field at a time: every memo key hashes the
/// flags, and the hasher's per-byte path is slow.
impl Hash for Flags {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let opt = |b: Option<bool>| match b {
            None => 0u64,
            Some(false) => 1,
            Some(true) => 2,
        };
        let bits = (self.kept as u64)
            | u64::from(self.sparse_exponents) << 8
            | u64::from(self.distribute) << 9
            | u64::from(self.exp_is_pow) << 10
            | u64::from(self.evaluate) << 11
            | opt(self.dotprodsimp) << 12
            | u64::from(self.distribute_order) << 14
            | u64::from(self.nonrep) << 15
            | u64::from(self.minpoly_hook) << 16
            | (self.profile as u64) << 17;
        h.write_u64(bits);
        h.write_u64(
            self.dummy_generator
                .map_or(0, |n| (n as u64).wrapping_add(1)),
        );
    }
}

impl Flags {
    const DEFAULT: Flags = Flags {
        kept: KeptPowers::Fail,
        sparse_exponents: false,
        distribute: true,
        exp_is_pow: false,
        evaluate: true,
        dotprodsimp: None,
        distribute_order: true,
        nonrep: false,
        minpoly_hook: false,
        dummy_generator: None,
        profile: Profile::SymPy,
    };
}

thread_local! {
    static FLAGS: std::cell::Cell<Flags> = const { std::cell::Cell::new(Flags::DEFAULT) };
}

/// The thread's flags (captured for a parallel region, see `crate::par`).
pub(crate) fn thread_flags() -> Flags {
    FLAGS.get()
}

/// Replace the thread's flags, returning the old ones.
pub(crate) fn replace_thread_flags(f: Flags) -> Flags {
    FLAGS.replace(f)
}

/// A handle on one field of the thread's [`Flags`], used like the `Cell`
/// it replaces.
pub struct Field<T: 'static>(pub(crate) fn(&mut Flags) -> &mut T);

impl<T: Copy> Field<T> {
    pub fn get(&self) -> T {
        let mut f = FLAGS.get();
        *(self.0)(&mut f)
    }

    pub fn replace(&self, v: T) -> T {
        FLAGS.with(|c| {
            let mut f = c.get();
            let old = std::mem::replace((self.0)(&mut f), v);
            c.set(f);
            old
        })
    }

    pub fn set(&self, v: T) {
        self.replace(v);
    }
}

/// The [`Field`] handle of `Flags::$name`.
macro_rules! field {
    ($name:ident) => {
        crate::build::memo::Field(|f| &mut f.$name)
    };
}
pub(crate) use field;

/// SymPy's `_dotprodsimp_state.state` (the dense matrix engine's).
pub const DOTPRODSIMP: Field<Option<bool>> = field!(dotprodsimp);
/// `MatMul`'s scoped dummy-index generator (the matrix expressions').
pub const DUMMY_GENERATOR: Field<Option<usize>> = field!(dummy_generator);
/// Whether inferred polynomial generators keep exponents of any size (the
/// polynomial tools').
pub const SPARSE_EXPONENTS: Field<bool> = field!(sparse_exponents);
/// Which powers polynomial construction may keep whole (the polynomial
/// tools').
pub const KEPT_POWERS: Field<KeptPowers> = field!(kept);
/// Set while the assumption system computes a minimal polynomial (the
/// polynomial tools').
pub const MINPOLY_HOOK: Field<bool> = field!(minpoly_hook);

/// The settings an expression is built under, besides the expression:
/// the context, the global parameters and every per-thread setting in
/// [`Flags`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Setting {
    ctx: usize,
    flags: Flags,
}

impl Setting {
    pub fn of(c: &Context) -> Setting {
        Setting {
            ctx: std::sync::Arc::as_ptr(&c.0) as usize,
            flags: FLAGS.get(),
        }
    }
}

/// The key part of a construction memo that depends on the context and the
/// construction profile but on no other setting (`func_`'s memo, `cos(p*pi/q)`,
/// `n**(p/q)`, `as_real_imag`, `is_ge`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ContextKey {
    ctx: usize,
    profile: Profile,
}

impl ContextKey {
    #[inline]
    pub(crate) fn of(c: &Context) -> ContextKey {
        ContextKey {
            ctx: std::sync::Arc::as_ptr(&c.0) as usize,
            profile: profile::current(),
        }
    }
}

/// A memo of values by (settings, expression, extra key).
pub type Memo<K, V> = RefCell<HashMap<(Setting, Expr, K), V, crate::hash::MixBuildHasher>>;

/// `f()`, remembered in `memo` under `(settings of c, e, k)` (at most
/// `limit` entries; the memo is emptied when full).
pub fn memoized<K: Hash + Eq, V: Clone>(
    memo: &'static LocalKey<Memo<K, V>>,
    limit: usize,
    c: &Context,
    e: &Expr,
    k: K,
    f: impl FnOnce() -> V,
) -> V {
    memoized_if(memo, limit, c, e, k, f, |_| true)
}

/// [`memoized`], storing only the answers `keep` accepts.
pub fn memoized_if<K: Hash + Eq, V: Clone>(
    memo: &'static LocalKey<Memo<K, V>>,
    limit: usize,
    c: &Context,
    e: &Expr,
    k: K,
    f: impl FnOnce() -> V,
    keep: impl FnOnce(&V) -> bool,
) -> V {
    memoized_if_check(memo, limit, c, e, k, f, keep, None)
}

/// A value-comparable memo that can verify a sample of host-pure hits.
pub fn memoized_checked<K: Hash + Eq, V: Clone + PartialEq>(
    memo: &'static LocalKey<Memo<K, V>>,
    limit: usize,
    c: &Context,
    e: &Expr,
    k: K,
    f: impl FnOnce() -> V,
    keep: impl FnOnce(&V) -> bool,
) -> V {
    memoized_if_check(memo, limit, c, e, k, f, keep, Some(crate::pure::check))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn memoized_if_check<K: Hash + Eq, V: Clone>(
    memo: &'static LocalKey<Memo<K, V>>,
    limit: usize,
    c: &Context,
    e: &Expr,
    k: K,
    f: impl FnOnce() -> V,
    keep: impl FnOnce(&V) -> bool,
    check: Option<fn(&V, &V)>,
) -> V {
    // A user class's hooks may answer differently from call to call; and
    // a hit must not return past the recursion limit (see `can_enter`).
    if crate::pure::verifying() || e.has_impure_opaque() || !crate::recursion::can_enter() {
        return f();
    }
    let Some(stamp) = super::func::eval_stamp() else {
        return f();
    };
    let key = (Setting::of(c), e.clone(), k);
    if let Some(hit) = memo.with(|m| m.borrow().get(&key).cloned()) {
        crate::pure::hit();
        if e.needs_host()
            && let Some(check) = check
            && crate::pure::debug()
        {
            check(&hit, &crate::pure::verify(f));
        }
        return hit;
    }
    let r = f();
    if super::func::eval_stamp() == Some(stamp) && keep(&r) {
        memo.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() >= limit {
                m.clear();
            }
            m.insert(key, r.clone());
        });
    }
    r
}

/// Empty `memo` (for [`super::clear_memos`]).
pub fn clear<K, V>(memo: &'static LocalKey<Memo<K, V>>) {
    // Drop the entries after releasing the borrow (dropping a node can
    // run code that reaches a memo).
    let entries = memo.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(entries);
}

/// Collect's distribution setting, captured in every shared memo key.
pub const DISTRIBUTE_ORDER: Field<bool> = field!(distribute_order);

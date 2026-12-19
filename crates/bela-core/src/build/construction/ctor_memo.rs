//! The constructor memo: SymPy's `@cacheit` on `Pow.__new__` and
//! `Function.__new__`, for the evaluated power and the built-in functions.
//!
//! A result is remembered under the settings it was built in (the context,
//! the global parameters and the per-thread flags: [`Setting`]), the
//! constructor and its arguments, compared one by one (equal arguments are
//! the same arguments: symbols carry their assumptions). As cacheit, an
//! evaluation that raised is not remembered (the stamp of
//! [`eval_stamp`](super::func::eval_stamp) changed), and arguments holding
//! a host object whose methods may answer differently each time
//! (`has_impure_opaque`) are not looked up. `clear_cache()` and a change of
//! a global parameter empty it (`build::clear_memos`).

use super::memo::{Lru, Setting};
use crate::expr::{Context, Expr};
use std::cell::RefCell;

/// The constructor of a memo entry.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Ctor {
    /// The evaluated `Pow(b, e)`.
    Pow,
    /// A built-in function, by its `Func` discriminant.
    Func(u16),
}

impl Ctor {
    fn word(self) -> u64 {
        match self {
            Ctor::Pow => 0,
            Ctor::Func(f) => 1 + u64::from(f),
        }
    }
}

/// Entries kept (least recently used dropped first). SymPy keeps 1000 per
/// cached function; one table serves them all here.
const LIMIT: usize = 4096;

struct Key {
    hash: u64,
    setting: Setting,
    ctor: Ctor,
    args: Box<[Expr]>,
}

/// A borrowed key, to look an entry up without building one.
struct Probe<'a> {
    hash: u64,
    setting: &'a Setting,
    ctor: Ctor,
    args: &'a [Expr],
}

fn hash(setting: &Setting, ctor: Ctor, args: &[Expr]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = crate::hash::MixHasher::default();
    setting.hash(&mut h);
    h.write_u64(ctor.word());
    h.write_usize(args.len());
    for a in args {
        a.hash(&mut h);
    }
    h.finish()
}

impl std::hash::Hash for Probe<'_> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u64(self.hash);
    }
}

impl hashbrown::Equivalent<Key> for Probe<'_> {
    fn equivalent(&self, key: &Key) -> bool {
        self.hash == key.hash
            && self.ctor == key.ctor
            && *self.args == *key.args
            && *self.setting == key.setting
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash
            && self.ctor == other.ctor
            && self.args == other.args
            && self.setting == other.setting
    }
}

impl Eq for Key {}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u64(self.hash);
    }
}

thread_local! {
    static CTOR: RefCell<Lru<Key, Expr, LIMIT>> = RefCell::default();
}

/// `f(args)`, remembered under `(settings of c, ctor, args)`.
pub(super) fn memo(
    c: &Context,
    ctor: Ctor,
    args: Vec<Expr>,
    f: impl FnOnce(Vec<Expr>) -> Expr,
) -> Expr {
    if args.iter().any(Expr::has_impure_opaque) || !crate::recursion::can_enter() {
        return f(args);
    }
    let Some(stamp) = super::func::eval_stamp() else {
        return f(args);
    };
    let setting = Setting::of(c);
    let hash = hash(&setting, ctor, &args);
    let probe = Probe {
        hash,
        setting: &setting,
        ctor,
        args: &args,
    };
    if let Some(hit) = CTOR.with_borrow_mut(|cache| cache.get(&probe)) {
        return hit;
    }
    let kept: Box<[Expr]> = args.as_slice().into();
    let result = f(args);
    #[cfg(test)]
    let result = super::memo::profile::test_rule("ctor", result, || c.symbol("native_ctor"));
    if super::func::eval_stamp() == Some(stamp) {
        let key = Key {
            hash,
            setting,
            ctor,
            args: kept,
        };
        let mut retired = CTOR.with_borrow_mut(|cache| {
            cache.insert_if_absent(key, result.clone());
            cache.take_retired()
        });
        if retired.capacity() != 0 {
            // Dropped outside the borrow (a node's drop can reach a host).
            retired.clear();
            CTOR.with_borrow_mut(|cache| cache.recycle(retired));
        }
    }
    result
}

pub(super) fn clear() {
    let entries = CTOR.with_borrow_mut(std::mem::take);
    drop(entries);
}

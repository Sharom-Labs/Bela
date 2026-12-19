//! Function names a subsystem changes at run time: SymPy renames `adjoint`
//! to `Dagger` once `sympy.physics.quantum.dagger` is imported, and printing
//! and `Basic.compare` follow the name. The state lives here; the subsystem
//! sets it.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::expr::Func;

const SLOTS: usize = 8;

static ALIASES: [OnceLock<(Func, &'static str)>; SLOTS] = [const { OnceLock::new() }; SLOTS];
static ACTIVE: AtomicU8 = AtomicU8::new(0);

/// A registered alias (see [`register_func_alias`]).
#[derive(Clone, Copy, Debug)]
pub struct FuncAlias(usize);

/// Register `name` as a possible name of `f` (inactive until
/// [`set_func_alias`]). Registering the same alias again returns its slot.
pub fn register_func_alias(f: Func, name: &'static str) -> FuncAlias {
    for (i, slot) in ALIASES.iter().enumerate() {
        match slot.get() {
            Some(&(g, n)) if g == f && n == name => return FuncAlias(i),
            Some(_) => continue,
            None => {
                if slot.set((f, name)).is_ok() || slot.get() == Some(&(f, name)) {
                    return FuncAlias(i);
                }
            }
        }
    }
    panic!("too many function aliases");
}

/// Whether `alias` is the function's name.
pub fn set_func_alias(alias: FuncAlias, active: bool) {
    let bit = 1u8 << alias.0;
    if active {
        ACTIVE.fetch_or(bit, Ordering::Relaxed);
    } else {
        ACTIVE.fetch_and(!bit, Ordering::Relaxed);
    }
}

/// The name `f` prints and sorts with.
#[inline]
pub fn func_name(f: Func) -> &'static str {
    let active = ACTIVE.load(Ordering::Relaxed);
    if active != 0 {
        for (i, slot) in ALIASES.iter().enumerate() {
            if active & (1 << i) != 0
                && let Some(&(g, name)) = slot.get()
                && g == f
            {
                return name;
            }
        }
    }
    f.name()
}

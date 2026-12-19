//! SymPy atom hashes used when CPython set iteration breaks sort-key ties.
//! The host supplies only its salted string-hash primitive; tuple mixing and
//! symbolic/numeric hashable contents stay in the engine.

use super::numeric_hash;
use crate::{Expr, Float, Integer, Node, Number};
use num_bigint::BigInt;
use std::sync::OnceLock;

static STRING_HASH: OnceLock<fn(&str) -> u64> = OnceLock::new();

/// Install the host's Python string hash (including its process hash secret).
/// Without a Python host, callers retain the numeric-only ordering path.
pub fn install_string_hash(hasher: fn(&str) -> u64) {
    let _ = STRING_HASH.set(hasher);
}

/// Bound on the remembered string hashes (emptied when full).
const STRING_HASH_LIMIT: usize = 4096;

thread_local! {
    /// The host's string hashes by text: symbol names and assumption
    /// names recur in every set-order tie break, and each host call builds
    /// a fresh Python string. The hash is fixed for the process.
    static STRING_HASHES: std::cell::RefCell<std::collections::HashMap<Box<str>, u64>> =
        Default::default();
    /// Symbol hashes: each one hashes the class, name and every sorted
    /// assumption name again. A symbol's hash is fixed for the process.
    static SYMBOL_HASHES: std::cell::RefCell<std::collections::HashMap<Expr, u64>> =
        Default::default();
}

/// Forget the remembered string and symbol hashes (for `build::clear_memos`).
pub(crate) fn clear_string_hashes() {
    let entries = STRING_HASHES.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(entries);
    let symbols = SYMBOL_HASHES.with(|m| std::mem::take(&mut *m.borrow_mut()));
    drop(symbols);
}

/// Whether the host installed its Python string hash.
pub fn host_string_hash_installed() -> bool {
    STRING_HASH.get().is_some()
}

thread_local! {
    /// Within [`with_fixed_string_hash`] on a host without a Python string
    /// hash: hash strings as CPython does under `PYTHONHASHSEED=0`.
    static FIXED_SEED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether [`with_fixed_string_hash`] is in force on this thread (captured
/// for a parallel region, see `crate::par`).
pub(crate) fn fixed_seed() -> bool {
    FIXED_SEED.with(|c| c.get())
}

/// Set the fixed-seed flag, returning the old one.
pub(crate) fn replace_fixed_seed(on: bool) -> bool {
    FIXED_SEED.with(|c| c.replace(on))
}

/// Run `f` with Python's string hash under `PYTHONHASHSEED=0` (SipHash-1-3
/// with a zero key) when the host installed none (C), so SymPy's
/// hash-ordered results have a fixed, documented order natively. With a
/// Python host its own (seeded) string hash is used, as SymPy's is.
pub fn with_fixed_string_hash<R>(f: impl FnOnce() -> R) -> R {
    if STRING_HASH.get().is_some() || FIXED_SEED.with(|c| c.get()) {
        return f();
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FIXED_SEED.with(|c| c.set(false));
        }
    }
    FIXED_SEED.with(|c| c.set(true));
    let _reset = Reset;
    f()
}

/// CPython's `str.__hash__` with a zero hash secret (`PYTHONHASHSEED=0`):
/// SipHash-1-3 over the PEP 393 representation (1, 2 or 4 bytes a
/// character by the widest one).
pub fn fixed_seed_str_hash(text: &str) -> u64 {
    if text.is_empty() {
        return 0;
    }
    let width = text.chars().map(|c| c as u32).max().map_or(1, |m| {
        if m < 0x100 {
            1
        } else if m < 0x10000 {
            2
        } else {
            4
        }
    });
    let mut bytes = Vec::with_capacity(text.len() * width);
    for c in text.chars() {
        let c = c as u32;
        bytes.extend_from_slice(&c.to_le_bytes()[..width]);
    }
    let h = siphash13(0, 0, &bytes);
    if h == u64::MAX { (-2i64) as u64 } else { h }
}

/// CPython's `bytes.__hash__` with a zero hash secret (`PYTHONHASHSEED=0`).
pub fn fixed_seed_bytes_hash(data: &[u8]) -> u64 {
    if data.is_empty() {
        return 0;
    }
    let h = siphash13(0, 0, data);
    if h == u64::MAX { (-2i64) as u64 } else { h }
}

fn siphash13(k0: u64, k1: u64, data: &[u8]) -> u64 {
    let mut v0 = k0 ^ 0x736f6d6570736575;
    let mut v1 = k1 ^ 0x646f72616e646f6d;
    let mut v2 = k0 ^ 0x6c7967656e657261;
    let mut v3 = k1 ^ 0x7465646279746573;
    let round = |v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64| {
        *v0 = v0.wrapping_add(*v1);
        *v1 = v1.rotate_left(13);
        *v1 ^= *v0;
        *v0 = v0.rotate_left(32);
        *v2 = v2.wrapping_add(*v3);
        *v3 = v3.rotate_left(16);
        *v3 ^= *v2;
        *v0 = v0.wrapping_add(*v3);
        *v3 = v3.rotate_left(21);
        *v3 ^= *v0;
        *v2 = v2.wrapping_add(*v1);
        *v1 = v1.rotate_left(17);
        *v1 ^= *v2;
        *v2 = v2.rotate_left(32);
    };
    let mut chunks = data.chunks_exact(8);
    for c in &mut chunks {
        let m = u64::from_le_bytes(c.try_into().expect("8 bytes"));
        v3 ^= m;
        round(&mut v0, &mut v1, &mut v2, &mut v3);
        v0 ^= m;
    }
    let mut last = (data.len() as u64 & 0xff) << 56;
    for (i, b) in chunks.remainder().iter().enumerate() {
        last |= u64::from(*b) << (8 * i);
    }
    v3 ^= last;
    round(&mut v0, &mut v1, &mut v2, &mut v3);
    v0 ^= last;
    v2 ^= 0xff;
    for _ in 0..3 {
        round(&mut v0, &mut v1, &mut v2, &mut v3);
    }
    v0 ^ v1 ^ v2 ^ v3
}

/// `symbol`'s hash, remembered per symbol (at most [`STRING_HASH_LIMIT`]).
fn symbol(expr: &Expr, s: &crate::expr::Symbol) -> Option<u64> {
    if STRING_HASH.get().is_none() {
        return symbol_uncached(s, string);
    }
    if let Some(hit) = SYMBOL_HASHES.with(|m| m.borrow().get(expr).copied()) {
        return Some(hit);
    }
    let hash = symbol_uncached(s, string)?;
    let retired = SYMBOL_HASHES.with(|m| {
        let mut m = m.borrow_mut();
        let retired = if m.len() >= STRING_HASH_LIMIT {
            std::mem::take(&mut *m)
        } else {
            Default::default()
        };
        m.insert(expr.clone(), hash);
        retired
    });
    drop(retired);
    Some(hash)
}

fn symbol_uncached(s: &crate::expr::Symbol, string: impl Fn(&str) -> Option<u64>) -> Option<u64> {
    let mut hashes = vec![
        string(if s.dummy_index().is_some() {
            "Dummy"
        } else {
            "Symbol"
        })?,
        string(s.name())?,
    ];
    let mut facts: Vec<(&str, bool)> = s
        .assumptions()
        .iter()
        .map(|(fact, value)| (fact.name(), *value))
        .collect();
    facts.extend(
        s.custom_assumptions()
            .iter()
            .map(|(name, value)| (name.as_ref(), *value)),
    );
    facts.sort_by_key(|(name, _)| *name);
    for (name, value) in facts {
        hashes.push(tuple([string(name)?, u64::from(value)]));
    }
    if let Some(index) = s.dummy_index() {
        hashes.push(integer(index.to_big()));
    }
    Some(tuple(hashes))
}

pub fn string(value: &str) -> Option<u64> {
    let Some(hasher) = STRING_HASH.get() else {
        return FIXED_SEED
            .with(|c| c.get())
            .then(|| fixed_seed_str_hash(value));
    };
    if let Some(hit) = STRING_HASHES.with(|m| m.borrow().get(value).copied()) {
        return Some(hit);
    }
    let hash = hasher(value);
    STRING_HASHES.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= STRING_HASH_LIMIT {
            m.clear();
        }
        m.insert(value.into(), hash);
    });
    Some(hash)
}

/// CPython's 64-bit tuple hash (xxHash-inspired, not the older tuple hash).
pub fn tuple(values: impl IntoIterator<Item = u64>) -> u64 {
    const P1: u64 = 11400714785074694791;
    const P2: u64 = 14029467366897019727;
    const P5: u64 = 2870177450012600261;
    let mut acc = P5;
    let mut len = 0u64;
    for value in values {
        acc = acc
            .wrapping_add(value.wrapping_mul(P2))
            .rotate_left(31)
            .wrapping_mul(P1);
        len += 1;
    }
    acc = acc.wrapping_add(len ^ (P5 ^ 3527539));
    if acc == u64::MAX { 1546275796 } else { acc }
}

fn integer(value: BigInt) -> u64 {
    numeric_hash(&Number::Integer(Integer::from_big(value)))
}

/// Hash an atom whose full Python hashable content is known here.
/// Unsupported atoms return None rather than guessing a salted hash.
pub(crate) fn atomic_hash(expr: &Expr, fixed: bool) -> Option<u64> {
    let string = |text: &str| {
        if fixed {
            Some(fixed_seed_str_hash(text))
        } else {
            string(text)
        }
    };
    match expr.node() {
        Node::Number(Number::Integer(_)) => Some(numeric_hash(expr.as_number()?)),
        Node::Number(Number::Rational(r)) => Some(tuple([
            string(crate::order::class_name(expr))?,
            integer(r.numer().to_big()),
            integer(r.denom().to_big()),
        ])),
        Node::Number(Number::Float(f)) => {
            // Float.__hash__ hashes float(self), not the arbitrary-precision
            // mpf, unless converting to a double overflows.
            if let Some(rounded) = Float::new(f.value()) {
                return Some(numeric_hash(&Number::Float(rounded)));
            }
            let m = f.mpf();
            let raw = tuple([
                u64::from(m.sign),
                integer(m.man.clone()),
                integer(m.exp.to_big()),
                integer(m.bc.into()),
            ]);
            Some(tuple([string("Float")?, raw, integer(f.prec().into())]))
        }
        Node::Symbol(s) if !s.is_wild() && !s.is_wild_function() && s.subclass().is_none() => {
            if fixed {
                symbol_uncached(s, string)
            } else {
                symbol(expr, s)
            }
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "atomic_hash/tests.rs"]
mod tests;

//! Generic engine-owned Python objects
//! (`docs/design/general-capabilities.md`, contracts A2–A7).
//!
//! - [`list`] and [`dict`]: containers with one authoritative store at a
//!   time: Native (engine entries) until exported to a runtime, then Hosted
//!   (the runtime's own object, reached by whole operations). No reversal.
//! - [`export`]: atomic publication of a native component (A2.3).
//! - [`key`]: the export-safe key whitelist and native key hashing (A2.4).
//! - [`class`], [`instance`]: native classes and their instances.
//! - [`attr`], [`slot`]: ordinary attribute access versus implicit special
//!   methods (A6.1); [`base`]: explicit base-class and `super()` calls.
//! - [`set`]: `set`/`frozenset` (CPython's table natively; the runtime's
//!   own sets from birth when a runtime exists).
//! - [`compare`], [`repr`]: element equality and guarded text.
//! - [`generator`]: iterator kinds (generator, `list_iterator`, builtin,
//!   runtime) and generator frames a runtime collector can see (A3.4).
//!
//! No lock is held while a host callback, a finalizer or another object's
//! lock runs; displaced values are dropped after unlocking.
pub mod argument;
pub mod attr;
pub mod attrgetter;
pub mod base;
pub mod builtins;
pub mod callable;
pub mod class;
pub mod compare;
pub mod construct;
pub mod copy;
pub mod defaults;
pub mod dict;
pub mod export;
mod extrema;
pub mod generator;
pub mod init;
pub mod instance;
pub mod iter;
pub mod key;
pub mod list;
pub mod memo;
pub mod node_hooks;
pub mod program;
pub mod property;
pub mod record_protocol;
pub mod repr;
pub mod set;
pub mod set_table;
pub mod slot;
pub mod sort;
pub mod state;
pub mod tuple;
pub mod type_attrs;
pub mod value;

use bela_core::Error;

/// Where a container's or instance's state lives (contract A2.1).
pub enum Store<N, H> {
    Native(N),
    Hosted(H),
}

/// Publication bookkeeping shared by every exportable node.
pub mod gate {
    /// `generation` changes with every mutation (publication); `shape` with
    /// every structural change (for iterators, a later step).
    #[derive(Default, Debug)]
    pub struct Gate {
        pub generation: u64,
        pub shape: u64,
        /// Native iterators alive over this node (it is not published while
        /// any is: a runtime iterator cannot resume a native table cursor).
        pub live_iterators: usize,
    }
}

pub fn poisoned<T>(_: T) -> crate::NativeError {
    Error::Runtime("engine object state poisoned".into()).into()
}

/// Python's `KeyError(key)`, retaining the key. The message is for C only
/// (Python shows the key object): the engine's own repr, which never calls
/// runtime code (a runtime object prints as an opaque placeholder).
pub fn key_error(key: &crate::Value) -> crate::NativeError {
    let message = match key {
        crate::Value::Shared(o) => format!("<{} object>", o.kind()),
        key => key.py_repr().unwrap_or_default(),
    };
    crate::NativeError::Key {
        key: key.clone(),
        message,
    }
}

pub fn index_error(message: &str) -> crate::NativeError {
    Error::Index(message.into()).into()
}

/// Python's index normalization for a `len`-sized sequence.
pub fn normalize(index: i64, len: usize) -> Option<usize> {
    let len = len as i64;
    let index = if index < 0 { index + len } else { index };
    (0..len).contains(&index).then_some(index as usize)
}

/// Contract A1 table shared by engine lists, dicts and instances.
pub static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "object",
    repr: Some(|object, c| repr::of(c, &crate::Value::Shared(object.clone()))),
    len: Some(|object, c| slot::len(c, &crate::Value::Shared(object.clone()))),
    // A Basic-backed instance projects to its interned node (immutable);
    // its per-instance state never does.
    to_expr: Some(|object, _| match object.typed::<instance::Instance>() {
        // One lock acquisition picks the Native node or the view.
        Some(state) => match instance::projection(&state)? {
            Ok(node) => Ok(node),
            Err(view) => view.node(),
        },
        None => Ok(None),
    }),
    ..crate::protocols::Protocols::EMPTY
};

// prep-N10: neutral context import, also used by the calculus owner.
pub mod math_argument;

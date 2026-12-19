//! Retained class identities, independent of class names and expression heads.
//!
//! Metadata providers may read a caller runtime's live type metadata. Default
//! mathematical constructors must use `Constructor::Native`; only a caller's
//! own constructor can use `Constructor::Caller`.

use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use crate::{Ctx, Result, Value};

pub type Class = Arc<Identity>;
pub type Keywords = [(String, Value)];
pub type NativeConstructor = fn(&Ctx<'_>, &Class, &[Value], &Keywords) -> Result<Value>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub name: Arc<str>,
    pub module: Arc<str>,
    pub qualname: Arc<str>,
}

/// Runtime metadata and ownership only: never the default mathematical body.
pub trait Metadata: Send + Sync {
    fn info(&self) -> Result<Info>;
    fn bases(&self) -> Result<Vec<Class>>;

    /// An actual retained runtime class, if the class came from an adapter.
    /// Adapters must visit this edge when traversing an owning Python view.
    fn original(&self) -> Option<&Value> {
        None
    }

    /// Resume a retained class's owning runtime for a bound native operation.
    /// This never calls the runtime's default mathematical implementation.
    fn run_bound_operation(&self, _op: &crate::Op, _args: &crate::Args) -> Result<Option<Value>> {
        Ok(None)
    }

    /// Raw type-subtyping metadata, without invoking `__subclasscheck__`.
    fn raw_subtype(&self, _base: &Class) -> Option<Result<bool>> {
        None
    }

    /// A caller-defined metaclass may override `__subclasscheck__`.
    fn subclass_check(&self, _candidate: &Class) -> Option<Result<bool>> {
        None
    }
}

/// Engine-owned metadata for a class declared by a native caller.
pub struct OwnedMetadata {
    pub info: Info,
    pub bases: Vec<Class>,
}
impl Metadata for OwnedMetadata {
    fn info(&self) -> Result<Info> {
        Ok(self.info.clone())
    }
    fn bases(&self) -> Result<Vec<Class>> {
        Ok(self.bases.clone())
    }
}

/// An explicitly caller-provided constructor, whose result need not be Expr.
pub trait CallerConstructor: Send + Sync {
    fn call(&self, context: &Ctx<'_>, args: &[Value], kwargs: &Keywords) -> Result<Value>;
}

pub enum Constructor {
    Native(NativeConstructor),
    Caller(Arc<dyn CallerConstructor>),
    /// The identity can be transported before its mathematical constructor has
    /// been ported. It must not silently run the frontend's default algorithm.
    Unavailable,
}

/// Lifetime identity without a strong edge to a runtime class.
#[derive(Debug)]
pub struct Token(u64);
impl Token {
    pub fn new() -> Arc<Self> {
        Arc::new(Self(NEXT_ID.fetch_add(1, Ordering::Relaxed)))
    }
}

pub struct Identity {
    token: Arc<Token>,
    metadata: Arc<dyn Metadata>,
    constructor: Constructor,
    runtime_hash: OnceLock<i64>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl Identity {
    /// Adapters weak-intern by actual runtime class identity, not by `Info`.
    pub fn new(metadata: Arc<dyn Metadata>, constructor: Constructor) -> Class {
        Self::with_token(Token::new(), metadata, constructor)
    }

    pub fn with_token(
        token: Arc<Token>,
        metadata: Arc<dyn Metadata>,
        constructor: Constructor,
    ) -> Class {
        Arc::new(Self {
            token,
            metadata,
            constructor,
            runtime_hash: OnceLock::new(),
        })
    }

    pub fn token(&self) -> Arc<Token> {
        self.token.clone()
    }

    pub fn id(&self) -> u64 {
        self.token.0
    }

    /// Bind the canonical runtime type's builtin identity hash. This is
    /// lifetime metadata, not a runtime mathematical callback. Binding a view
    /// before constructing native instances keeps both in one hash domain.
    pub fn bind_runtime_hash(&self, hash: i64) {
        let _ = self.runtime_hash.set(hash);
    }

    pub fn native_hash(&self) -> i64 {
        self.runtime_hash
            .get()
            .copied()
            .unwrap_or_else(|| crate::context::hashing::structured(&self.id()))
    }

    pub fn info(&self) -> Result<Info> {
        self.metadata.info()
    }

    pub fn original(&self) -> Option<&Value> {
        self.metadata.original()
    }

    /// Type-layout/MRO membership, not the overridable `issubclass` protocol.
    pub fn raw_subtype(candidate: &Class, base: &Class) -> Result<bool> {
        if let Some(result) = candidate.metadata.raw_subtype(base) {
            return result;
        }
        let mut pending = vec![candidate.clone()];
        let mut seen = HashSet::new();
        while let Some(class) = pending.pop() {
            if Self::same(&class, base) {
                return Ok(true);
            }
            if seen.insert(class.id()) {
                pending.extend(class.bases()?);
            }
        }
        Ok(false)
    }

    pub fn bases(&self) -> Result<Vec<Class>> {
        self.metadata.bases()
    }

    pub fn run_bound_operation(&self, op: &crate::Op, args: &crate::Args) -> Result<Option<Value>> {
        self.metadata.run_bound_operation(op, args)
    }

    /// Class identity is not the overloaded equality of a user metaclass.
    pub fn same(left: &Class, right: &Class) -> bool {
        Arc::ptr_eq(&left.token, &right.token)
    }

    pub fn is_subclass(candidate: &Class, base: &Class) -> Result<bool> {
        if let Some(answer) = base.metadata.subclass_check(candidate) {
            return answer;
        }
        let mut pending = vec![candidate.clone()];
        let mut seen = HashSet::new();
        while let Some(class) = pending.pop() {
            if Self::same(&class, base) {
                return Ok(true);
            }
            if seen.insert(class.id()) {
                pending.extend(class.bases()?);
            }
        }
        Ok(false)
    }

    pub fn construct(
        class: &Class,
        context: &Ctx<'_>,
        args: &[Value],
        kwargs: &Keywords,
    ) -> Result<Value> {
        match &class.constructor {
            Constructor::Native(function) => function(context, class, args, kwargs),
            Constructor::Caller(function) => function.call(context, args, kwargs),
            Constructor::Unavailable => Err(bela_core::Error::NotImplemented(format!(
                "native constructor for {} is not available",
                class.info()?.qualname
            ))
            .into()),
        }
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Debugging must not invoke arbitrary runtime metadata callbacks.
        f.debug_struct("ClassIdentity")
            .field("id", &self.id())
            .finish()
    }
}

#[cfg(test)]
#[path = "class_identity/tests.rs"]
mod tests;

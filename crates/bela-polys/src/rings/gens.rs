//! The generators of polynomial rings: opaque keys compared by identity
//! (`bela-core` provides them for expressions), names (for tests) and
//! fresh ones (SymPy's `Dummy`).

use std::any::Any;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A polynomial generator, compared by identity of the underlying object.
pub trait GenKey: Send + Sync + fmt::Debug + 'static {
    fn eq_key(&self, other: &dyn GenKey) -> bool;
    fn hash_key(&self) -> u64;
    fn as_any(&self) -> &dyn Any;
    /// `str(gen)`, for the domain's name.
    fn name(&self) -> String;
    /// `gen.is_transcendental and gen.is_comparable` (a real transcendental
    /// number such as `E` or `pi`).
    fn is_transcendental_real(&self) -> bool {
        false
    }
}

/// A generator of a polynomial ring.
#[derive(Clone)]
pub struct Gen(pub Arc<dyn GenKey>);

impl PartialEq for Gen {
    fn eq(&self, other: &Gen) -> bool {
        self.0.eq_key(&*other.0)
    }
}

impl Eq for Gen {}

impl Hash for Gen {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash_key().hash(h);
    }
}

impl fmt::Debug for Gen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.name())
    }
}

/// A generator named by a string (for tests).
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct NamedGen(pub String);

impl GenKey for NamedGen {
    fn eq_key(&self, other: &dyn GenKey) -> bool {
        other.as_any().downcast_ref::<NamedGen>() == Some(self)
    }
    fn hash_key(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        let mut h = DefaultHasher::new();
        self.0.hash(&mut h);
        h.finish()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn name(&self) -> String {
        self.0.clone()
    }
}

impl Gen {
    pub fn named(s: &str) -> Gen {
        Gen(Arc::new(NamedGen(s.to_string())))
    }

    /// `Dummy(name)`: a generator no other is equal to.
    pub fn fresh(name: &str) -> Gen {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Gen(Arc::new(FreshGen(id, name.to_string())))
    }
}

/// A generator made by `Gen::fresh`, equal only to itself.
#[derive(Debug)]
struct FreshGen(u64, String);

impl GenKey for FreshGen {
    fn eq_key(&self, other: &dyn GenKey) -> bool {
        other
            .as_any()
            .downcast_ref::<FreshGen>()
            .is_some_and(|o| o.0 == self.0)
    }
    fn hash_key(&self) -> u64 {
        self.0
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn name(&self) -> String {
        self.1.clone()
    }
}

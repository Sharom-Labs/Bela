//! Bounded object-key memoization. Keys retain their source objects; callers
//! choose argument normalization and unhashable-key fallback policy.
//!
//! Hash/equality/truth callbacks and destruction of displaced values run with
//! no cache lock held. Structural generations protect post-computation insertion
//! against reentrant clear/insert and concurrent callers.
use crate::{Ctx, Result, Value};
use std::sync::{Arc, Mutex, OnceLock, Weak};

fn registry() -> &'static Mutex<Vec<Weak<Cache>>> {
    static CACHES: OnceLock<Mutex<Vec<Weak<Cache>>>> = OnceLock::new();
    CACHES.get_or_init(Default::default)
}

/// Register an owned function cache for the public cache-clearing operation.
/// The registry does not keep a function or its retained arguments alive.
pub fn registered(capacity: usize) -> Arc<Cache> {
    registered_with_size(Some(capacity))
}

pub fn registered_with_size(capacity: Option<usize>) -> Arc<Cache> {
    let cache = Arc::new(Cache::with_maxsize(capacity));
    let mut caches = registry().lock().expect("memo registry poisoned");
    caches.retain(|c| c.strong_count() != 0);
    caches.push(Arc::downgrade(&cache));
    cache
}

fn clearers() -> &'static Mutex<Vec<fn()>> {
    static CLEARERS: OnceLock<Mutex<Vec<fn()>>> = OnceLock::new();
    CLEARERS.get_or_init(Default::default)
}

/// Register a source cache with native-only keys. These callbacks are immutable
/// owner metadata; no cache contents or runtime objects enter the registry.
pub fn register_clearer(clear: fn()) {
    let mut clearers = clearers().lock().expect("memo clearer registry poisoned");
    if !clearers
        .iter()
        .any(|prior| std::ptr::fn_addr_eq(*prior, clear))
    {
        clearers.push(clear);
    }
}

pub fn clear_registered() {
    let callbacks = clearers()
        .lock()
        .expect("memo clearer registry poisoned")
        .clone();
    for callback in callbacks {
        callback();
    }
    let caches: Vec<_> = registry()
        .lock()
        .expect("memo registry poisoned")
        .iter()
        .filter_map(Weak::upgrade)
        .collect();
    for cache in caches {
        cache.clear();
    }
}

/// An ordered call key retaining raw positional/keyword presentation and
/// exact runtime types. No argument is projected to a mathematical snapshot.
pub fn typed_key(c: &Ctx<'_>, args: &[Value], kwargs: &[(String, Value)]) -> Result<Value> {
    let argument_types = args
        .iter()
        .map(|v| c.host.class_of(v))
        .collect::<Result<Vec<_>>>()?;
    let keyword_types = kwargs
        .iter()
        .map(|(_, v)| c.host.class_of(v))
        .collect::<Result<Vec<_>>>()?;
    let keywords = kwargs
        .iter()
        .map(|(name, value)| Value::Tuple(vec![Value::str(name), value.clone()]))
        .collect();
    Ok(Value::Tuple(vec![
        Value::Tuple(args.to_vec()),
        Value::Tuple(keywords),
        Value::Tuple(argument_types),
        Value::Tuple(keyword_types),
    ]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub maxsize: Option<usize>,
}
impl Settings {
    pub fn parse(use_cache: &str, size: &str) -> std::result::Result<Self, String> {
        let maxsize = if size.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(size.parse::<usize>().map_err(|_| {
                format!("SYMPY_CACHE_SIZE must be a valid integer or None. Got: {size}")
            })?)
        };
        let enabled = match use_cache.to_lowercase().as_str() {
            "no" => false,
            "yes" | "debug" => true,
            other => return Err(format!("unrecognized value for SYMPY_USE_CACHE: {other}")),
        };
        Ok(Self { enabled, maxsize })
    }

    pub fn environment() -> std::result::Result<Self, String> {
        Self::parse(
            &std::env::var("SYMPY_USE_CACHE").unwrap_or_else(|_| "yes".into()),
            &std::env::var("SYMPY_CACHE_SIZE").unwrap_or_else(|_| "1000".into()),
        )
    }
}

struct Entry {
    id: u128,
    hash: i64,
    key: Value,
    value: Value,
    used: u128,
}
#[derive(Default)]
struct Store {
    entries: Vec<Entry>,
    serial: u128,
    clock: u128,
    generation: u128,
    hits: usize,
    misses: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub hits: usize,
    pub misses: usize,
    pub maxsize: Option<usize>,
    pub currsize: usize,
}

/// The immutable standard-library cache information tuple. Its source fields
/// use the general namedtuple layout, shared by native and runtime views.
pub static INFO_CLASS: super::class::ClassSpec = super::class::ClassSpec {
    key: "functools.CacheInfo",
    name: "CacheInfo",
    module: "functools",
    properties: &[],
    methods: &[],
};
pub static INFO_SHAPE: super::class::Shape = super::class::Shape {
    class: &INFO_CLASS,
    mro: &[],
    layout: super::class::Layout::TupleSubclass {
        typename: "CacheInfo",
        fields: &["hits", "misses", "maxsize", "currsize"],
        dict: false,
    },
};
impl Info {
    pub fn value(self) -> Result<Value> {
        super::tuple::instance(
            &INFO_CLASS,
            &INFO_CLASS.identity(),
            vec![
                Value::int_u64(self.hits as u64),
                Value::int_u64(self.misses as u64),
                self.maxsize
                    .map(|n| Value::int_u64(n as u64))
                    .unwrap_or(Value::None),
                Value::int_u64(self.currsize as u64),
            ],
        )
    }
}

pub struct Cache {
    capacity: Option<usize>,
    store: Mutex<Store>,
}
impl Cache {
    pub fn new(capacity: usize) -> Self {
        Self::with_maxsize(Some(capacity))
    }

    pub fn with_maxsize(capacity: Option<usize>) -> Self {
        Self {
            capacity,
            store: Mutex::new(Store::default()),
        }
    }

    pub fn info(&self) -> Info {
        let state = self.store.lock().expect("memo cache poisoned");
        Info {
            hits: state.hits,
            misses: state.misses,
            maxsize: self.capacity,
            currsize: state.entries.len(),
        }
    }

    pub fn clear(&self) {
        let old = {
            let mut state = self.store.lock().expect("memo cache poisoned");
            state.generation += 1;
            state.hits = 0;
            state.misses = 0;
            std::mem::take(&mut state.entries)
        };
        // Retained runtime objects can execute finalizers when dropped.
        drop(old);
    }

    // IDs are insertion order, independent of the LRU timestamp. An equality
    // callback may clear or mutate the cache; only a still-present ID is a hit.
    fn lookup(
        &self,
        c: &Ctx<'_>,
        key: &Value,
        hash: i64,
        count_hit: bool,
    ) -> Result<(Option<Value>, u128)> {
        let mut after = 0;
        loop {
            let candidate = {
                let state = self.store.lock().expect("memo cache poisoned");
                let next = state
                    .entries
                    .iter()
                    .filter(|e| e.hash == hash && e.id > after)
                    .min_by_key(|e| e.id);
                match next {
                    Some(e) => (e.id, e.key.clone()),
                    None => return Ok((None, state.generation)),
                }
            };
            after = candidate.0;
            let equal = c.host.same_object(&candidate.1, key)
                || c.host
                    .truthy(&c.host.rich_compare("==", &candidate.1, key)?)?;
            if equal {
                let mut state = self.store.lock().expect("memo cache poisoned");
                if let Some(index) = state.entries.iter().position(|e| e.id == candidate.0) {
                    let value = state.entries[index].value.clone();
                    if count_hit {
                        state.clock += 1;
                        let stamp = state.clock;
                        state.entries[index].used = stamp;
                        state.hits += 1;
                    }
                    return Ok((Some(value), state.generation));
                }
            }
        }
    }

    /// A cacheit-style fallback, including the source decorator's retry when
    /// the computation itself raises an unhashable TypeError. Do not classify
    /// errors by formatting them: exception subclasses can override __str__.
    pub fn call_unhashable_fallback(
        &self,
        c: &Ctx<'_>,
        key: Value,
        mut compute: impl FnMut() -> Result<Value>,
    ) -> Result<Value> {
        match self.call(c, key, &mut compute) {
            Err(error) => {
                if c.host.is_type_error(&error)
                    && c.host
                        .exception_first_string_arg(&error)?
                        .is_some_and(|s| s.starts_with("unhashable type:"))
                {
                    compute()
                } else {
                    Err(error)
                }
            }
            result => result,
        }
    }

    /// Hash the caller's key exactly once, then look up or compute its result.
    /// Failures are not cached, nor results that something cut short (an
    /// interrupt, a deadline or a work budget: `eval_stamp`). A
    /// recursive/concurrent insertion of the same key wins the cache slot,
    /// but this invocation returns its own computed value.
    pub fn call(
        &self,
        c: &Ctx<'_>,
        key: Value,
        compute: impl FnOnce() -> Result<Value>,
    ) -> Result<Value> {
        if self.capacity == Some(0) {
            self.store.lock().expect("memo cache poisoned").misses += 1;
            return compute();
        }
        let hash = c.host.hash_value(&key)?;
        if let (Some(value), _) = self.lookup(c, &key, hash, true)? {
            return Ok(value);
        }
        self.store.lock().expect("memo cache poisoned").misses += 1;
        let stamp = bela_core::build::func::eval_stamp();
        let value = compute()?;
        if stamp.is_none() || bela_core::build::func::eval_stamp() != stamp {
            return Ok(value);
        }
        loop {
            let (existing, generation) = self.lookup(c, &key, hash, false)?;
            if existing.is_some() {
                return Ok(value);
            }
            let evicted = {
                let mut state = self.store.lock().expect("memo cache poisoned");
                if state.generation != generation {
                    continue;
                }
                let evicted = if self
                    .capacity
                    .is_some_and(|size| state.entries.len() == size)
                {
                    let oldest = state
                        .entries
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, e)| e.used)
                        .unwrap()
                        .0;
                    Some(state.entries.swap_remove(oldest))
                } else {
                    None
                };
                state.serial += 1;
                state.clock += 1;
                let id = state.serial;
                let used = state.clock;
                state.entries.push(Entry {
                    id,
                    hash,
                    key,
                    value: value.clone(),
                    used,
                });
                state.generation += 1;
                evicted
            };
            drop(evicted);
            return Ok(value);
        }
    }
}

#[cfg(test)]
#[path = "memo/tests.rs"]
mod tests;

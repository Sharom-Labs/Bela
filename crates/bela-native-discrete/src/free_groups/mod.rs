//! Native free groups and their tuple-subclass words.
//!
//! The symbols are values, not just expressions: the reference accepts a
//! free-group word as a generator name, and `symbols(["x,y"])` produces a
//! tuple-valued name. A hosted group also retains the original symbols
//! tuple, so constructing a group need not replace a caller's tuple.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use bela_core::Error;

use crate::error::{NativeError, Result};
use crate::value::Value;

/// The raw array form of a generator, shared by both runtime factories.
pub fn generator_array(symbol: Value) -> Vec<Value> {
    vec![Value::Tuple(vec![symbol, Value::int(1)])]
}

/// The immutable mathematical data of a free group. Python's wrapper owns
/// its dynamic element class and mutable runtime attributes separately.
#[derive(Clone, Debug)]
pub struct FreeGroupValue {
    /// The tuple returned by the host's `tuple(parsed_symbols)`.
    pub symbols: Value,
    /// Its items, in generator order (duplicates are significant).
    pub symbol_items: Vec<Value>,
    /// `hash((cls.__name__, symbols, rank))` in the caller's runtime.
    pub hash: i64,
}

/// The reference cache key from the runtime hashes of its parts.
pub fn cache_key(class_name_hash: i64, symbol_hashes: &[i64]) -> i64 {
    use bela_core::python_hash::tuple_hash_values;
    tuple_hash_values([
        class_name_hash,
        tuple_hash_values(symbol_hashes.iter().copied()),
        symbol_hashes.len() as i64,
    ])
}

impl FreeGroupValue {
    /// Prepared data for a canonical empty-alphabet constructor.
    pub fn empty(hash: i64) -> Arc<Self> {
        Arc::new(Self {
            symbols: Value::Tuple(vec![]),
            symbol_items: vec![],
            hash,
        })
    }

    /// Prepared data for the canonical one-Symbol constructor shortcut.
    pub fn single_symbol(symbol: Value, hash: i64) -> Arc<Self> {
        Arc::new(Self {
            symbols: Value::Tuple(vec![symbol.clone()]),
            symbol_items: vec![symbol],
            hash,
        })
    }

    pub fn rank(&self) -> usize {
        self.symbol_items.len()
    }

    /// The generator words, without reducing or deduplicating names.
    pub fn generators(self: &Arc<Self>) -> Vec<Value> {
        self.symbol_items
            .iter()
            .enumerate()
            .map(|(index, symbol)| {
                WORD.value(Arc::new(FreeWordValue {
                    group: self.clone(),
                    generator_index: Some(index),
                    array_form: generator_array(symbol.clone()),
                }))
            })
            .collect()
    }

    /// Serialization of the reference's reverse-built symbol index.
    /// The host dictionary applies its own hashing/equality and therefore
    /// retains the first index of a repeated symbol.
    pub fn index_items(&self) -> Value {
        Value::Dict(
            self.symbol_items
                .iter()
                .enumerate()
                .rev()
                .map(|(i, symbol)| (symbol.clone(), Value::int(i as i64)))
                .collect(),
        )
    }

    /// Runtime fields affected by the reference's symbol-name aliases.
    pub fn alias_index(&self, name: &str) -> Option<usize> {
        self.symbol_items.iter().rposition(|value| {
            matches!(value, Value::Expr(e)
                if matches!(e.node(), bela_core::Node::Symbol(s) if s.name() == name)
                    && bela_printing::mro::mro(e).contains(&"Symbol"))
        })
    }

    pub fn runtime_generators(self: &Arc<Self>) -> Value {
        match self.alias_index("generators") {
            Some(index) => self.generators().remove(index),
            None => Value::Tuple(self.generators()),
        }
    }

    pub fn runtime_length(&self) -> Result<usize> {
        if self.alias_index("_rank").is_some() {
            return Err(NativeError::Core(Error::Type(
                "'FreeGroupElement' object cannot be interpreted as an integer".into(),
            )));
        }
        Ok(self.rank())
    }

    fn validate_aliases(&self) -> Result<()> {
        let mut dtype_shadowed = false;
        let mut rank_shadowed = false;
        for value in &self.symbol_items {
            let Value::Expr(e) = value else { continue };
            let bela_core::Node::Symbol(symbol) = e.node() else {
                continue;
            };
            if !bela_printing::mro::mro(e).contains(&"Symbol") {
                continue;
            }
            let name = symbol.name();
            let error = match name {
                "identity" if dtype_shadowed => {
                    Error::Type("'FreeGroupElement' object is not callable".into())
                }
                "elements" | "is_abelian" if dtype_shadowed && rank_shadowed => Error::Type(
                    "isinstance() arg 2 must be a type, a tuple of types, or a union".into(),
                ),
                "elements" => Error::InvalidArgument(
                    "Group contains infinitely many elements, hence cannot be represented".into(),
                ),
                "rank" | "identity" | "is_abelian" => Error::Attribute(format!(
                    "property '{name}' of 'FreeGroup' object has no setter"
                )),
                "__dict__" => Error::Type(
                    "__dict__ must be set to a dictionary, not a 'FreeGroupElement'".into(),
                ),
                "__class__" => Error::Type(
                    "__class__ must be set to a class, not 'FreeGroupElement' object".into(),
                ),
                "__weakref__" => {
                    let owner = if bela_core::cpython::minor() >= 15 {
                        "object"
                    } else {
                        "FreeGroup"
                    };
                    Error::Attribute(format!(
                        "attribute '__weakref__' of '{owner}' objects is not writable"
                    ))
                }
                _ => {
                    dtype_shadowed |= name == "dtype";
                    rank_shadowed |= name == "_rank";
                    continue;
                }
            };
            return Err(NativeError::Core(error));
        }
        Ok(())
    }

    pub fn py_repr(self: &Arc<Self>) -> Result<String> {
        if self.alias_index("_rank").is_some() {
            return Err(NativeError::Core(Error::Type(
                "only FreeGroup elements of same FreeGroup can be compared".into(),
            )));
        }
        if self.rank() > 30 {
            return Ok(format!("<free group with {} generators>", self.rank()));
        }
        Ok(format!(
            "<free group on the generators {}>",
            self.runtime_generators().py_repr()?
        ))
    }
}

/// A word retains its raw tuple contents. The Python tuple constructor
/// does not validate syllables; word algorithms, not transport, validate
/// them when needed. In particular, transporting a word must not reduce it.
#[derive(Clone, Debug)]
pub struct FreeWordValue {
    pub group: Arc<FreeGroupValue>,
    /// A reference to the parent's generator slot, rather than a copied word.
    pub generator_index: Option<usize>,
    pub array_form: Vec<Value>,
}

impl FreeWordValue {
    pub fn py_repr(&self) -> Result<String> {
        if self.array_form.is_empty() {
            return Ok("<identity>".into());
        }
        let mut parts = Vec::with_capacity(self.array_form.len());
        for syllable in &self.array_form {
            let (Value::Tuple(pair) | Value::List(pair)) = syllable else {
                return Err(NativeError::Core(Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    syllable.builtin_type_name().unwrap_or("object")
                ))));
            };
            if pair.len() != 2 {
                let message = if pair.len() < 2 {
                    format!(
                        "not enough values to unpack (expected 2, got {})",
                        pair.len()
                    )
                } else {
                    "too many values to unpack (expected 2)".into()
                };
                return Err(NativeError::Core(Error::InvalidArgument(message)));
            }
            let name = pair[0].py_str()?;
            let one = match &pair[1] {
                Value::Int(i) => i.to_i64() == Some(1),
                Value::Bool(b) => *b,
                Value::Float(f) => *f == 1.0,
                Value::Expr(e) => matches!(
                    e.as_number(),
                    Some(bela_core::Number::Integer(i)) if i.to_i64() == Some(1)
                ),
                _ => false,
            };
            parts.push(if one {
                name
            } else {
                format!("{name}**{}", pair[1].py_str()?)
            });
        }
        Ok(parts.join("*"))
    }
}

/// The groups kept under one hash: more than one only when different
/// groups' hashes collide.
const SAME_HASH: usize = 8;

/// Whether two groups have the same generator symbols, and the
/// expressions among them come from the same store: a group is never
/// handed to a caller on other symbols (a hash collision) or in another
/// store.
fn same_group(a: &FreeGroupValue, b: &FreeGroupValue) -> bool {
    fn same_store(x: &Value, y: &Value) -> bool {
        match (x, y) {
            (Value::Expr(x), Value::Expr(y)) => x.same_context(y),
            (Value::Tuple(xs), Value::Tuple(ys)) | (Value::List(xs), Value::List(ys)) => {
                xs.iter().zip(ys).all(|(x, y)| same_store(x, y))
            }
            _ => true,
        }
    }
    a.symbol_items.len() == b.symbol_items.len()
        && a.symbol_items
            .iter()
            .zip(&b.symbol_items)
            .all(|(x, y)| crate::object::key::equal(x, y) && same_store(x, y))
}

/// The native runtime's group cache. Python supplies its own runtime
/// cache through Host: clearing or replacing that dictionary must remain
/// observable rather than being hidden behind this independent cache.
pub fn intern(group: Arc<FreeGroupValue>) -> Result<Value> {
    type Cache = HashMap<i64, Vec<Arc<FreeGroupValue>>>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let find = |cache: &Cache| {
        cache
            .get(&group.hash)
            .and_then(|kept| kept.iter().find(|kept| same_group(kept, &group)).cloned())
    };
    if let Some(cached) = find(&cache.lock().expect("free-group cache lock")) {
        return Ok(GROUP.value(cached));
    }
    group.validate_aliases()?;
    let result = {
        let mut cache = cache.lock().expect("free-group cache lock");
        match find(&cache) {
            Some(cached) => cached,
            None => {
                let kept = cache.entry(group.hash).or_default();
                if kept.len() < SAME_HASH {
                    kept.push(group.clone());
                }
                group
            }
        }
    };
    // Drop a redundant candidate only after releasing the cache lock:
    // hosted symbol values may run runtime destructors when dropped.
    Ok(GROUP.value(result))
}

pub use bela_native_base::value_hash::hash_value;

/// The index-sized letter count used by the native runtime's truth test.
/// Raw words are not reduced: zero syllables, wide integers and invalid
/// exponents must behave as `len(word)`, not as tuple nonemptiness.
pub fn native_word_length(word: &FreeWordValue) -> Result<usize> {
    use crate::{Host, NativeHost};
    use bela_core::{Context, Func, Integer, Number};
    use num_traits::{Signed, ToPrimitive};
    let core = Context::global();
    let mut total = Value::int(0);
    for syllable in &word.array_form {
        let pair = match syllable {
            Value::Tuple(items) | Value::List(items) => items.clone(),
            Value::Expr(e)
                if matches!(
                    e.node(),
                    bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                ) =>
            {
                e.args().iter().cloned().map(Value::Expr).collect()
            }
            Value::Str(s) => s.chars().map(|c| Value::str(&c.to_string())).collect(),
            _ => {
                return Err(NativeError::Core(Error::Type(format!(
                    "cannot unpack non-iterable {} object",
                    NativeHost.type_name(syllable)
                ))));
            }
        };
        if pair.len() != 2 {
            return Err(NativeError::Core(Error::InvalidArgument(
                if pair.len() < 2 {
                    format!(
                        "not enough values to unpack (expected 2, got {})",
                        pair.len()
                    )
                } else {
                    "too many values to unpack (expected 2)".into()
                },
            )));
        }
        let absolute = match &pair[1] {
            Value::Int(i) => Value::Int(Integer::from_big(i.to_big().abs())),
            Value::Bool(b) => Value::int(i64::from(*b)),
            Value::Float(f) => Value::Float(f.abs()),
            Value::Expr(e) if bela_printing::mro::mro(e).contains(&"Expr") => {
                Value::Expr(core.func(Func::Abs, std::slice::from_ref(e))?)
            }
            other => {
                return Err(NativeError::Core(Error::Type(format!(
                    "bad operand type for abs(): '{}'",
                    NativeHost.type_name(other)
                ))));
            }
        };
        total = match (&total, &absolute) {
            (Value::Int(a), Value::Int(b)) => {
                Value::Int(Integer::from_big(a.to_big() + b.to_big()))
            }
            (Value::Int(i), Value::Float(f)) | (Value::Float(f), Value::Int(i)) => {
                let n = i
                    .to_big()
                    .to_f64()
                    .filter(|n| n.is_finite())
                    .ok_or_else(|| {
                        NativeError::Core(Error::Overflow(
                            "int too large to convert to float".into(),
                        ))
                    })?;
                Value::Float(n + f)
            }
            (Value::Float(a), Value::Float(b)) => Value::Float(a + b),
            _ => NativeHost.add(core, vec![total, absolute])?,
        };
    }
    let integer = match &total {
        Value::Int(i) => Some(i),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Some(i),
            _ => None,
        },
        _ => None,
    };
    let Some(integer) = integer else {
        return Err(NativeError::Core(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            NativeHost.type_name(&total)
        ))));
    };
    integer
        .to_big()
        .to_usize()
        .filter(|n| *n <= isize::MAX as usize)
        .ok_or_else(|| {
            NativeError::Core(Error::Overflow(
                "cannot fit 'int' into an index-sized integer".into(),
            ))
        })
}

pub mod payloads;
pub use payloads::{GROUP, GROUP_FACTORY, WORD, WORD_TEST};

#[cfg(test)]
mod tests;

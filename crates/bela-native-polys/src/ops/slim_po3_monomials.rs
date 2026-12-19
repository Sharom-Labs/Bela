//! Lexical monomial functions stored by source ring constructors.
//! The captured arity is constructor state, not the ring's mutable ngens.
use crate::object::callable::{self, Function};
use crate::op::{Ty, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
use num_traits::ToPrimitive;
use bela_core::{Error, Integer};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Mul,
    Pow,
    MulPow,
    LDiv,
    Div,
    Lcm,
    Gcd,
}

pub fn unpack(c: &Ctx<'_>, value: &Value, n: usize) -> Result<Vec<Value>> {
    if let Some(items) = c.host.exact_unpack_items(value)? {
        if items.len() != n {
            return Err(Error::Unpack {
                expected: n,
                got: items.len(),
            }
            .into());
        }
        return Ok(items);
    }
    let iterator = c.host.unpack_iterator(value)?;
    let mut result = Vec::with_capacity(n);
    for got in 0..n {
        result.push(
            crate::ops::polys::sparse_element_general14::next(c, &iterator)?
                .ok_or_else(|| Error::Unpack { expected: n, got })?,
        );
    }
    if crate::ops::polys::sparse_element_general14::next(c, &iterator)?.is_some() {
        return Err(Error::Unpack {
            expected: n,
            got: n + 1,
        }
        .into());
    }
    Ok(result)
}

fn run(c: &Ctx<'_>, a: &Args, kind: Kind) -> Result<Value> {
    // These slots have no defaults. Borrow their values so a per-term
    // operation does not copy the exponent or retain another host reference.
    let arg = |i| a.given(i).expect("required monomial argument");
    let captures = c.host.tuple_items(arg(0))?;
    let arity = captures
        .first()
        .ok_or_else(|| Error::Type("missing captured monomial arity".into()))?;
    let n = match c.host.index_integer(arity)? {
        Integer::Small(n) => usize::try_from(n).ok(),
        Integer::Big(n) => n.to_usize(),
    }
    .ok_or_else(|| Error::InvalidArgument("invalid monomial arity".into()))?;
    // The source's zero-variable lambdas do not inspect their arguments.
    if n == 0 {
        return Ok(Value::Tuple(vec![]));
    }
    let left = unpack(c, arg(1), n)?;
    let right = if matches!(kind, Kind::Pow) {
        vec![]
    } else {
        unpack(c, arg(2), n)?
    };
    let mut result = Vec::with_capacity(n);
    for i in 0..n {
        let x = &left[i];
        let value = match kind {
            Kind::Mul => crate::raw_ops::binary(c, Arith::Add, x, &right[i])?,
            Kind::Pow => crate::raw_ops::binary(c, Arith::Mul, x, arg(2))?,
            Kind::MulPow => {
                let product = crate::raw_ops::binary(c, Arith::Mul, &right[i], arg(3))?;
                crate::raw_ops::binary(c, Arith::Add, x, &product)?
            }
            Kind::LDiv | Kind::Div => {
                let difference = crate::raw_ops::binary(c, Arith::Sub, x, &right[i])?;
                if matches!(kind, Kind::Div) && c.host.compare("<", &difference, &Value::int(0))? {
                    return Ok(Value::None);
                }
                difference
            }
            Kind::Lcm => {
                if c.host.compare(">=", x, &right[i])? {
                    x.clone()
                } else {
                    right[i].clone()
                }
            }
            Kind::Gcd => {
                if c.host.compare("<=", x, &right[i])? {
                    x.clone()
                } else {
                    right[i].clone()
                }
            }
        };
        result.push(value);
    }
    Ok(Value::Tuple(result))
}
macro_rules! binary {
    ($id:ident, $name:literal, $kind:ident) => {
        pub static $id: Op = Op::function(
            concat!("_slim_po3_", $name),
            concat!("sympy_bela._runtime.po3.", $name),
            &[pos("env", Ty::Any), pos("A", Ty::Any), pos("B", Ty::Any)],
            Ty::Any,
            |c, a| run(c, a, Kind::$kind),
        )
        .borrow_objects();
    };
}
binary!(MUL, "monomial_mul", Mul);
binary!(LDIV, "monomial_ldiv", LDiv);
binary!(DIV, "monomial_div", Div);
binary!(LCM, "monomial_lcm", Lcm);
binary!(GCD, "monomial_gcd", Gcd);
pub static POW: Op = Op::function(
    "_slim_po3_monomial_pow",
    "sympy_bela._runtime.po3.monomial_pow",
    &[pos("env", Ty::Any), pos("A", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    |c, a| run(c, a, Kind::Pow),
)
.borrow_objects();
pub static MULPOW: Op = Op::function(
    "_slim_po3_monomial_mulpow",
    "sympy_bela._runtime.po3.monomial_mulpow",
    &[
        pos("env", Ty::Any),
        pos("A", Ty::Any),
        pos("B", Ty::Any),
        pos("k", Ty::Any),
    ],
    Ty::Any,
    |c, a| run(c, a, Kind::MulPow),
)
.borrow_objects();

// Integer-only owner metadata keys. The randomized fast hasher avoids
// repeatedly streaming session identities through SipHash on warm hits.
use hashbrown::HashMap;
use std::sync::{Mutex, OnceLock};
/// Source MonomialOps instance identity, retained by a constructor across
/// reentrant cache clearing. Arity alone is not the method-cache key.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Session {
    n: usize,
    identity: u128,
}
struct Functions {
    settings: crate::object::memo::Settings,
    clock: u128,
    next_identity: u128,
    sessions: HashMap<usize, (u128, Session)>,
    entries: HashMap<(Session, Kind), (u128, Value)>,
}
static CACHE: OnceLock<std::result::Result<Mutex<Functions>, String>> = OnceLock::new();

fn clear_functions() {
    let Some(Ok(cache)) = CACHE.get() else { return };
    let retired = {
        let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.clock = 0;
        cache.sessions.clear();
        std::mem::take(&mut cache.entries)
    };
    // Function metadata can own arbitrary caller objects with finalizers.
    drop(retired);
}

fn cache() -> Result<&'static Mutex<Functions>> {
    CACHE
        .get_or_init(|| {
            let settings = crate::object::memo::Settings::environment()?;
            crate::object::memo::register_clearer(clear_functions);
            Ok(Mutex::new(Functions {
                settings,
                clock: 0,
                next_identity: 0,
                sessions: HashMap::new(),
                entries: HashMap::new(),
            }))
        })
        .as_ref()
        .map_err(|message| Error::Runtime(message.clone()).into())
}

pub fn session(n: usize) -> Result<Session> {
    let mut cache = cache()?.lock().unwrap_or_else(|e| e.into_inner());
    cache.clock += 1;
    let clock = cache.clock;
    if let Some((used, session)) = cache.sessions.get_mut(&n) {
        *used = clock;
        return Ok(*session);
    }
    cache.next_identity += 1;
    let session = Session {
        n,
        identity: cache.next_identity,
    };
    if cache.settings.enabled && cache.settings.maxsize != Some(0) {
        if let Some(capacity) = cache.settings.maxsize
            && cache.sessions.len() >= capacity
        {
            let oldest = cache
                .sessions
                .iter()
                .min_by_key(|(_, (used, _))| *used)
                .map(|(key, _)| *key);
            if let Some(key) = oldest {
                cache.sessions.remove(&key);
            }
        }
        cache.sessions.insert(n, (clock, session));
    }
    Ok(session)
}

pub fn function(session: Session, kind: Kind) -> Result<Value> {
    // Each source method-cache has its own LRU bound and retains the identity
    // of the helper instance, even after its constructor cache was cleared.
    let cache = cache()?;
    let (value, retired) = {
        let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
        if !cache.settings.enabled || cache.settings.maxsize == Some(0) {
            return Ok(make_function(session.n, kind));
        }
        cache.clock += 1;
        let clock = cache.clock;
        if let Some((used, value)) = cache.entries.get_mut(&(session, kind)) {
            *used = clock;
            return Ok(value.clone());
        }
        let value = make_function(session.n, kind);
        let retired = if let Some(capacity) = cache.settings.maxsize
            && cache
                .entries
                .keys()
                .filter(|(_, operation)| *operation == kind)
                .count()
                >= capacity
        {
            let oldest = cache
                .entries
                .iter()
                .filter(|((_, operation), _)| *operation == kind)
                .min_by_key(|(_, (used, _))| *used)
                .map(|(key, _)| *key);
            oldest.and_then(|key| cache.entries.remove(&key))
        } else {
            None
        };
        cache
            .entries
            .insert((session, kind), (clock, value.clone()));
        (value, retired)
    };
    drop(retired);
    Ok(value)
}

fn make_function(n: usize, kind: Kind) -> Value {
    let (op, name): (&'static Op, &'static str) = match kind {
        Kind::Mul => (&MUL, "monomial_mul"),
        Kind::Pow => (&POW, "monomial_pow"),
        Kind::MulPow => (&MULPOW, "monomial_mulpow"),
        Kind::LDiv => (&LDIV, "monomial_ldiv"),
        Kind::Div => (&DIV, "monomial_div"),
        Kind::Lcm => (&LCM, "monomial_lcm"),
        Kind::Gcd => (&GCD, "monomial_gcd"),
    };
    callable::cached_function(Function {
        op,
        captures: Value::Tuple(vec![Value::int(n as i64)]),
        capture_names: &["ngens"],
        defaults: vec![],
        name,
        qualname: name,
        module: "sympy.polys.rings",
    })
}
pub fn zero_function(mulpow: bool) -> Value {
    callable::function(Function {
        op: if mulpow { &ZERO3 } else { &ZERO2 },
        captures: Value::Tuple(vec![]),
        capture_names: &[],
        defaults: vec![],
        name: "<lambda>",
        qualname: "PolyRing.__new__.<locals>.<lambda>",
        module: "sympy.polys.rings",
    })
}
static ZERO2: Op = Op::function(
    "_slim_po3_zero_monomial2",
    "sympy_bela._runtime.po3.zero_monomial2",
    &[
        pos("captures", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
    ],
    Ty::Any,
    |_, _| Ok(Value::Tuple(vec![])),
)
.borrow_objects();
static ZERO3: Op = Op::function(
    "_slim_po3_zero_monomial3",
    "sympy_bela._runtime.po3.zero_monomial3",
    &[
        pos("captures", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("c", Ty::Any),
    ],
    Ty::Any,
    |_, _| Ok(Value::Tuple(vec![])),
)
.borrow_objects();
crate::register_ops! { MUL, POW, MULPOW, LDIV, DIV, LCM, GCD, ZERO2, ZERO3 }

/// Source constructor state. Keep the zero-variable unit alive through the
/// complete constructor, and resolve each cached method only just before its
/// corresponding setter: setters/finalizers may clear the source caches.
pub struct ConstructorFields {
    session: Option<Session>,
    unit: Option<Value>,
    index: usize,
}
const CONSTRUCTOR_FIELDS: &[(&str, Kind); 7] = &[
    ("monomial_mul", Kind::Mul),
    ("monomial_pow", Kind::Pow),
    ("monomial_mulpow", Kind::MulPow),
    ("monomial_ldiv", Kind::LDiv),
    ("monomial_div", Kind::Div),
    ("monomial_lcm", Kind::Lcm),
    ("monomial_gcd", Kind::Gcd),
];
pub fn constructor_fields(n: usize) -> Result<ConstructorFields> {
    Ok(ConstructorFields {
        session: if n == 0 { None } else { Some(session(n)?) },
        unit: (n == 0).then(|| zero_function(false)),
        index: 0,
    })
}
impl Iterator for ConstructorFields {
    type Item = Result<(&'static str, Value)>;
    fn next(&mut self) -> Option<Self::Item> {
        let &(name, kind) = CONSTRUCTOR_FIELDS.get(self.index)?;
        self.index += 1;
        let value = if !matches!(kind, Kind::MulPow)
            && let Some(unit) = &self.unit
        {
            Ok(unit.clone())
        } else if let Some(session) = self.session {
            function(session, kind)
        } else {
            Ok(zero_function(true))
        };
        Some(value.map(|value| (name, value)))
    }
}

/// All warm method-cache hits for a callback-free constructor region. Missing
/// entries/projections leave LRU clocks untouched; projection must not run code.
pub fn warm_constructor_fields<T>(n: usize, mut projection: impl FnMut(&Value) -> Option<T>) -> Result<Option<Vec<(&'static str, T)>>> {
    if n == 0 { return Ok(None) }
    // A configuration error belongs at the ordinary method-cache source
    // point, after the header/core writes; it is not an eligibility error.
    let Ok(cache) = cache() else { return Ok(None) };
    let mut cache = cache.lock().unwrap_or_else(|e| e.into_inner());
    if !cache.settings.enabled || cache.settings.maxsize == Some(0) { return Ok(None) }
    let Some((_, session)) = cache.sessions.get(&n) else { return Ok(None) };
    let session = *session;
    let keys = CONSTRUCTOR_FIELDS.map(|(_, kind)| (session, kind));
    let Functions { clock, sessions, entries, .. } = &mut *cache;
    // Borrow all distinct method entries once. Do not hash the same seven
    // session/operation keys again merely to advance their LRU stamps.
    let entries = entries.get_disjoint_mut(keys.each_ref());
    let mut fields = Vec::with_capacity(CONSTRUCTOR_FIELDS.len());
    for (index, entry) in entries.iter().enumerate() {
        let Some(entry) = entry.as_ref() else { return Ok(None) };
        let Some(value) = projection(&entry.1) else { return Ok(None) };
        fields.push((CONSTRUCTOR_FIELDS[index].0, value));
    }
    *clock += 1;
    sessions.get_mut(&n).expect("checked session").0 = *clock;
    for entry in entries {
        *clock += 1;
        entry.expect("checked method").0 = *clock;
    }
    Ok(Some(fields))
}

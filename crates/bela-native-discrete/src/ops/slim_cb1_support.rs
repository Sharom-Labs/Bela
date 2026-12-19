//! CB1 value transport and strict integer extraction for the legacy views.
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use crate::{Ctx, Result, Value};
use crate::ops::combinatorics::support::type_error;
use bela_combinatorics::free_groups::Word;
use bela_core::Error;

/// A Source callback is captured once per operation, before user decoding.
/// A hostless C caller uses its configured native random stream instead.
pub struct Random<'a, 'h> { c: &'a Ctx<'h>, callback: Option<Value>, error: Option<crate::NativeError> }
impl<'a, 'h> Random<'a, 'h> {
    pub fn module(c: &'a Ctx<'h>, module: &str) -> Result<Self> {
        let callback = if c.host.exports_containers() { Some(c.host.module_value(module, "randrange", Value::None)?) } else { None };
        Ok(Self { c, callback, error: None })
    }
    pub fn global(c: &'a Ctx<'h>) -> Result<Self> { Self::module(c, "sympy_bela._random") }
    pub fn fail(&mut self, error: bela_combinatorics::Error) -> crate::NativeError {
        self.error.take().unwrap_or_else(|| crate::rewriting::error(error))
    }
}
impl bela_combinatorics::Rand for Random<'_, '_> {
    fn randrange(&mut self, n: &BigInt) -> bela_combinatorics::Result<BigInt> {
        let result = match &self.callback {
            Some(callback) => self.c.call_value(callback, vec![Value::Int(bela_core::Integer::from_big(n.clone()))]).and_then(|v| bigint(self.c, &v)),
            None => self.c.host.randrange(n),
        };
        result.map_err(|e| { self.error.get_or_insert(e); bela_combinatorics::Error::value("random callback failed") })
    }
}

pub fn map_iter<T>(c: &Ctx<'_>, value: &Value, mut f: impl FnMut(Value) -> Result<T>) -> Result<Vec<T>> {
    let iterator = crate::object::iter::of(c, value)?;
    let mut result = Vec::new();
    loop {
        let next = match &iterator {
            Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)()?,
            _ => c.host.next_object(&iterator)?,
        };
        let Some(value) = next else { return Ok(result); };
        result.push(f(value)?);
    }
}
pub fn arg(args: &[Value], i: usize) -> Result<&Value> {
    args.get(i).ok_or_else(|| Error::Index("tuple index out of range".into()).into())
}
pub fn bigint(c: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    Ok(c.host.index_integer(v)?.to_big())
}
pub fn i64_(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    bigint(c, v)?.to_i64().ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
pub fn usize_(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    let n = bigint(c, v)?;
    if n < BigInt::from(0) { return Err(Error::Overflow("can't convert negative int to unsigned".into()).into()); }
    n.to_usize().ok_or_else(|| Error::Overflow("int too big to convert".into()).into())
}
pub fn is_none(c: &Ctx<'_>, value: &Value) -> bool {
    matches!(value, Value::None) || c.host.same_object(value, &Value::None)
}
pub fn bool_(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if let Some(Value::Bool(b)) = c.host.primitive_value(v)? { return Ok(b); }
    Err(type_error(format!("'{}' object cannot be converted to 'PyBool'", c.host.type_name(v))))
}
pub fn word(c: &Ctx<'_>, v: &Value) -> Result<Word> {
    let syllables = map_iter(c, v, |pair| {
        let pair = c.host.tuple_items(&pair)?;
        if pair.len() != 2 { return Err(type_error(format!("expected tuple of length 2, but got tuple of length {}", pair.len()))); }
        let n = bigint(c, &pair[0])?;
        if n.sign() == num_bigint::Sign::Minus { return Err(Error::Overflow("can't convert negative int to unsigned".into()).into()); }
        let generator = n.to_u32().ok_or_else(|| Error::Overflow("out of range integral type conversion attempted".into()))?;
        Ok((generator, i64_(c, &pair[1])?))
    })?;
    Ok(Word(syllables))
}
pub fn words(c: &Ctx<'_>, v: &Value) -> Result<Vec<Word>> {
    map_iter(c, v, |w| word(c, &w))
}
pub fn out(w: &Word) -> Value {
    Value::List(w.0.iter().map(|&(g, n)| Value::Tuple(vec![Value::int(i64::from(g)), Value::int(n)])).collect())
}
pub fn outs(words: &[Word]) -> Value {
    Value::List(words.iter().map(out).collect())
}

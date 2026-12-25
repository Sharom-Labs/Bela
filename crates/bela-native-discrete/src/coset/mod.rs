//! Shared Todd–Coxeter state and its legacy transport (no interpreter calls).
use crate::{Result, Value, shared::Shared};
use bela_combinatorics::{
    coset_table::{CosetTable, col, enumerate::Draft},
    free_groups::Word,
};
use bela_core::Error;

pub type State = Shared<CosetTable>;

/// Attach the owner-selected adapter view to an existing engine table.
pub fn from_table(table: CosetTable) -> State {
    Shared::with_protocols("CosetTable", &PROTOCOLS, table)
}
trait TransportError {
    fn native(self) -> crate::NativeError;
}
impl<T> TransportError for std::sync::PoisonError<T> {
    fn native(self) -> crate::NativeError {
        Error::Type("shared coset state poisoned".into()).into()
    }
}
impl TransportError for std::num::TryFromIntError {
    fn native(self) -> crate::NativeError {
        Error::Overflow(self.to_string()).into()
    }
}
impl TransportError for bela_combinatorics::Error {
    fn native(self) -> crate::NativeError {
        use bela_combinatorics::ErrorKind;
        if let Some(stop) = crate::rewriting::stopped_by(&self) {
            return stop.into();
        }
        if let Some(s) = self.message.strip_prefix("KeyError: ") {
            // Coset/subgroup-word keys are integer labels, not text. Retain
            // their type so Python and C print KeyError(2) rather than ('2').
            if let Ok(key) = s.parse::<i64>() {
                return crate::NativeError::Key {
                    key: Value::int(key),
                    message: s.into(),
                };
            }
            return Error::Key(s.into()).into();
        }
        if let Some(s) = self.message.strip_prefix("ZeroDivisionError: ") {
            return Error::ZeroDivision(s.into()).into();
        }
        match self.kind {
            ErrorKind::Value => Error::InvalidArgument(self.message),
            ErrorKind::Type => Error::Type(self.message),
            ErrorKind::Index => Error::Index(self.message),
            ErrorKind::NotImplemented => Error::Unsupported(self.message),
        }
        .into()
    }
}
fn error(e: impl TransportError) -> crate::NativeError {
    e.native()
}
fn seq(v: &Value) -> Result<&[Value]> {
    match v {
        Value::List(v) | Value::Tuple(v) => Ok(v),
        _ => Err(Error::Type("expected a sequence".into()).into()),
    }
}
fn integer(v: &Value) -> Result<i64> {
    match v {
        Value::Int(i) => i
            .to_i64()
            .ok_or_else(|| Error::Overflow("int too big to convert".into()).into()),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Expr(e)
            if e.as_number()
                .is_some_and(|n| matches!(n, bela_core::Number::Integer(_))) =>
        {
            let Some(bela_core::Number::Integer(i)) = e.as_number() else {
                unreachable!()
            };
            i.to_i64()
                .ok_or_else(|| Error::Overflow("int too big to convert".into()).into())
        }
        _ => Err(Error::Type("object cannot be interpreted as an integer".into()).into()),
    }
}
fn us(v: &Value) -> Result<usize> {
    usize::try_from(integer(v)?)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()).into())
}
fn boolean(v: &Value) -> Result<bool> {
    if let Value::Bool(b) = v {
        Ok(*b)
    } else {
        Err(Error::Type("expected bool".into()).into())
    }
}
pub fn word(v: &Value) -> Result<Word> {
    let pairs = seq(v)?
        .iter()
        .map(|pair| {
            let pair = seq(pair)?;
            if pair.len() != 2 {
                return Err(
                    Error::InvalidArgument("expected a generator/exponent pair".into()).into(),
                );
            }
            Ok((
                u32::try_from(us(&pair[0])?).map_err(error)?,
                integer(&pair[1])?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Word(pairs))
}
pub fn words(v: &Value) -> Result<Vec<Word>> {
    seq(v)?.iter().map(word).collect()
}
fn optional(v: &Value) -> Result<Option<Word>> {
    if v.is_none() {
        Ok(None)
    } else {
        word(v).map(Some)
    }
}
fn out(w: &Word) -> Value {
    Value::List(
        w.0.iter()
            .map(|(g, e)| Value::Tuple(vec![Value::int(*g as i64), Value::int(*e)]))
            .collect(),
    )
}
fn outs(ws: &[Word]) -> Value {
    Value::List(ws.iter().map(out).collect())
}
fn ints(xs: impl IntoIterator<Item = usize>) -> Value {
    Value::List(xs.into_iter().map(|x| Value::int(x as i64)).collect())
}
fn table(xs: &[Vec<Option<usize>>]) -> Value {
    Value::List(
        xs.iter()
            .map(|row| {
                Value::List(
                    row.iter()
                        .map(|x| x.map_or(Value::None, |x| Value::int(x as i64)))
                        .collect(),
                )
            })
            .collect(),
    )
}
fn decode_table(v: &Value) -> Result<Vec<Vec<Option<usize>>>> {
    seq(v)?
        .iter()
        .map(|r| {
            seq(r)?
                .iter()
                .map(|v| {
                    if v.is_none() {
                        Ok(None)
                    } else {
                        us(v).map(Some)
                    }
                })
                .collect()
        })
        .collect()
}
fn letters(v: &Value) -> Result<Vec<Vec<i32>>> {
    Ok(words(v)?.iter().map(Word::letters).collect())
}
pub fn new(ngens: usize, relators: &Value, subgroup: &Value, limit: usize) -> Result<State> {
    let relators = words(relators)?;
    let subgroup = words(subgroup)?;
    if ngens.checked_mul(2).is_none()
        || relators
            .iter()
            .chain(&subgroup)
            .flat_map(|w| &w.0)
            .any(|(g, _)| *g as usize >= ngens)
    {
        return Err(Error::InvalidArgument("coset generator outside presentation".into()).into());
    }
    let mut table = CosetTable::new(ngens, relators, subgroup, limit);
    // The 1.14 public constructor exposes an empty map. Keep the engine's
    // root seed for its standalone preimage algorithms, but initialize this
    // source-owned record exactly as the source constructor does.
    table.p_p.clear();
    Ok(Shared::with_protocols("CosetTable", &PROTOCOLS, table))
}
/// The public 1.14 copy reconstructs a fresh table with class defaults and
/// copies only table rows, parents and deductions. The engine's internal
/// `copy` has different draft/limit semantics and must remain unchanged.
pub fn source_copy(state: &State) -> Result<State> {
    let original = state
        .lock()
        .map_err(|_| Error::Type("shared coset state poisoned".into()))?;
    let mut copy = CosetTable::new(
        original.ngens,
        original.relators.clone(),
        original.subgroup.clone(),
        4_096_000,
    );
    copy.p_p.clear();
    copy.table = original.table.clone();
    copy.p = original.p.clone();
    copy.deduction_stack = original.deduction_stack.clone();
    Ok(Shared::with_protocols("CosetTable", &PROTOCOLS, copy))
}
/// All arguments are owned native values before the state guard is acquired.
/// Results are converted to runtime containers only after this function returns.
pub fn legacy(state: &State, op: &str, args: &[Value]) -> Result<Value> {
    let a = |i: usize| -> Result<&Value> {
        args.get(i)
            .ok_or_else(|| Error::Type("missing coset argument".into()).into())
    };
    let draft = if matches!(op, "enumerate_r" | "enumerate_c") && !a(0)?.is_none() {
        let Value::Shared(o) = a(0)? else {
            return Err(Error::Type("expected coset draft".into()).into());
        };
        let s = o
            .typed::<CosetTable>()
            .ok_or_else(|| Error::Type("expected coset draft".into()))?;
        let d = s.lock().map_err(error)?;
        Some(Draft {
            table: d.table.clone(),
            p: d.p.clone(),
            deduction_stack: d.deduction_stack.clone(),
        })
    } else {
        None
    };
    let mut c = state.lock().map_err(error)?;
    Ok(match op {
        "table" => table(&c.table),
        "set_table" => {
            c.table = decode_table(a(0)?)?;
            Value::None
        }
        "p" => ints(c.p.iter().copied()),
        "set_p" => {
            c.p = seq(a(0)?)?.iter().map(us).collect::<Result<_>>()?;
            Value::None
        }
        "P" => Value::List(
            c.pw.iter()
                .map(|r| {
                    Value::List(
                        r.iter()
                            .map(|w| w.as_ref().map_or(Value::None, out))
                            .collect(),
                    )
                })
                .collect(),
        ),
        "set_P" => {
            c.pw = seq(a(0)?)?
                .iter()
                .map(|r| seq(r)?.iter().map(optional).collect())
                .collect::<Result<_>>()?;
            Value::None
        }
        "p_p" => {
            let mut keys: Vec<_> = c.p_p.keys().copied().collect();
            keys.sort_unstable();
            Value::Dict(
                keys.into_iter()
                    .map(|k| (Value::int(k as i64), out(&c.p_p[&k])))
                    .collect(),
            )
        }
        "deduction_stack" => Value::List(
            c.deduction_stack
                .iter()
                .map(|(i, x)| Value::Tuple(vec![Value::int(*i as i64), Value::int(*x as i64)]))
                .collect(),
        ),
        "set_deduction_stack" => {
            c.deduction_stack = seq(a(0)?)?
                .iter()
                .map(|pair| {
                    let pair = seq(pair)?;
                    Ok((
                        us(&pair[0])?,
                        i32::try_from(integer(&pair[1])?).map_err(error)?,
                    ))
                })
                .collect::<Result<_>>()?;
            Value::None
        }
        "max_stack_size" => {
            c.max_stack_size = us(a(0)?)?;
            Value::None
        }
        "limit" => {
            c.limit = us(a(0)?)?;
            Value::None
        }
        "n" => Value::int(c.n() as i64),
        "omega" => ints(c.omega()),
        "is_complete" => Value::Bool(c.is_complete()),
        "copy" => {
            Value::Shared(Shared::with_protocols("CosetTable", &PROTOCOLS, c.copy()).object())
        }
        "define" => {
            c.define(
                us(a(0)?)?,
                i32::try_from(integer(a(1)?)?).map_err(error)?,
                boolean(a(2)?)?,
            )
            .map_err(error)?;
            Value::None
        }
        "define_c" => {
            c.define_c(us(a(0)?)?, i32::try_from(integer(a(1)?)?).map_err(error)?)
                .map_err(error)?;
            Value::None
        }
        "scan_c" => {
            c.scan_c(us(a(0)?)?, &word(a(1)?)?.letters());
            Value::None
        }
        "scan" => {
            c.scan(
                us(a(0)?)?,
                &word(a(1)?)?.letters(),
                optional(a(2)?)?.as_ref(),
                boolean(a(3)?)?,
                boolean(a(4)?)?,
            )
            .map_err(error)?;
            Value::None
        }
        "scan_check" => Value::Bool(c.scan_check(us(a(0)?)?, &word(a(1)?)?.letters())),
        "scan_and_fill_c" => {
            c.scan_and_fill_c(us(a(0)?)?, &word(a(1)?)?.letters())
                .map_err(error)?;
            Value::None
        }
        "merge" => {
            let mut q = std::collections::VecDeque::new();
            c.merge(
                us(a(0)?)?,
                us(a(1)?)?,
                &mut q,
                optional(a(2)?)?.as_ref(),
                boolean(a(3)?)?,
            )
            .map_err(error)?;
            ints(q)
        }
        "rep" => Value::int(c.rep(us(a(0)?)?, boolean(a(1)?)?).map_err(error)? as i64),
        "coincidence" => {
            c.coincidence(
                us(a(0)?)?,
                us(a(1)?)?,
                optional(a(2)?)?.as_ref(),
                boolean(a(3)?)?,
            )
            .map_err(error)?;
            Value::None
        }
        "coincidence_c" => {
            c.coincidence_c(us(a(0)?)?, us(a(1)?)?);
            Value::None
        }
        "look_ahead" => {
            c.look_ahead().map_err(error)?;
            Value::None
        }
        "process_deductions" => {
            c.process_deductions(&letters(a(0)?)?, &letters(a(1)?)?)
                .map_err(error)?;
            Value::None
        }
        "process_deductions_check" => {
            Value::Bool(c.process_deductions_check(&letters(a(0)?)?, &letters(a(1)?)?))
        }
        "switch" => {
            c.switch(us(a(0)?)?, us(a(1)?)?);
            Value::None
        }
        "standardize" => {
            c.standardize().map_err(error)?;
            Value::None
        }
        "compress" => {
            c.compress().map_err(error)?;
            Value::None
        }
        "conjugates" => Value::List(
            c.conjugates(&words(a(0)?)?)
                .iter()
                .map(|ws| outs(ws))
                .collect(),
        ),
        "coset_representative" => c
            .coset_representative(us(a(0)?)?)
            .map_err(error)?
            .as_ref()
            .map_or(Value::None, out),
        "enumerate_r" => {
            c.enumerate_r(draft, boolean(a(1)?)?, boolean(a(2)?)?)
                .map_err(error)?;
            Value::None
        }
        "enumerate_c" => {
            c.enumerate_c(draft, boolean(a(1)?)?).map_err(error)?;
            Value::None
        }
        "column" => Value::int(col(i32::try_from(integer(a(0)?)?).map_err(error)?) as i64),
        _ => return Err(Error::Unsupported(format!("CosetTable.{op}")).into()),
    })
}

// prep-N6: identical adapter view metadata, now attached by its owner.
static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "coset",
    c_kind: crate::protocols::SHARED_KIND,
    ..crate::protocols::Protocols::EMPTY
};

//! Typed number-theory value protocols over the existing native algorithms.
use crate::objects::geometry_methods::{D, bind_function, p};
use crate::objects::{Value, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Func, Node, Number, Result, Special};
use num_bigint::BigInt;
use std::sync::{Arc, Mutex};

#[derive(Debug)]
pub(in crate::objects) enum NumberStream {
    Divisors(DivisorStream),
    Primes(PrimeStream),
}
impl NumberStream {
    pub(in crate::objects) fn send_error(&self) -> Option<Error> {
        match self {
            Self::Primes(stream) if stream.seed_yield => Some(Error::Attribute(
                "'array.arrayiterator' object has no attribute 'send'".into(),
            )),
            _ => None,
        }
    }
    pub(in crate::objects) fn next_value(&mut self, c: &Context) -> Result<Option<Value>> {
        match self {
            Self::Divisors(stream) => stream.next_value(),
            Self::Primes(stream) => stream.next_value(c),
        }
    }
}
#[derive(Debug)]
pub(in crate::objects) struct PrimeStream {
    pending: Option<(Value, Value)>,
    iterator: Option<bela_ntheory::generate::PrimeRange>,
    prefix: std::collections::VecDeque<BigInt>,
    deferred_error: Option<Error>,
    // Source cached primes are delegated through array.arrayiterator, whose
    // missing send method is observable for non-None sends while suspended.
    seed_yield: bool,
    closed: bool,
}
fn range_bound(c: &Context, value: &Value) -> Result<Expr> {
    match value {
        Value::Bool(b) => Ok(c.integer(i64::from(*b))),
        _ => to_expr(c, value)?.ok_or_else(|| Error::Type("None bound".into())),
    }
}
fn ge(c: &Context, a: &Expr, b: &Expr) -> Result<bool> {
    crate::objects::sat::truth(&Value::Expr(c.logic_new(
        "GreaterThan",
        vec![a.clone(), b.clone()],
        true,
    )?))
}
fn ceiling_integer(c: &Context, e: &Expr) -> Result<BigInt> {
    let ceiling = c.func(Func::Ceiling, std::slice::from_ref(e))?;
    if let Some(Number::Integer(n)) = ceiling.as_number() {
        return Ok(n.to_big());
    }
    Err(Error::Type("Cannot convert symbols to int".into()))
}
impl PrimeStream {
    // Model the source's cached-prefix and deferred builtin-float failures.
    // This deliberately uses the documented initial sieve, not mutable state.
    fn builtin_float_plan(&mut self, c: &Context, a: &Value, b: &Value) -> Result<bool> {
        let native = |v: &Value| {
            matches!(
                v,
                Value::Bool(_) | Value::Int(_) | Value::BigInt(_) | Value::Float(_)
            )
        };
        if !native(a)
            || !native(b)
            || !matches!(a, Value::Float(_)) && !matches!(b, Value::Float(_))
        {
            return Ok(false);
        }
        let lower_nan = matches!(a,Value::Float(n) if n.is_nan());
        let upper_nan = matches!(b,Value::Float(n) if n.is_nan());
        let av = range_bound(c, a)?;
        let bv = range_bound(c, b)?;
        let seeds = &bela_ntheory::generate::INITIAL_SIEVE_PRIMES;
        let last = *seeds.last().expect("nonempty sieve seed") as i64;
        if !lower_nan && !upper_nan && ge(c, &av, &bv)? {
            return Ok(false);
        }
        if lower_nan {
            return Err(Error::InvalidArgument(
                if !upper_nan && ge(c, &c.integer(last), &bv)? {
                    "nan is not an integer"
                } else {
                    "cannot convert float NaN to integer"
                }
                .into(),
            ));
        }
        let in_seed = ge(c, &c.integer(last), &av)?;
        if upper_nan {
            if matches!(a,Value::Float(n) if *n==f64::INFINITY) {
                return Err(Error::Overflow(
                    "cannot convert float infinity to integer".into(),
                ));
            }
            if in_seed {
                for &p in seeds {
                    if ge(c, &c.integer(p as i64), &av)? {
                        self.prefix.push_back(BigInt::from(p));
                    }
                }
            }
            return Ok(true);
        }
        let cached = ge(c, &c.integer(last), &bv)?;
        if cached {
            if matches!(a,Value::Float(n) if *n==f64::NEG_INFINITY) {
                return Err(Error::InvalidArgument("-oo is not an integer".into()));
            }
            return Ok(false);
        }
        let after = if in_seed {
            c.integer(last + 1)
        } else if let Value::Float(n) = a {
            c.float(if n % 2.0 != 0.0 { n - 1.0 } else { *n })
        } else {
            av
        };
        let tail_float = matches!(b,Value::Float(n) if *n<=(last*last) as f64);
        let square = c.integer(last * last);
        let mut tail = if ge(c, &bv, &square)? { square } else { bv };
        // The sieve drops an odd tail before deciding whether a block exists.
        let parity = c.func(Func::Mod, &[tail.clone(), c.integer(2)])?;
        if bela_geometry::py_truthy(&parity) {
            tail = c.sub(&tail, &c.integer(1))?;
        }
        let lower_float = !in_seed && matches!(a, Value::Float(_));
        if (tail_float || lower_float) && !ge(c, &after, &tail)? {
            if in_seed {
                for &p in seeds {
                    if ge(c, &c.integer(p as i64), &range_bound(c, a)?)? {
                        self.prefix.push_back(BigInt::from(p));
                    }
                }
            }
            self.deferred_error = Some(Error::Type(
                "can't multiply sequence by non-int of type 'float'".into(),
            ));
            return Ok(true);
        }
        Ok(false)
    }
    fn next_value(&mut self, c: &Context) -> Result<Option<Value>> {
        if self.closed {
            return Ok(None);
        }
        self.seed_yield = false;
        if let Some((a, b)) = self.pending.take() {
            self.closed = true;
            if self.builtin_float_plan(c, &a, &b)? {
                self.closed = false;
                return self.next_value(c);
            }
            let numeric = |v: &Value| {
                matches!(
                    v,
                    Value::Bool(_)
                        | Value::Int(_)
                        | Value::BigInt(_)
                        | Value::Float(_)
                        | Value::Expr(_)
                )
            };
            if !numeric(&a) || !numeric(&b) {
                return Err(Error::Type(format!(
                    "'>=' not supported between instances of '{}' and '{}'",
                    a.type_name()?,
                    b.type_name()?
                )));
            }
            let left_bool = matches!(a, Value::Bool(_));
            let right_bool = matches!(b, Value::Bool(_));
            if (left_bool && matches!(b, Value::Expr(_)))
                || (right_bool && matches!(a, Value::Expr(_)))
            {
                return Err(Error::Type(format!(
                    "'>=' not supported between instances of '{}' and '{}'",
                    a.type_name()?,
                    b.type_name()?
                )));
            }
            if [&a,&b].iter().any(|v|matches!(v,Value::Expr(e) if matches!(e.node(),Node::Special(Special::True|Special::False)))) {
                return Err(Error::Type("\nA Boolean argument can only be used in Eq and Ne; all other\nrelationals expect real expressions.".into()));
            }
            let bool_value = if left_bool {
                Some(a.clone())
            } else if right_bool {
                Some(b.clone())
            } else {
                None
            };
            let (a, b) = (range_bound(c, &a)?, range_bound(c, &b)?);
            if ge(c, &a, &b)? {
                return Ok(None);
            }
            // The native high-level sieve is still at its initial six primes;
            // source's cached-sieve branch converts bools through ceiling.
            if let Some(Value::Bool(value)) = bool_value
                && ge(
                    c,
                    &c.integer(
                        *bela_ntheory::generate::INITIAL_SIEVE_PRIMES
                            .last()
                            .expect("nonempty sieve seed") as i64,
                    ),
                    &b,
                )?
            {
                return Err(Error::Type(format!(
                    "bad operand type for unary -: '{}'",
                    if value { "BooleanTrue" } else { "BooleanFalse" }
                )));
            }
            let lower = if ge(c, &c.integer(2), &a)? {
                BigInt::from(2)
            } else {
                ceiling_integer(c, &a)?
            };
            let upper = if matches!(b.node(), Node::Special(Special::Infinity)) {
                None
            } else {
                Some(ceiling_integer(c, &b)?)
            };
            self.iterator = Some(bela_ntheory::generate::PrimeRange::new(lower, upper));
            self.closed = false;
        }
        if let Some(item) = self.prefix.pop_front() {
            self.seed_yield = true;
            return Ok(Some(Value::integer(item)));
        }
        if let Some(error) = self.deferred_error.take() {
            self.closed = true;
            return Err(error);
        }
        let item = self.iterator.as_mut().and_then(Iterator::next);
        self.seed_yield = item.as_ref().is_some_and(|p| {
            p <= &BigInt::from(
                *bela_ntheory::generate::INITIAL_SIEVE_PRIMES
                    .last()
                    .expect("nonempty sieve seed"),
            )
        });
        if item.is_none() {
            self.closed = true;
        }
        Ok(item.map(Value::integer))
    }
}
fn prime_range(c: &Context, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    let values = bind_function(
        c,
        "primerange",
        &[p("a", D::Required), p("b", D::None)],
        args,
        kw,
    )?;
    let (a, b) = if matches!(values[1], Value::None) {
        (Value::Int(2), values[0].clone())
    } else {
        (values[0].clone(), values[1].clone())
    };
    let value = Value::iterator(Value::None, "generator", c.zero(), None);
    let Value::Iterator(iterator) = &value else {
        unreachable!()
    };
    iterator.lock()?.number_stream =
        Some(Arc::new(Mutex::new(NumberStream::Primes(PrimeStream {
            pending: Some((a, b)),
            iterator: None,
            prefix: Default::default(),
            deferred_error: None,
            seed_yield: false,
            closed: false,
        }))));
    Ok(value)
}

#[derive(Debug)]
pub(in crate::objects) struct DivisorStream {
    n: BigInt,
    proper: Option<Value>,
    iterator: Option<bela_ntheory::factor::Divisors>,
    closed: bool,
}
impl DivisorStream {
    pub(in crate::objects) fn next_value(&mut self) -> Result<Option<Value>> {
        if self.closed {
            return Ok(None);
        }
        if let Some(proper) = self.proper.take() {
            // A generator that raises is closed, also through frozen aliases.
            self.closed = true;
            let mut iterator = bela_ntheory::factor::Divisors::new(self.n.clone(), false);
            iterator.prepare();
            iterator.set_proper(crate::objects::sat::truth(&proper)?);
            self.iterator = Some(iterator);
            self.closed = false;
        }
        let item = self
            .iterator
            .as_mut()
            .and_then(Iterator::next)
            .map(Value::integer);
        if item.is_none() {
            self.closed = true;
        }
        Ok(item)
    }
}
fn absolute_integer(c: &Context, value: &Value) -> Result<BigInt> {
    let expr = match value {
        Value::Bool(b) => c.integer(i64::from(*b)),
        Value::Int(_) | Value::BigInt(_) | Value::Expr(_) => {
            to_expr(c, value)?.expect("numeric value is not None")
        }
        _ => {
            return Err(Error::Type(format!(
                "bad operand type for abs(): '{}'",
                value.type_name()?
            )));
        }
    };
    if matches!(expr.node(), Node::Special(Special::True | Special::False)) {
        return Err(Error::Type(format!(
            "bad operand type for abs(): '{}'",
            value.type_name()?
        )));
    }
    let absolute = c.func(Func::Abs, &[expr])?;
    match absolute.as_number() {
        Some(Number::Integer(n)) => Ok(n.to_big()),
        _ => Err(Error::InvalidArgument(format!(
            "{absolute} is not an integer"
        ))),
    }
}
fn divisors(c: &Context, name: &str, args: &[Value], kw: &[(String, Value)]) -> Result<Value> {
    let (display, params) = if name == "proper_divisors" {
        (
            "proper_divisors",
            vec![p("n", D::Required), p("generator", D::Bool(false))],
        )
    } else {
        (
            "divisors",
            vec![
                p("n", D::Required),
                p("generator", D::Bool(false)),
                p("proper", D::Bool(false)),
            ],
        )
    };
    let values = bind_function(c, display, &params, args, kw)?;
    let n = absolute_integer(c, &values[0])?;
    let generator = crate::objects::sat::truth(&values[1])?;
    let proper = values.get(2).cloned().unwrap_or(Value::Bool(true));
    if !generator {
        let mut iterator = bela_ntheory::factor::Divisors::new(n, false);
        iterator.prepare();
        iterator.set_proper(crate::objects::sat::truth(&proper)?);
        let mut values = iterator.collect::<Vec<_>>();
        values.sort();
        return Ok(Value::List(
            values.into_iter().map(Value::integer).collect(),
        ));
    }
    let value = Value::iterator(Value::None, "generator", c.zero(), None);
    let Value::Iterator(iterator) = &value else {
        unreachable!()
    };
    iterator.lock()?.number_stream = Some(Arc::new(Mutex::new(NumberStream::Divisors(
        DivisorStream {
            n,
            proper: Some(proper),
            iterator: None,
            closed: false,
        },
    ))));
    Ok(value)
}

pub(in crate::objects) fn call(
    c: &Context,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name == "primerange" {
        return prime_range(c, args, kw).map(Some);
    }
    if matches!(name, "divisors" | "proper_divisors") {
        return divisors(c, name, args, kw).map(Some);
    }
    Ok(None)
}

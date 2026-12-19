//! Native iteration protocols. Iterators own sources and share cursors across handles.
use crate::objects::{IteratorValue, Value};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Error, Node, Result};
use std::sync::Arc;
#[allow(unused_imports)]
use bela_sets::prelude::*;

fn point(e: &crate::Expr) -> bool {
    bela_geometry::class(e).is_some_and(bela_geometry::GeomClass::is_point)
}

fn tuple_iterator(e: &crate::Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(Compound::Tuple | Compound::FiniteSet, _)
    ) || point(e)
}

// Source Iterable membership is broader than the iterator kernels currently
// implemented here. Type guards must reject these operands without opening or
// advancing an iterator (including infinite and non-enumerable set instances).
pub(in crate::objects) fn iterable_instance(value: &Value) -> bool {
    supports(value)
        || matches!(value, Value::Expr(e) if
        bela_tensor::array::expr::is_dict(e)
        || bela_matrices::expressions::is_explicit(e)
        || matches!(e.node(), Node::Compound(
            Compound::Naturals | Compound::Naturals0 | Compound::Integers
            | Compound::Rationals | Compound::Union | Compound::Intersection
            | Compound::Complement | Compound::SymmetricDifference
            | Compound::ProductSet | Compound::DisjointUnion | Compound::ImageSet, _)))
}

pub(in crate::objects) fn supports(value: &Value) -> bool {
    matches!(
        value,
        Value::DefaultIntDict(_)
            | Value::FrozenSet(_)
            | Value::List(_)
            | Value::Tuple(_)
            | Value::SymbolicTuple(_)
            | Value::Dict(_)
            | Value::Set(_)
            | Value::Str(_)
            | Value::Matrix(_)
            | Value::Array(_)
            | Value::Iterator(_)
    ) || matches!(value,Value::Expr(e) if matches!(e.node(),Node::Compound(Compound::EmptySet|Compound::Range,_)) || bela_tensor::array::expr::is_array(e) || tuple_iterator(e))
}
pub fn iter_value(c: &Context, source: &Value) -> Result<Value> {
    crate::objects::validate(c, source)?;
    let name = match source {
        Value::Iterator(_) => return Ok(source.clone()),
        Value::List(_) => "list_iterator",
        Value::Tuple(_) | Value::SymbolicTuple(_) => "tuple_iterator",
        Value::Dict(_) | Value::DefaultIntDict(_) => "dict_keyiterator",
        Value::Set(_) | Value::FrozenSet(_) => "set_iterator",
        Value::Str(_) => "str_iterator",
        Value::Matrix(_) => "iterator",
        Value::Array(_) => "generator",
        Value::Expr(e) if tuple_iterator(e) => "tuple_iterator",
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::EmptySet, _)) => {
            "list_iterator"
        }
        Value::Expr(e)
            if bela_tensor::array::expr::is_array(e)
                || matches!(e.node(), Node::Compound(Compound::Range, _)) =>
        {
            "generator"
        }
        _ => {
            return Err(Error::Type(format!(
                "'{}' object is not iterable",
                source.type_name()?
            )));
        }
    };
    let array = if let Value::Expr(e) = source
        && bela_tensor::array::expr::is_array(e)
    {
        Some(bela_tensor::array::expr::read(e)?)
    } else {
        None
    };
    Ok(Value::iterator(source.clone(), name, c.zero(), array))
}
pub fn next_value(c: &Context, iterator: &Value) -> Result<Option<Value>> {
    crate::objects::validate(c, iterator)?;
    let Value::Iterator(iterator) = iterator else {
        return Err(Error::Type(format!(
            "'{}' object is not an iterator",
            iterator.type_name()?
        )));
    };
    next(c, iterator)
}
fn next(c: &Context, iterator: &Arc<IteratorValue>) -> Result<Option<Value>> {
    let mut state = iterator.lock()?;
    if state.done {
        return Ok(None);
    }
    state.started = true;
    let result = advance(c, &mut state);
    // Finish atomically with advancement, before another alias can run.
    // Exhausted builtin iterators release their source too; a join failure
    // must not keep invalid cells alive through an exhausted cursor alias.
    let retired = if state.done || (iterator.name == "generator" && !matches!(&result, Ok(Some(_))))
    {
        Some(take_frame(&mut state))
    } else {
        None
    };
    drop(state);
    drop(retired);
    result
}
fn advance(
    c: &Context,
    state: &mut crate::objects::values::IteratorState,
) -> Result<Option<Value>> {
    if let Some((iterator, items)) = &mut state.matrix_entries {
        return iterator.next_typed_item().map(|entry| {
            entry.map(|((i, j), (a, b), e)| {
                let value = Value::expression(e);
                if *items {
                    Value::Tuple(vec![
                        Value::Tuple(vec![
                            if a {
                                Value::Expr(c.integer(crate::Integer::from_big(i.into())))
                            } else {
                                Value::integer(i.into())
                            },
                            if b {
                                Value::Expr(c.integer(crate::Integer::from_big(j.into())))
                            } else {
                                Value::integer(j.into())
                            },
                        ]),
                        value,
                    ])
                } else {
                    value
                }
            })
        });
    }
    if let Some(stream) = &state.number_stream {
        let item = stream
            .lock()
            .map_err(|_| Error::Runtime("native number-theory state is poisoned".into()))?
            .next_value(c)?;
        if item.is_none() {
            state.done = true;
        }
        return Ok(item);
    }
    if let Some(models) = &state.sat_models {
        let item = models
            .lock()
            .map_err(|_| Error::Runtime("native SAT model state is poisoned".into()))?
            .next_model()
            .map(crate::objects::sat::model);
        if item.is_none() {
            state.sat_models = None;
            state.done = true;
        }
        return Ok(item);
    }
    let index = state.index;
    let item = match &state.source {
        Value::List(values)
        | Value::Tuple(values)
        | Value::SymbolicTuple(values)
        | Value::Set(values)
        | Value::FrozenSet(values) => values.get(index).cloned(),
        Value::Dict(values) | Value::DefaultIntDict(values) => {
            values.get(index).map(|(key, _)| key.clone())
        }
        Value::Str(text) => {
            let ch = text.get(index..).and_then(|text| text.chars().next());
            if let Some(ch) = ch {
                state.index += ch.len_utf8();
                return Ok(Some(Value::Str(ch.to_string())));
            }
            None
        }
        Value::Matrix(matrix) => matrix
            .lock()?
            .data
            .get(index)
            .cloned()
            .map(Value::expression),
        Value::Array(array) => {
            let array = array.lock()?;
            if array.valueless {
                return Err(Error::InvalidArgument(
                    "Index not valid with an empty array".into(),
                ));
            }
            crate::objects::array_methods::iter_item(
                c,
                &array.array,
                array.raw.as_deref(),
                Some(&array.raw_sparse),
                index,
            )?
        }
        Value::Expr(e)
            if tuple_iterator(e) || matches!(e.node(), Node::Compound(Compound::EmptySet, _)) =>
        {
            e.args().get(index).cloned().map(Value::expression)
        }
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Range, _)) => {
            c.range_iter_item(e, index)?.map(Value::expression)
        }
        Value::Expr(e) if bela_tensor::array::expr::is_array(e) => {
            let array = state
                .array
                .as_ref()
                .expect("immutable array cache initialized at iterator creation");
            match crate::objects::array_methods::iter_item(c, array, None, None, index)? {
                Some(Value::Array(result)) => Some(Value::Expr(bela_tensor::array::expr::pack(
                    c,
                    result.snapshot()?,
                )?)),
                result => result,
            }
        }
        _ => unreachable!("iterator sources are validated on construction"),
    };
    if item.is_some() {
        state.index += 1;
    } else {
        state.done = true;
    }
    Ok(item)
}
fn take_frame(
    state: &mut crate::objects::values::IteratorState,
) -> crate::objects::values::IteratorState {
    let mut closed = crate::objects::values::IteratorState::new(Value::None, None);
    closed.done = true;
    closed.started = true;
    std::mem::replace(state, closed)
}
fn close_frame(iterator: &IteratorValue) -> Result<()> {
    // Releasing a source can run a foreign callback destructor which reenters
    // the generator. Never run those destructors while holding the frame lock.
    let retired = {
        let mut state = iterator.lock()?;
        take_frame(&mut state)
    };
    drop(retired);
    Ok(())
}

pub(in crate::objects) fn lifecycle(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    let Value::Iterator(iterator) = receiver else {
        unreachable!("iterator lifecycle dispatch")
    };
    if iterator.name != "generator" {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '{name}'",
            iterator.name
        )));
    }
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "generator.{name}() takes no keyword arguments"
        )));
    }
    let count = usize::from(name == "send");
    if args.len() != count {
        return Err(Error::Type(if name == "send" {
            format!(
                "generator.send() takes exactly one argument ({} given)",
                args.len()
            )
        } else {
            format!(
                "generator.close() takes no arguments ({} given)",
                args.len()
            )
        }));
    }
    if name == "close" {
        close_frame(iterator)?;
        return Ok(Value::None);
    }
    if !matches!(args[0], Value::None) {
        let mut state = iterator.lock()?;
        if !state.done && !state.started {
            return Err(Error::Type(
                "can't send non-None value to a just-started generator".into(),
            ));
        }
        let error = if !state.done {
            match &state.number_stream {
                Some(stream) => stream
                    .lock()
                    .map_err(|_| Error::Runtime("native number-theory state is poisoned".into()))?
                    .send_error(),
                None => None,
            }
        } else {
            None
        };
        let retired = error.as_ref().map(|_| take_frame(&mut state));
        drop(state);
        drop(retired);
        if let Some(error) = error {
            return Err(error);
        }
    }
    // Direct yield expressions ignore a sent value. Delegated cached-prime
    // array iterators instead fail above and close the generator frame.
    next_value(c, receiver)?.ok_or(Error::StopIteration)
}

pub(in crate::objects) fn method(
    c: &Context,
    receiver: &Value,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "__next__" && !matches!(receiver, Value::Iterator(_)) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute '__next__'",
            receiver.type_name()?
        )));
    }
    if matches!(
        receiver,
        Value::Iterator(_)
            | Value::DefaultIntDict(_)
            | Value::FrozenSet(_)
            | Value::List(_)
            | Value::Tuple(_)
            | Value::Dict(_)
            | Value::Set(_)
            | Value::Str(_)
    ) {
        if !kw.is_empty() {
            return Err(Error::Type(format!(
                "wrapper {name}() takes no keyword arguments"
            )));
        }
        if !args.is_empty() {
            return Err(Error::Type(format!(
                "expected 0 arguments, got {}",
                args.len()
            )));
        }
    } else {
        let display = match receiver {
            Value::Array(_) => "NDimArray.__iter__",
            Value::Expr(e) if bela_tensor::array::expr::is_array(e) => "NDimArray.__iter__",
            Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Range, _)) => {
                "Range.__iter__"
            }
            Value::Expr(e) if point(e) => "Point.__iter__",
            Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::FiniteSet, _)) => {
                "FiniteSet.__iter__"
            }
            Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::EmptySet, _)) => {
                "EmptySet.__iter__"
            }
            Value::Expr(_) => "Tuple.__iter__",
            _ => "MatrixBase.__iter__",
        };
        crate::objects::geometry_methods::bind_method(c, display, &[], args, kw)?;
    }
    if name == "__iter__" {
        iter_value(c, receiver)
    } else if matches!(receiver, Value::Iterator(_)) {
        next_value(c, receiver)?.ok_or(Error::StopIteration)
    } else {
        Err(Error::Attribute(format!(
            "'{}' object has no attribute '__next__'",
            receiver.type_name()?
        )))
    }
}

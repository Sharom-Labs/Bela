//! Iteration host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
    /// Type-slot availability for `iter(v)`, without invoking caller code.
    fn supports_iteration(&self, value: &Value) -> Result<bool> {
        if let Some(state) = crate::object::instance::of(value) {
            let spec = crate::object::instance::spec(&state)?;
            return Ok(
                crate::object::class::find_method(spec, "__iter__").is_some()
                    || crate::object::class::find_method(spec, "__getitem__").is_some(),
            );
        }
        Ok(matches!(
            value,
            Value::List(_)
                | Value::Tuple(_)
                | Value::Dict(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
                | Value::Str(_)
                | Value::Bytes(_)
                | Value::Iter(_)
        ) || crate::object::list::of(value).is_some()
            || crate::object::dict::of(value).is_some()
            || crate::object::set::of(value).is_some()
            || crate::payload::flags(value).contains(crate::payload::ValueFlags::SUPPORTS_ITERATION))
    }

    /// Runtime iterable protocol, including the host's exclusion mixins.
    fn iterable(&self, value: &Value) -> Result<bool> {
        Ok(matches!(
            value,
            Value::List(_)
                | Value::Tuple(_)
                | Value::Set(_)
                | Value::FrozenSet(_)
                | Value::Iter(_)
            ) || crate::object::list::of(value).is_some()
            || crate::object::tuple::items(value)?.is_some()
            || crate::object::set::of(value).is_some()
            || matches!(value, Value::Expr(e) if (crate::runtime_services::expression_iteration().iterable)(e) || matches!(e.node(), Node::Compound(bela_core::Compound::Tuple | bela_core::Compound::FiniteSet, _)))
            || crate::payload::flags(value).contains(crate::payload::ValueFlags::ITERABLE)
            || matches!(crate::context::host::value_service(self.as_host(),value,"iterable.agca",&[])?,crate::payload::Attempt::Handled(Value::Bool(true)))
            || matches!(value, Value::Payload(p) if p.descriptor().spec().protocols.iter.is_some()))
    }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// `next` while retaining raw runtime object references.
        /// Implicit iterator advancement (for-loops), retaining yielded objects.
        /// Separate from an explicit iterator.__next__() attribute call.
        fn iter_next_object(&self, iterator: &Value) -> Result<Option<Value>> {
            self.next_object(iterator)
        }

        fn next_object(&self, iterator: &Value) -> Result<Option<Value>> {
            self.next_item(iterator)
        }

        /// Implicit iterator type-slot advance, retaining the yielded object.
        /// Unlike an explicit `iterator.__next__()` call, this must not look up
        /// __next__ through the instance's ordinary attribute protocol.
        fn next_slot_object(&self, iterator: &Value) -> Result<Option<Value>> {
            self.next_object(iterator)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// The items of a host iterable (`list(v)`), or of a host sequence
        /// only (`is_sequence(v)`) when `sequence`; None when `v` is not one.
        /// Native containers are read directly by the callers.
        fn iter_items(&self, v: &Value, sequence: bool) -> Result<Option<Vec<Value>>> {
            if let crate::payload::Attempt::Handled(result) = crate::context::host::value_service(
                self.as_host(),
                v,
                "iter_items",
                &[Value::Bool(sequence)],
            )? {
                return Ok(if matches!(result, Value::None) {
                    None
                } else {
                    let Value::List(values) = result else {
                        unreachable!("items schema")
                    };
                    Some(values)
                });
            }
            if (!sequence
                || crate::payload::flags(v).contains(crate::payload::ValueFlags::SEQUENCE))
                && let Some(iterator) = crate::payload::iter(&crate::protocols::native_ctx(), v)
            {
                let iterator = iterator?;
                let mut items = Vec::new();
                while let Some(item) = self.next_item(&iterator)? {
                    items.push(item);
                }
                return Ok(Some(items));
            }
            use bela_core::Compound;
            Ok(match v {
                Value::Set(xs) | Value::FrozenSet(xs) if !sequence => Some(xs.clone()),
                Value::Dict(kv) if !sequence => Some(kv.iter().map(|(k, _)| k.clone()).collect()),
                // `iter(Tuple)` and `iter(FiniteSet)` (not a sequence): the args.
                Value::Expr(e) => match e.node() {
                    Node::Compound(Compound::Tuple, a) => {
                        Some(a.iter().cloned().map(Value::Expr).collect())
                    }
                    Node::Compound(Compound::FiniteSet, a) if !sequence => {
                        Some(a.iter().cloned().map(Value::Expr).collect())
                    }
                    _ => None,
                },
                _ => None,
            })
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// Iterator acquisition for fixed-count unpacking. Python distinguishes
        /// missing iteration slots from an exception in a caller's iterator.
        fn unpack_iterator(&self, value: &Value) -> Result<Value> {
            self.iterator(value).map_err(|error| {
                if crate::exception_class(&error) == Some("TypeError") {
                    Error::Type(format!(
                        "cannot unpack non-iterable {} object",
                        self.type_name(value)
                    ))
                    .into()
                } else {
                    error
                }
            })
        }

        /// `iter(v)`: an iterator that [`Host::next_item`] draws from one item
        /// at a time (natively a lazy `Iter` value over a container's items).
        fn iterator(&self, v: &Value) -> Result<Value> {
            if let crate::payload::Attempt::Handled(value) =
                crate::context::host::value_service(self.as_host(), v, "iterator.matrix_rep", &[])?
            {
                return Ok(value);
            }
            // prep-N6
            if matches!(v, Value::Payload(_))
                && let Some(result) = crate::payload::iter(&crate::protocols::native_ctx(), v)
            {
                return result;
            }
            if let Value::Shared(object) = v
                && let Some(iter) = object.protocols().and_then(|p| p.iter)
            {
                return iter(object, &crate::protocols::native_ctx());
            }
            if let Some(iterator) = crate::payload::iter(&crate::protocols::native_ctx(), v) {
                return iterator;
            }
            // Engine-owned containers (a native list such as a table method's
            // result, a dict, set or dict view) iterate natively, as `iter(v)`.
            if crate::object::list::of(v).is_some()
                || crate::object::dict::of(v).is_some()
                || crate::object::set::of(v).is_some()
                || crate::object::iter::view_of(v).is_some()
            {
                return crate::object::iter::of(&crate::protocols::native_ctx(), v);
            }

            if matches!(v, Value::Dict(_)) {
                return crate::container_protocol::mapping_iter(
                    v,
                    crate::container_protocol::Projection::Keys,
                );
            }
            match v {
                Value::Iter(_) => Ok(v.clone()),
                Value::Str(text) => {
                    let text = text.clone();
                    let mut offset = 0;
                    Ok(Value::iter(move || {
                        let Some(ch) = text[offset..].chars().next() else {
                            return Ok(None);
                        };
                        offset += ch.len_utf8();
                        Ok(Some(Value::str(&ch.to_string())))
                    }))
                }
                Value::Bytes(bytes) => {
                    let bytes = bytes.clone();
                    let mut index = 0;
                    Ok(Value::iter(move || {
                        let Some(byte) = bytes.get(index) else {
                            return Ok(None);
                        };
                        index += 1;
                        Ok(Some(Value::int(i64::from(*byte))))
                    }))
                }
                // A list's iterator is a `list_iterator` (copyable, exported as
                // CPython's); the other builtin iterators are named, not
                // generators (contract A3.4).
                Value::List(xs) => Ok(crate::object::generator::list_iterator(
                    Some(crate::object::list::new(xs.clone())),
                    0,
                )),
                Value::Tuple(xs) | Value::Set(xs) | Value::FrozenSet(xs) => {
                    let name = match v {
                        Value::Tuple(_) => "tuple_iterator",
                        _ => "set_iterator",
                    };
                    let mut items = xs.clone().into_iter();
                    Ok(crate::object::generator::builtin(
                        name,
                        Box::new(move || Ok(items.next())),
                    ))
                }

                Value::Expr(expression) => {
                    if let Some(iterator) =
                        (crate::runtime_services::expression_iteration().iterator)(expression)?
                    {
                        return Ok(iterator);
                    }
                    let Some(items) = self.iter_items(v, false)? else {
                        return Err(NativeError::Core(Error::Type(format!(
                            "'{}' object is not iterable",
                            self.type_name(v)
                        ))));
                    };
                    let mut items = items.into_iter();
                    Ok(Value::iter(move || Ok(items.next())))
                }
                _ => Err(NativeError::Core(Error::Type(format!(
                    "'{}' object is not iterable",
                    self.type_name(v)
                )))),
            }
        }

        /// `next(it)` of an iterator made by [`Host::iterator`]; None at its
        /// end.
        fn next_item(&self, it: &Value) -> Result<Option<Value>> {
            match it {
                Value::Iter(f) => {
                    let mut next = f.lock().map_err(|_| {
                        NativeError::Core(Error::Runtime("iterator poisoned".into()))
                    })?;
                    (next)()
                }
                _ => Ok(None),
            }
        }

        /// `isinstance(v, GeneratorType)` (natively a lazy `Iter` value).
        fn is_generator(&self, v: &Value) -> bool {
            matches!(v, Value::Iter(_))
        }

        /// `[next(v) for i in range(n)]` of a generator (None for any other
        /// value): only `n` items are drawn (it may be endless).
        fn take_items(&self, v: &Value, n: usize) -> Result<Option<Vec<Value>>> {
            let Value::Iter(it) = v else {
                return Ok(None);
            };
            let mut out = Vec::with_capacity(n);
            let mut next = it
                .lock()
                .map_err(|_| NativeError::Core(Error::Runtime("iterator poisoned".into())))?;
            for _ in 0..n {
                match (next)()? {
                    Some(x) => out.push(x),
                    None => return Err(NativeError::Core(Error::StopIteration)),
                }
            }
            Ok(Some(out))
        }
    };
}

pub(in super::super) use methods_3;

//! Containers host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Whether this Host can compare/hash runtime-only mapping keys.
        fn runtime_mapping_keys(&self) -> bool {
            false
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Generic mutable mapping field write; runtime callbacks stay outside locks.
        fn mutable_mapping_set(&self, mapping: &Value, key: &Value, value: &Value) -> Result<()> {
            if let Some(state) = crate::object::dict::of(mapping) {
                return crate::object::dict::set_item(
                    &crate::protocols::native_ctx(),
                    &state,
                    key.clone(),
                    value.clone(),
                );
            }
            let state = self
                .shared_object(mapping)?
                .and_then(|o| o.typed::<crate::shared_map::Mapping>())
                .ok_or_else(|| Error::Type("expected shared mapping".into()))?;
            crate::shared_map::set(self, &state, key.clone(), value.clone())
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Membership in collections.abc.Sequence (not SymPy's is_sequence).
        fn sequence_abc(&self, v: &Value) -> Result<bool> {
            Ok(matches!(
                v,
                Value::List(_) | Value::Tuple(_) | Value::Str(_) | Value::Bytes(_)
            ))
        }

        /// Closed numeric mapping-view codec: genuine dict_items containing
        /// only exact tuple-of-integer keys and exact integer values. Decline
        /// every callback-bearing object; never consume a caller iterator.
        fn integer_tuple_mapping_items(
            &self,
            _value: &Value,
        ) -> Result<Option<Vec<(Vec<Integer>, Integer)>>> {
            Ok(None)
        }

        /// Materialize a language literal once, retaining that exact runtime
        /// object for repeated stores/uses. Value-only callers keep the value.
        fn runtime_literal(&self, value: Value) -> Result<Value> {
            Ok(value)
        }

        /// Revision of the backing dictionary of an exact built-in items view.
        /// None declines without invoking any caller iteration or attributes.
        fn mapping_items_revision(&self, _value: &Value) -> Result<Option<(u64, u64)>> {
            Ok(None)
        }

        /// Optional dictionary lifetime id and mutation revision, without
        /// executing caller protocols. None means no revision proof is available.
        fn mapping_revision(&self, _value: &Value) -> Result<Option<(u64, u64)>> {
            Ok(None)
        }

        /// Decode an exact builtin tuple of exact builtin integers, with no
        /// Python numeric, iteration or indexing callbacks.
        fn exact_integer_tuple(&self, value: &Value) -> Result<Option<Vec<Integer>>> {
            let Value::Tuple(items) = value else {
                return Ok(None);
            };
            Ok(items
                .iter()
                .map(|item| match item {
                    Value::Int(n) => Some(n.clone()),
                    _ => None,
                })
                .collect())
        }

        /// Exact builtin sequence containing only exact builtin scalars. No
        /// indexing, iteration, equality or truth callbacks may run in this probe.
        fn scalar_sequence(&self, value: &Value) -> Result<Option<Vec<Value>>> {
            Ok(crate::indexed::scalars(value))
        }

        /// Primitive subscription retaining the original runtime item. Kernels
        /// own indexing policy and call order; this hook only implements `v[i]`.
        fn item_object(&self, ctx: &Ctx<'_>, value: &Value, index: &Value) -> Result<Value> {
            crate::indexed::item(ctx, value, index)
        }

        /// Assignment to a retained container (or a fresh native list builder).
        fn set_item_object(
            &self,
            ctx: &Ctx<'_>,
            value: &mut Value,
            index: &Value,
            item: Value,
        ) -> Result<()> {
            crate::indexed::set_item(ctx, value, index, item)
        }

        /// Borrow fields of an exact builtin tuple (not a subclass iterator).
        /// Exact builtin tuple/list storage for fixed-count unpacking. Subclasses
        /// must retain their iteration protocol rather than using this projection.
        fn exact_unpack_items(&self, value: &Value) -> Result<Option<Vec<Value>>> {
            if let Some(list) = crate::object::list::of(value) {
                return crate::object::list::items(&list).map(Some);
            }
            Ok(match value {
                Value::Tuple(items) | Value::List(items) => Some(items.clone()),
                _ => None,
            })
        }

        fn exact_tuple_items(&self, value: &Value) -> Result<Option<Vec<Value>>> {
            Ok(match value {
                Value::Tuple(items) => Some(items.clone()),
                _ => None,
            })
        }

        /// A sequence's count/index override, or None for the builtin tuple
        /// slot. Kernels implement the builtin loops; only caller overrides run
        /// in the runtime. The bound method lookup is observable and happens once.
        fn sequence_method_override(&self, value: &Value, name: &str) -> Result<Option<Value>> {
            if matches!(value, Value::Tuple(_)) && matches!(name, "count" | "index") {
                Ok(None)
            } else {
                self.get_method(value, name).map(Some)
            }
        }

        /// The index protocol with the error used by tuple/list search bounds.
        fn sequence_bound(&self, value: &Value) -> Result<Integer> {
            match value {
                Value::Int(_) | Value::Bool(_) => self.index_integer(value),
                Value::Expr(e) if matches!(e.as_number(), Some(Number::Integer(_))) => {
                    self.index_integer(value)
                }
                _ => Err(Error::Type(
                    "slice indices must be integers or have an __index__ method".into(),
                )
                .into()),
            }
        }

        /// Primitive size/index services, retaining lazy ranges and host objects.
        fn sequence_len(&self, v: &Value) -> Result<usize> {
            // prep-N6: only owner payloads enter a contextful protocol call.
            if matches!(v, Value::Payload(_) | Value::Expr(_))
                && let Some(result) = crate::payload::len(&crate::protocols::native_ctx(), v)
            {
                return result;
            }
            if let crate::payload::Attempt::Handled(result) =
                crate::context::host::value_service(self.as_host(), v, "sequence_len", &[])?
            {
                return Ok(result
                    .as_int()
                    .expect("length schema")
                    .to_big()
                    .try_into()
                    .expect("usize schema"));
            }
            if let Value::Shared(object) = v {
                // Contract A1: the protocol table first, then the legacy arms.
                // A hosted payload reaches its own runtime (contract A4), so the
                // protocol runs under a native context.
                if let Some(len) = object.protocols().and_then(|p| p.len) {
                    return len(object, &crate::protocols::native_ctx());
                }
            }
            Ok(match v {
                Value::List(v) | Value::Tuple(v) | Value::Set(v) | Value::FrozenSet(v) => v.len(),
                Value::Dict(v) => v.len(),

                Value::Str(v) => v.chars().count(),
                Value::Bytes(v) => v.len(),
                Value::Expr(e)
                    if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) =>
                {
                    e.args().len()
                }
                _ => {
                    return Err(Error::Type(format!(
                        "object of type '{}' has no len()",
                        self.type_name(v)
                    ))
                    .into());
                }
            })
        }
        fn sequence_item(&self, v: &Value, i: usize) -> Result<Value> {
            if let crate::payload::Attempt::Handled(result) = crate::context::host::value_service(
                self.as_host(),
                v,
                "sequence_item",
                &[Value::Int(num_bigint::BigInt::from(i).into())],
            )? {
                return Ok(result);
            }
            let value = match v {
                Value::List(v) | Value::Tuple(v) => v.get(i).cloned(),
                Value::Str(v) => v.chars().nth(i).map(|c| Value::str(&c.to_string())),
                Value::Bytes(v) => v.get(i).map(|b| Value::int(i64::from(*b))),
                Value::Expr(e)
                    if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)) =>
                {
                    e.args().get(i).cloned().map(Value::Expr)
                }
                Value::Dict(v) => {
                    let key = Value::Int(BigInt::from(i).into());
                    for (k, value) in v {
                        if self.eq(k, &key)? {
                            return Ok(value.clone());
                        }
                    }
                    return Err(NativeError::Key {
                        key,
                        message: i.to_string(),
                    });
                }
                _ => {
                    return Err(Error::Type(format!(
                        "'{}' object is not subscriptable",
                        self.type_name(v)
                    ))
                    .into());
                }
            };
            value.ok_or_else(|| Error::Index("sequence index out of range".into()).into())
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// Exact builtin sequence of a registered immutable expression layout,
        /// optionally checking one argument's registered class. Metadata only:
        /// subclasses and custom iteration are not coerced into this profile.
        fn exact_expr_sequence(
            &self,
            value: &Value,
            class: &str,
            child: Option<(usize, &str)>,
        ) -> Result<Option<Vec<Value>>> {
            let (Value::List(items) | Value::Tuple(items)) = value else {
                return Ok(None);
            };
            for item in items {
                let Value::Expr(expr) = item else {
                    return Ok(None);
                };
                if bela_core::order::class_name(expr) != class {
                    return Ok(None);
                }
                if let Some((index, class)) = child {
                    if !expr
                        .args()
                        .get(index)
                        .is_some_and(|e| bela_core::order::class_name(e) == class)
                    {
                        return Ok(None);
                    }
                }
            }
            Ok(Some(items.clone()))
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// Retain builtin containers as live shared data, preserving existing
        /// shared child aliases. Caller runtime subclasses remain actual objects.
        fn own_container(&self, value: &Value) -> Result<Value> {
            crate::container_protocol::own(self, value.clone())
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// Execute the runtime's strict mapping merge into an exact dictionary.
        /// False selects shared native mapping protocol evaluation. This differs
        /// from dict.update: iterable pairs are not accepted and builtin dict
        /// subclasses retain DICT_UPDATE's fast-path/slot selection.
        fn unpack_mapping_into(&self, _target: &Value, _mapping: &Value) -> Result<bool> {
            Ok(false)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
    /// Indexable and iterable, with SymPy's default sequence exclusions.
    fn is_sequence(&self, value: &Value) -> Result<bool> {
        Ok((matches!(value, Value::List(_) | Value::Tuple(_) | Value::Bytes(_)) || crate::owner::native_result(&(value))) || matches!(value, Value::Expr(e)
                if matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _))))
    }

    /// `tuple(value)`, preserving an exact host tuple when appropriate.
    fn tuple_value(&self, value: &Value) -> Result<Value> {
        if let Value::Tuple(_) = value {
            return Ok(value.clone());
        }
        let iterator = self.iterator(value)?;
        let mut items = Vec::new();
        while let Some(item) = self.next_item(&iterator)? {
            items.push(item);
        }
        Ok(Value::Tuple(items))
    }

    /// Builtin list/tuple storage, including subclasses, excluding Basic Tuple.
    fn is_list_tuple(&self, value: &Value) -> Result<bool> {
        Ok(matches!(value,Value::List(_)|Value::Tuple(_)))
    }

    /// Builtin tuple storage, including subclasses but excluding symbolic Tuple.
    fn is_tuple(&self, value: &Value) -> Result<bool> {
        Ok(matches!(value, Value::Tuple(_)))
    }

    /// The items of an already-materialized tuple. A host may retain raw
    /// object references so serializing generator metadata keeps identity.
    fn tuple_items(&self, value: &Value) -> Result<Vec<Value>> {
        match value {
            Value::Tuple(items) => Ok(items.clone()),
            _ => Err(NativeError::Core(Error::Type("expected a tuple".into()))),
        }
    }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        /// Shallow list data copy, retaining raw elements and runtime allocation
        /// hints. This is a container codec, not a mathematical query.
        fn list_value(&self, value: &Value) -> Result<Value> {
            let iterator = self.iterator(value)?;
            let mut items = Vec::new();
            while let Some(item) = self.next_object(&iterator)? {
                items.push(item);
            }
            Ok(Value::List(items))
        }

        /// Allocate a dictionary from ordered pairs, retaining runtime hash/equality
        /// behavior. Mathematical consumers decide how pairs are produced.
        fn dictionary(&self, items: Vec<(Value, Value)>) -> Result<Value> {
            let mut entries: Vec<(i64, Value, Value)> = vec![];
            for (key, value) in items {
                let hash = self.hash_value(&key)?;
                let mut found = None;
                for (index, (existing_hash, existing, _)) in entries.iter().enumerate() {
                    if *existing_hash == hash && self.eq(existing, &key)? {
                        found = Some(index);
                        break;
                    }
                }
                if let Some(index) = found {
                    entries[index].2 = value;
                } else {
                    entries.push((hash, key, value));
                }
            }
            Ok(Value::Dict(
                entries.into_iter().map(|(_, k, v)| (k, v)).collect(),
            ))
        }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        /// Contract A6.1: `del v[k]` through the runtime's slot machinery.
        fn del_item_object(&self, v: &Value, _k: &Value) -> Result<()> {
            Err(NativeError::Core(Error::Type(format!(
                "'{}' object does not support item deletion",
                self.type_name(v)
            ))))
        }

        /// Contract A6.1: `k in v` through the runtime's slot machinery.
        fn contains_object(&self, v: &Value, _k: &Value) -> Result<bool> {
            Err(NativeError::Core(Error::Type(format!(
                "argument of type '{}' is not iterable",
                self.type_name(v)
            ))))
        }

        /// Contract A6.1: `len(v)` through the runtime's slot machinery.
        fn len_object(&self, v: &Value) -> Result<usize> {
            self.sequence_len(v)
        }
    };
}

pub(in super::super) use methods_8;

macro_rules! methods_9 {
    () => {
        /// Whether this host exports engine containers to runtime objects
        /// (contract A2.3); natively none.
        fn exports_containers(&self) -> bool {
            false
        }
    };
}

pub(in super::super) use methods_9;

macro_rules! methods_10 {
    () => {
        /// The runtime's candidate builder for an export (contract A2.3).
        fn container_builder(&self) -> Result<Box<dyn crate::object::export::Builder + '_>> {
            Err(NativeError::Core(Error::Unsupported(
                "exporting engine containers needs a host runtime".into(),
            )))
        }
    };
}

pub(in super::super) use methods_10;

macro_rules! methods_11 {
    () => {
        /// Allocate an already-normalized native set in an actual user class.
        /// The common constructor owns validation, evaluation and collapse policy.
        fn allocate_set_class(&self, _class: &Value, _expression: &Expr) -> Result<Value> {
            Err(Error::Unsupported("runtime set subclass allocation".into()).into())
        }
    };
}

pub(in super::super) use methods_11;

macro_rules! methods_12 {
    () => {
        /// What `v` holds as a collection, as SymPy's code tells them apart
        /// (`subs`'s argument): a mapping's items, a set's items, any other
        /// iterable's items; None when `v` is not iterable.
        fn items(&self, v: &Value) -> Result<Option<Items>> {
            Ok(native_items(v))
        }

        /// Generic mapping containment, preserving runtime special-method lookup.
        fn mapping_contains(&self, mapping: &Value, key: &Value) -> Result<bool> {
            if let Some(Items::Mapping(entries)) = self.items(mapping)? {
                for (candidate, _) in entries {
                    if self.same_object(&candidate, key) || self.eq(&candidate, key)? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            Err(Error::Type("expected mapping".into()).into())
        }

        /// `rule.get(key)` by the host's own lookup, when `rule` is a plain
        /// mapping the host reads directly: `Some(Some(v))` found, `Some(None)`
        /// absent; None when the caller reads the items instead.
        fn mapping_get(&self, _rule: &Value, _key: &Value) -> Result<Option<Option<Value>>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_12;

macro_rules! methods_13 {
    () => {
        /// Container-data projection only. Runtime adapters can retain original
        /// field identities; standalone C readers receive portable engine data.
        fn mapping_iteration_entry(
            &self,
            state: &crate::shared_map::State,
            version: (u64, usize),
            index: usize,
        ) -> Result<Option<(Value, Value)>> {
            crate::shared_map::iteration_entry(state, version, index)
        }
    };
}

pub(in super::super) use methods_13;

macro_rules! methods_14 {
    () => {
        /// `defaultdict(int, items)`; natively an engine `defaultdict`
        /// (contract A7.8).
        fn int_defaultdict(&self, items: Vec<(Value, Value)>) -> Result<Value> {
            let ctx = super::Ctx::new(Context::global(), &NativeHost);
            let d = crate::object::dict::new_default(Value::Builtin("int"));
            for (k, v) in items {
                crate::object::dict::set_item(&ctx, &d, k, v)?;
            }
            Ok(Value::Shared(d.object()))
        }

        /// `array('L', items)` (a `Sieve` slice); natively a list of ints.
        fn uint_array(&self, items: Vec<u64>) -> Result<Value> {
            Ok(Value::List(items.into_iter().map(Value::int_u64).collect()))
        }
    };
}

pub(in super::super) use methods_14;

macro_rules! methods_slim_pr1 {
    () => {
        /// The callback-free sequence-slot query (`PySequence_Check`), not
        /// `collections.abc.Sequence` or SymPy's `is_sequence`.
        fn sequence_protocol(&self, value: &Value) -> Result<bool> {
            Ok(matches!(
                value,
                Value::List(_) | Value::Tuple(_) | Value::Str(_) | Value::Bytes(_)
            ))
        }

        /// Whether `value` is an instance (`exact`: of exactly) the builtin
        /// type `kind` (`dict`, `list`, `tuple`, `set`, `frozenset`, `str`,
        /// `bytes`, `bool`, `int`, `float`), without runtime callbacks.
        fn builtin_type_is(&self, value: &Value, kind: &str, exact: bool) -> Result<bool> {
            Ok(match kind {
                "dict" => {
                    matches!(value, Value::Dict(_))
                        || match crate::object::dict::of(value) {
                            Some(state) => {
                                !exact
                                    || crate::object::dict::flavor(&state)?
                                        == crate::object::dict::Flavor::Dict
                            }
                            None => false,
                        }
                }
                "list" => {
                    matches!(value, Value::List(_)) || crate::object::list::of(value).is_some()
                }
                "tuple" => matches!(value, Value::Tuple(_)),
                "set" | "frozenset" => {
                    let frozen = kind == "frozenset";
                    matches!(
                        (value, frozen),
                        (Value::Set(_), false) | (Value::FrozenSet(_), true)
                    ) || match crate::object::set::of(value) {
                        Some(state) => {
                            (crate::object::set::flavor(&state)?
                                == crate::object::set::Flavor::FrozenSet)
                                == frozen
                        }
                        None => false,
                    }
                }
                "str" => matches!(value, Value::Str(_)),
                "bytes" => matches!(value, Value::Bytes(_)),
                "bool" => matches!(value, Value::Bool(_)),
                "int" => {
                    matches!(value, Value::Int(_)) || (!exact && matches!(value, Value::Bool(_)))
                }
                "float" => matches!(value, Value::Float(_)),
                "slice" => matches!(value, Value::Slice(_)),
                _ => return Err(Error::Type(format!("unknown builtin type {kind}")).into()),
            })
        }

        /// A lazy iterator over a builtin dictionary's `(key, value)`
        /// storage pairs, bypassing overridden methods; `None` for a
        /// non-dictionary.
        fn builtin_dict_iterator(&self, value: &Value) -> Result<Option<Value>> {
            if let Some(state) = crate::object::dict::of(value) {
                let view = crate::object::iter::view(&state, crate::object::iter::Kind::Items);
                return crate::object::iter::of(&crate::protocols::native_ctx(), &view).map(Some);
            }
            let Value::Dict(items) = value else {
                return Ok(None);
            };
            let mut items = items.clone().into_iter();
            Ok(Some(Value::iter(move || {
                Ok(items.next().map(|(k, v)| Value::Tuple(vec![k, v])))
            })))
        }

        /// A retained shallow copy of an exact dictionary, or a frozen copy
        /// of an exact set.
        fn builtin_collection_snapshot(&self, value: &Value) -> Result<Value> {
            if let Some(state) = crate::object::dict::of(value) {
                return crate::object::dict::items(&crate::protocols::native_ctx(), &state)
                    .map(Value::Dict);
            }
            if let Some(state) = crate::object::set::of(value) {
                return crate::object::set::items(&crate::protocols::native_ctx(), &state)
                    .map(Value::FrozenSet);
            }
            match value {
                Value::Dict(items) => Ok(Value::Dict(items.clone())),
                Value::Set(items) | Value::FrozenSet(items) => Ok(Value::FrozenSet(items.clone())),
                _ => Err(Error::Type("expected a dict or set".into()).into()),
            }
        }
    };
}

pub(in super::super) use methods_slim_pr1;

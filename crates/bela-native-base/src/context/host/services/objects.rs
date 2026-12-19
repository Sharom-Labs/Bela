//! Objects host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Prove a canonical record class's declared unmodified protocols.
        /// Returning false performs no caller-visible operation.
        fn record_protocol(&self, _value: Option<&Value>, _profile: &'static crate::object::record_protocol::Protocol) -> Result<bool> { Ok(false) }

        /// Selected language globals must remain the genuine primitives.
        fn record_globals(&self, _module: &'static str, _names: &'static [&'static str]) -> Result<bool> { Ok(false) }

        /// Materialize a proved batch without reentering individual binders.
        fn record_batch(&self, _batch: &crate::object::record_protocol::DictBatch<'_>) -> Result<Option<Value>> { Ok(None) }

        /// Run an owner-proved callback-free assembly while automatic cyclic
        /// collection is paused. No user callback may run inside this scope.
        /// None means the body was not called. Restore prior GC state on error.
        fn closed_record_assembly(&self, _body: &mut dyn FnMut() -> Result<Value>) -> Result<Option<Value>> { Ok(None) }

        /// Pure hash of an exact immutable scalar. In integer-result mode,
        /// validate/normalize an exact integer __hash__ result instead (not its
        /// numeric hash). Other objects are an inert decline in either mode.
        fn immutable_scalar_hash(&self, _value: &Value, _integer_result: bool) -> Result<Option<i64>> { Ok(None) }

        /// Exact identity of a selected language primitive, not a fresh global
        /// lookup. Hosts may recognize their genuine immutable builtin types.
        fn language_builtin(&self, value: &Value, name: &str) -> Result<bool> {
            Ok(matches!(value, Value::Builtin(selected) if *selected == name))
        }

        /// Allocate a genuine mutable language list, independently of a live
        /// global named `list`. Native callers retain the shared list store;
        /// runtimes may allocate directly in their own object representation.
        fn fresh_list(&self, values: Vec<Value>) -> Result<Value> {
            Ok(Value::Shared(crate::object::list::new(values).object()))
        }

        /// Optional sequential runtime field writes. Every setter and exception
        /// remains live; no lock or prevalidated descriptor spans a write.
        /// Returning false must leave the receiver completely unchanged.
        fn set_attribute_batch(&self, _value: &Value, _fields: &[(&str, Value)]) -> Result<bool> {
            Ok(false)
        }

        /// Whether named data descriptors still expose a native object's stored
        /// fields. A host override must take the ordinary attribute/call path.
        fn native_attributes(&self, _value: &Value, _names: &[&str]) -> bool {
            true
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
    /// Presence of a class member without invoking an instance descriptor.
    fn has_class_member(&self, _value: &Value, _name: &str) -> Result<bool> {
        Ok(false)
    }

    /// Runtime isinstance, including host classes/metaclasses.
    fn instance_of(&self, value: &Value, class: &Value) -> Result<bool> {
        if let Value::Tuple(classes) = class {
            for class in classes {
                if self.instance_of(value, class)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        if let Value::ClassIdentity(base) = class
            && let Some(instance) = crate::object::instance::of(value)
        {
            if crate::class_identity::Identity::is_subclass(
                &crate::object::instance::class(&instance)?,
                base,
            )? {
                return Ok(true);
            }
            let spec = crate::object::instance::spec(&instance)?;
            return Ok(crate::object::class::mro(spec)
                .any(|class| crate::class_identity::Identity::same(&class.identity(), base)));
        }
        if let Value::ClassIdentity(base) = class
            && let Some(spec) = crate::context::host::native_node_class(value)
        {
            for candidate in crate::object::class::mro(spec) {
                if crate::class_identity::Identity::is_subclass(&candidate.identity(), base)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        if let Value::Class(name) = class {
            // Callable's ABC protocol includes host callbacks, which need not
            // have an engine expression/MRO (for example a C function pointer).
            if matches!(name.as_ref(), "Callable" | "collections.abc.Callable") {
                return Ok(self.is_callable(value));
            }
            if name.as_ref() == "builtins.set" {
                return Ok(matches!(value, Value::Set(_)));
            }
            if let crate::payload::Attempt::Handled(result)=crate::context::host::value_service(self.as_host(),value,"instance_of.named",&[class.clone()])? {return Ok(matches!(result,Value::Bool(true)));}
            // An old polynomial ring's `dtype` (`DMP`, `DMF`): its
            // elements are instances (`DMP_Python` is a `DMP`).
            if matches!(name.as_ref(), "DMP" | "DMF") {return Ok(false);}
            if name.as_ref() == "object" {
                return Ok(true);
            }
            // The function metaclasses (G27): every function class is a
            // `FunctionClass` (and a `type`); `Function('f')`, an undefined
            // head, is also an `UndefinedFunction`, as
            // `isinstance(f(t).func, UndefinedFunction)` asks.
            if let Value::Function(f) = value {
                match name.rsplit('.').next().unwrap_or(name) {
                    "FunctionClass" | "type" => return Ok(true),
                    "UndefinedFunction" => {
                        return Ok(matches!(
                            f,
                            bela_core::raw::FunctionRef::Head(h) if h.is_undefined()
                        ));
                    }
                    _ => {}
                }
            }
            // Mathematical values already publish their canonical Source MRO
            // for attribute lookup. Reuse that metadata for nominal C classes.
            let leaf = name.rsplit('.').next().unwrap_or(name);
            if (!name.contains('.') || name.starts_with("builtins."))
                && value.builtin_type_name() == Some(leaf)
            {
                return Ok(true);
            }
            if crate::object::value::mro(value).contains(&leaf) {
                return Ok(true);
            }
            if let Some(spec) = crate::context::host::native_node_class(value)
                && crate::object::class::mro(spec).any(|spec| {
                    spec.name == leaf && (!name.contains('.') || spec.key == name.as_ref())
                })
            {
                return Ok(true);
            }
        }
        if let Value::Expr(e) = value {
            return Ok(self
                .instances(std::slice::from_ref(e), std::slice::from_ref(class))?
                .first()
                .copied()
                .unwrap_or(false));
        }
        Ok(false)
    }

    /// `issubclass(class, base)`: a runtime class-relation primitive. Legacy
    /// named C classes currently describe the scalar number hierarchy; opaque
    /// function heads are classes too, but not subclasses of these numbers.
    fn subclass_of(&self, class: &Value, base: &Value) -> Result<bool> {
        let Value::Class(base) = base else {
            return Err(Error::Type(
                "issubclass() arg 2 must be a class, a tuple of classes, or a union".into(),
            )
            .into());
        };
        if matches!(class, Value::Function(_)) {
            return Ok(false);
        }
        let Value::Class(class) = class else {
            return Err(Error::Type("issubclass() arg 1 must be a class".into()).into());
        };
        let class = class.rsplit('.').next().unwrap_or(class);
        let base = base.rsplit('.').next().unwrap_or(base);
        let integer = matches!(
            class,
            "Integer" | "IntegerConstant" | "Zero" | "One" | "NegativeOne"
        );
        Ok(class == base
            || base == "object"
            || match base {
                "Integer" => integer,
                "Rational" => integer,
                "Number" => {
                    integer
                        || matches!(
                            class,
                            "Rational" | "Float" | "Infinity" | "NegativeInfinity" | "NaN"
                        )
                }
                _ => false,
            })
    }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Prove a projected scalar's actual operator is an original native
        /// default. Adapters compare saved descriptor identities, never labels.
        fn scalar_slot_is_default(
            &self,
            _value: &Value,
            _canonical: &Value,
            _slot: &str,
        ) -> Result<bool> {
            Ok(false)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// A Set runtime protocol differs from the adapter's base Set member.
        /// Default members remain engine mathematics, not host implementations.
        fn set_member_override(&self, _source: &Value, _name: &str) -> Result<bool> {
            Ok(false)
        }

        /// The class of `v` overrides the method `name` that the shared
        /// operation implements for its base class (a user subclass
        /// redefining `series`, a host matrix's own `expand`).
        fn overrides(&self, _v: &Value, _name: &str) -> bool {
            false
        }

        /// Contract A6.1: the runtime's own `setattr` on a runtime object.
        fn set_attr(&self, v: &Value, name: &str, _value: Value) -> Result<()> {
            Err(NativeError::Core(Error::Unsupported(format!(
                "setting attribute {name} of a {} value",
                self.type_name(v)
            ))))
        }

        /// Contract A6.1: the runtime's own `delattr` on a runtime object.
        fn del_attr(&self, v: &Value, name: &str) -> Result<()> {
            Err(NativeError::Core(Error::Unsupported(format!(
                "deleting attribute {name} of a {} value",
                self.type_name(v)
            ))))
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// The engine handle for a runtime list, dict or native-class instance
        /// (contract A2.5): the same handle for the same live object. Natively
        /// values are already engine values.
        fn adopt(&self, v: &Value) -> Result<Value> {
            Ok(v.clone())
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// The runtime class object registered for a native class (the class
        /// its methods were installed on), for `super()` (`object::base`).
        /// Registered native class metadata, without adopting a view or
        /// reading its mathematical fields. Hierarchies remain live.
        fn native_instance_spec(
            &self,
            value: &Value,
        ) -> Result<Option<&'static crate::object::class::ClassSpec>> {
            crate::object::instance::of(value)
                .map(|state| crate::object::instance::spec(&state))
                .transpose()
        }

        fn native_class_object(
            &self,
            _spec: &'static crate::object::class::ClassSpec,
        ) -> Result<Option<Value>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        /// Encode actual types as retained identities without coercing other data.
        fn class_metadata_value(&self, value: Value) -> Result<Value> {
            Ok(value)
        }

        /// Retain actual type identity; a type-pattern name is not an identity.
        fn class_identity(&self, value: &Value) -> Result<crate::class_identity::Class> {
            match value {
                Value::ClassIdentity(class) => Ok(class.clone()),
                _ => Err(Error::Type("expected a class identity".into()).into()),
            }
        }

        /// Prove a whole record layout without invoking user fields or methods.
        /// The caller must still validate primitive field data before using a
        /// callback-free bulk kernel. No proof is cached across mutations.
        fn record_profile(
            &self,
            value: &Value,
            profile: &crate::record::Profile<'_>,
        ) -> Result<Option<crate::record::State>> {
            let Value::Shared(object) = value else {
                return Ok(None);
            };
            let Some(state) = object.typed::<crate::record::Record>() else {
                return Ok(None);
            };
            {
                let guard = state
                    .lock()
                    .map_err(|_| Error::Runtime("record poisoned".into()))?;
                if profile.integer_fields.iter().any(|name| {
                    !guard
                        .fields
                        .iter()
                        .any(|(key, value)| key == name && matches!(value, Value::Int(_)))
                }) {
                    return Ok(None);
                }
                if profile
                    .fields
                    .iter()
                    .any(|name| !guard.fields.iter().any(|(key, _)| key == name))
                    || profile
                        .methods
                        .iter()
                        .any(|(name, _)| guard.fields.iter().any(|(key, _)| key == name))
                {
                    return Ok(None);
                }
            }
            for (name, expected) in profile.methods {
                let owner =
                    crate::record::method_owner(object.kind(), name).unwrap_or(object.kind());
                if crate::method_dispatch::operation(&format!("{owner}.{name}"))
                    .is_none_or(|op| op.name != *expected)
                {
                    return Ok(None);
                }
            }
            Ok(Some(state))
        }

        /// Adopt only a nominal general instance. Unlike legacy shared-state
        /// extraction, this must not probe arbitrary user attributes.
        fn general_instance(&self, v: &Value) -> Result<Option<crate::shared::SharedObject>> {
            Ok(match v {
                Value::Shared(object) if crate::object::instance::of(v).is_some() => {
                    Some(object.clone())
                }
                _ => None,
            })
        }

        /// Test the general-instance representation without requiring a handle.
        /// Runtimes may use the same registration metadata as general_instance;
        /// the default preserves custom hosts' adoption semantics.
        fn has_general_instance(&self, value: &Value) -> Result<bool> {
            Ok(self.general_instance(value)?.is_some())
        }

        /// Obtain shared state, never a snapshot of an interpreter-owned object.
        fn shared_object(&self, v: &Value) -> Result<Option<crate::shared::SharedObject>> {
            Ok(if let Value::Shared(o) = v {
                Some(o.clone())
            } else {
                None
            })
        }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
    /// `hasattr(v, name)` for a method SymPy's code looks up by duck
    /// typing (`expr._eval_trigsimp`); natively no expression has one.
    fn has_attr(&self, _v: &Value, _name: &str) -> bool {
        false
    }

    /// `getattr(v, name)`, preserving host descriptors and their exceptions.
    /// Classify and snapshot a supported runtime data object. The adapter
    /// only reads class metadata and fields, never executes its mathematics.
    /// Runtime class metadata only, without reading arbitrary payload fields.
    fn is_runtime_object(&self, v: &Value, class: &str) -> Result<bool> {
        Ok(matches!(v, Value::RuntimeObject(o) if o.class == class))
    }

    fn object_snapshot(
        &self,
        v: &Value,
        class: &str,
    ) -> Result<Option<std::sync::Arc<crate::runtime_object::RuntimeObject>>> {
        Ok(match v {
            Value::RuntimeObject(o) if o.class == class => Some(o.clone()),
            _ => None,
        })
    }

    /// Read metadata while retaining the exact foreign parent object.
    fn borrow_attr(&self, v: &Value, name: &str) -> Result<Value> {
        if let crate::payload::Attempt::Handled(result)=crate::context::host::value_service(self.as_host(),v,"get_attr.early",&[Value::str(name)])? {return Ok(result);}
        self.get_attr(v, name)
    }
    /// getattr with an absent-attribute sentinel, retaining original field values.
    fn optional_attribute(&self, value: &Value, name: &str) -> Result<Option<Value>> {
        match self.borrow_attr(value, name) {
            Ok(value) => Ok(Some(value)),
            Err(NativeError::Core(Error::Attribute(_))) => Ok(None),
            Err(error) => Err(error),
        }
    }
    fn get_attr(&self, v: &Value, name: &str) -> Result<Value> {
        if matches!(v, Value::Builtin("S")) {
            let core = Context::global();
            let value = match name {
                "Zero" => Some(core.integer(0)),
                "One" => Some(core.integer(1)),
                "NegativeOne" => Some(core.integer(-1)),
                "Half" => Some(core.rational(1, 2)?),
                "Exp1" => Some(core.special(Special::E)),
                "true" => Some(core.special(Special::True)),
                "false" => Some(core.special(Special::False)),
                _ => Special::ALL.into_iter().find(|special| format!("{special:?}") == name)
                    .map(|special| core.special(special)),
            };
            if let Some(value) = value { return Ok(Value::Expr(value)); }
        }
        if let crate::payload::Attempt::Handled(attribute) = crate::context::host::value_service(self.as_host(),v,"get_attr.oldring",&[Value::str(name)])? {
            return Ok(attribute);
        }
        if let Some(owner) = crate::context::host::native_node_owner(&crate::protocols::native_ctx(), v)? {
            return crate::object::attr::get(&crate::protocols::native_ctx(), &owner, name);
        }
        if matches!(v, Value::Expr(_))
            && let Some(spec) = crate::context::host::native_node_class(v)
        {
            match crate::object::class::first_entry(spec, name) {
                Some(crate::object::class::Entry::Property(property)) => {
                    return (property.get)(&crate::protocols::native_ctx(), v);
                }
                Some(crate::object::class::Entry::Method(op)) => {
                    return Ok(crate::object::callable::bound(v.clone(), op));
                }
                _ => {}
            }
        }
        // A checked Basic node's fuzzy assumption property. Plain native ints
        // and other language values must still report a missing attribute;
        // runtime Hosts retain actual descriptors and caller overrides.
        if let Value::Expr(expression) = v
            && let Some(fact) = name.strip_prefix("is_").and_then(bela_core::assume::Fact::from_name)
        {
            return Ok(bela_core::assume::ask(expression, fact)
                .map_or(Value::None, Value::Bool));
        }
        // prep-N6: retained owner metadata, without runtime domain types.
        if let Some(result) = crate::payload::get_attr(&crate::protocols::native_ctx(), v, name) {
            if let crate::payload::Attempt::Handled(value) = result? { return Ok(value); }
        }
        // Canonical coefficient properties are immutable argument metadata.
        if let Value::Expr(e) = v {
            // A canonical permutation-group node has the same table methods
            // as its Python owner; bind the genuine retained receiver.
            if matches!(e.node(), Node::Opaque(..))
                && let Some(attribute) = crate::registry::extensions()
                .iter()
                .flat_map(|bundle| bundle.opaque_attributes)
                .find_map(|attribute| attribute(e, name))
            {
                return Ok(attribute);
            }

            // prep-N5: indexed owner attributes; ordinary scalar nodes have no route.
            for route in crate::registry::expression_routes(e) {
                if let Some(get) = route.legacy_get_attr {
                    if let Some(value) = get(e, name, &|value| { usize::try_from(self.int(&self.get_attr(value, "rows")?)?.to_big()).map_err(|_| Error::Type("matrix row dimension does not fit usize".into()).into()) })? {
                        return Ok(value);
                    }
                } else if let Some(get) = route.protocols.get_attr {
                    match get(e, &crate::protocols::native_ctx(), name)? {
                        crate::payload::Attempt::Handled(value) => return Ok(value),
                        crate::payload::Attempt::Declined => {}
                    }
                }
            }
            // Canonical immutable math fields. Runtime Hosts keep using the
            // actual object's descriptors; these are the standalone C views.
            match (e.node(), name) {
                (Node::Pow([base, _]), "base") => return Ok(Value::Expr(base.clone())),
                (Node::Pow([_, exp]), "exp") => return Ok(Value::Expr(exp.clone())),
                (Node::Compound(bela_core::Compound::Derivative, storage), "variable_count") => {
                    return Ok(Value::Tuple(
                        storage[1..].iter().cloned().map(Value::Expr).collect(),
                    ));
                }
                _ => (),
            }
            if name == "args" {
                return Ok(Value::Tuple(
                    bela_core::order::sympy_args(e)
                        .iter()
                        .cloned()
                        .map(Value::Expr)
                        .collect(),
                ));
            }
        }
        if name == "name"
            && let Value::Expr(e) = v
            && let Node::Symbol(s) = e.node()
        {
            return Ok(Value::str(s.name()));
        }
        if let Value::RuntimeObject(o) = v {
            return o.attribute(name);
        }
        if let crate::payload::Attempt::Handled(result)=crate::context::host::value_service(self.as_host(),v,"get_attr.dense",&[Value::str(name)])? {return Ok(result);}
        if let Value::Class(class) = v
            && name == "__name__"
        {
            return Ok(Value::Str(class.rsplit('.').next().unwrap().into()));
        }
        // Engine payloads answer their own attributes (records, module
        // homomorphisms: `crate::payloads`, `agca_homs::PROTOCOLS`).
        if let Value::Shared(o) = v
            && let Some(get) = o.protocols().and_then(|p| p.get_attr)
            && let Some(value) = get(o, &crate::protocols::native_ctx(), name)?
        {
            return Ok(value);
        }
        if let crate::payload::Attempt::Handled(result)=crate::context::host::value_service(self.as_host(),v,"get_attr.agca",&[Value::str(name)])? {return Ok(result);}
        // The value's SymPy classes: table methods, value attributes and
        // class flags (contract A6.4).
        if let Some(found) =
            crate::object::value::attribute(&crate::protocols::native_ctx(), v, name)?
        {
            return Ok(found);
        }
        Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute '{name}'",
            self.type_name(v)
        ))))
    }

    /// `getattr(v, name, False)` read by its truth (`is_MatrixExpr`).
    fn flag(&self, _v: &Value, _name: &str) -> bool {
        false
    }

    /// The host class of `v` defines the method `name` itself (a user
    /// class's `_eval_simplify`); natively no expression's does.
    fn defines(&self, _v: &Value, _name: &str) -> bool {
        false
    }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        /// The name of the instance's visible __class__ attribute.
        fn instance_class_name(&self, value: &Value) -> Result<String> {
            if let crate::payload::Attempt::Handled(result)=crate::context::host::value_service(self.as_host(),value,"instance_class_name",&[])? {return Ok(result.as_str().expect("class name schema").to_owned());}
            if let Some(state) = crate::object::instance::of(value) {
                return crate::object::instance::class(&state)?
                    .info()
                    .map(|info| info.name.to_string());
            }
            Ok(self.type_name(value))
        }

        /// Nominal runtime type MRO, distinct from an instance's __class__ field.
        /// This is metadata only; mathematical precedence stays in the shared op.
        fn type_mro_names(&self, value: &Value) -> Result<Vec<String>> {
            if let crate::payload::Attempt::Handled(result)=crate::context::host::value_service(self.as_host(),value,"type_mro_names",&[])? {return Ok({let Value::List(values)=result else{unreachable!("MRO schema")};values.into_iter().map(|v|v.as_str().expect("MRO name schema").to_owned()).collect()});}
            if let Some(state) = crate::object::instance::of(value) {
                fn linearize(
                    class: crate::class_identity::Class,
                ) -> Result<Vec<crate::class_identity::Class>> {
                    let bases = class.bases()?;
                    let mut sequences = bases
                        .iter()
                        .cloned()
                        .map(linearize)
                        .collect::<Result<Vec<_>>>()?;
                    sequences.push(bases);
                    let mut result = vec![class];
                    while sequences.iter().any(|sequence| !sequence.is_empty()) {
                        let candidate = sequences
                            .iter()
                            .filter_map(|sequence| sequence.first())
                            .find(|candidate| {
                                !sequences.iter().any(|sequence| {
                                    sequence
                                        .iter()
                                        .skip(1)
                                        .any(|base| std::sync::Arc::ptr_eq(base, candidate))
                                })
                            })
                            .cloned()
                            .ok_or_else(|| {
                                NativeError::Core(Error::Type("inconsistent class MRO".into()))
                            })?;
                        result.push(candidate.clone());
                        for sequence in &mut sequences {
                            if sequence
                                .first()
                                .is_some_and(|first| std::sync::Arc::ptr_eq(first, &candidate))
                            {
                                sequence.remove(0);
                            }
                        }
                    }
                    Ok(result)
                }
                return linearize(crate::object::instance::class(&state)?)?
                    .into_iter()
                    .map(|class| class.info().map(|info| info.name.to_string()))
                    .collect();
            }
            let names = crate::object::value::mro(value);
            Ok(if names.is_empty() {
                vec![self.type_name(value)]
            } else {
                names.iter().map(|name| name.to_string()).collect()
            })
        }

        /// Whether `v` is a class (a type pattern, `isinstance(v, type)`).
        fn is_type(&self, v: &Value) -> bool {
            matches!(
                v,
                Value::Class(_) | Value::ClassIdentity(_) | Value::Function(_)
            )
        }

        /// `type(v)`: natively an expression's most specific SymPy class.
        fn class_of(&self, v: &Value) -> Result<Value> {
            if let Some(state) = crate::object::instance::of(v) {
                return Ok(Value::ClassIdentity(crate::object::instance::class(&state)?));
            }
            Ok(Value::Class(std::sync::Arc::from(match v {
                Value::Expr(e) => (crate::runtime_services::class_metadata().mro)(e)[0],

                Value::Class(_) => "type",
                v => v.builtin_type_name().unwrap_or("object"),
            })))
        }

        /// `[isinstance(n, tuple(classes)) for n in nodes]`, `classes` being
        /// type patterns (natively by the nodes' SymPy class names).
        fn instances(&self, nodes: &[Expr], classes: &[Value]) -> Result<Vec<bool>> {
            let names: Vec<&str> = classes
                .iter()
                .filter_map(|c| match c {
                    Value::Class(n) => Some(&**n),
                    _ => None,
                })
                .collect();
            // Retained native class patterns have a canonical mathematical
            // node class too. Generic Basic queries must not confuse an
            // opaque Expr's print MRO with its genuine published class.
            let node_classes = classes.iter().filter_map(|pattern| {
                let Value::ClassIdentity(identity) = pattern else { return None; };
                crate::object::class::all().find(|spec| {
                    crate::class_identity::Identity::same(&spec.identity(), identity)
                }).map(crate::object::class::node_class)
            }).collect::<Vec<_>>();
            Ok(nodes
                .iter()
                .map(|n| {
                    matches!(n.node(), bela_core::Node::Opaque(value, _)
                        if node_classes.iter().any(|class| value == class))
                        || (crate::runtime_services::class_metadata().mro)(n)
                            .iter()
                            .any(|c| names.contains(c))
                })
                .collect())
        }
    };
}

pub(in super::super) use methods_8;

macro_rules! methods_9 {
    () => {
        /// The attribute `name` a caller set on operation `op`'s function
        /// object (`dynamicsymbols._t`), or None for its initial value. Python:
        /// the function object's own attribute; natively the store of
        /// [`crate::attrs`] (C: `bela_op_attr_set`).
        fn op_attribute(&self, op: &'static Op, name: &str) -> Result<Option<Value>> {
            Ok(crate::attrs::get(op, name))
        }
    };
}

pub(in super::super) use methods_9;

#[cfg(test)]
#[path = "objects/tests.rs"]
mod tests;

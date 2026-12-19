//! Source-layout parent constructors for the coupled PO3 A7 cutover.
//! Constructor ops remain unregistered until all six public views and their
//! result-publication paths switch together. Private lexical functions are
//! registered because their exported runtime functions resolve table names.
use super::slim_po3_monomials::{self as monomials};
use crate::object::{attr, base, callable, class::ClassSpec, instance, iter, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::ops::polys::{
    field_general14, fraction_element_general14, ring_general14, sparse_element_general14,
};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn allocate(c: &Ctx<'_>, cls: &Value, spec: &'static ClassSpec) -> Result<Value> {
    if let Value::ClassIdentity(identity) = cls {
        return Ok(Value::Shared(
            instance::new(spec, identity.clone()).object(),
        ));
    }
    attr::call(c, &Value::Builtin("object"), "__new__", vec![cls.clone()])
}
fn construct(
    c: &Ctx<'_>,
    module: &'static str,
    name: &'static str,
    spec: &'static ClassSpec,
    args: Vec<Value>,
) -> Result<Value> {
    let cls = base::global_value(c, module, name, Value::ClassIdentity(spec.identity()))?;
    base::construct(c, &cls, args, vec![])
}
fn set(c: &Ctx<'_>, object: &Value, name: &str, value: Value) -> Result<()> {
    attr::set(c, object, name, value)
}
fn fields(c: &Ctx<'_>, object: &Value, values: Vec<(&str, Value)>) -> Result<()> {
    if c.host.set_attribute_batch(object, &values)? {
        return Ok(());
    }
    for (name, value) in values {
        set(c, object, name, value)?;
    }
    Ok(())
}
fn aliases(c: &Ctx<'_>, object: &Value, module: &'static str) -> Result<()> {
    use super::slim_po3_assembly as assembly;
    if let Some(result) = c
        .host
        .owner_service(&assembly::ALIASES, &[object.clone(), Value::str(module)])
    {
        result?;
        return Ok(());
    }
    let symbols = iter::items(c, &attr::get(c, object, assembly::ALIAS_FIELDS.0)?)?;
    let generators = iter::items(c, &attr::get(c, object, assembly::ALIAS_FIELDS.1)?)?;
    let symbol_class = base::global_value(
        c,
        module,
        assembly::ALIAS_CLASS,
        Value::Class(assembly::ALIAS_CLASS.into()),
    )?;
    for (symbol, generator) in symbols.into_iter().zip(generators) {
        if !c.host.instance_of(&symbol, &symbol_class)? {
            continue;
        }
        let name = c
            .host
            .to_str(&attr::get(c, &symbol, assembly::ALIAS_FIELDS.2)?)?;
        if attr::optional(c, object, &name)?.is_none() {
            set(c, object, &name, generator)?;
        }
    }
    Ok(())
}
fn hashed(
    c: &Ctx<'_>,
    object: &Value,
    cls: &Value,
    symbols: Value,
    ngens: Value,
    domain: Value,
    order: Value,
) -> Result<()> {
    let tuple = c.host.runtime_literal(Value::Tuple(vec![
        attr::get(c, cls, "__name__")?,
        symbols,
        ngens,
        domain,
        order,
    ]))?;
    set(c, object, "_hash_tuple", tuple.clone())?;
    set(c, object, "_hash", Value::int(c.host.hash_value(&tuple)?))
}

// Shared assembly retains language objects across the ordinary field and call
// operations. Zero-monomial creation stays between these phases: do not hoist
// its allocation across a caller's dtype constructor or setters.
static RING_HEAD: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: Some(native_head),
        runtime_owner: None,
        parameters: 6,
        locals: 1,
        body: &[
            S::Assign(
                0,
                E::Tuple(&[
                    E::Attribute(&E::Argument(1), "__name__"),
                    E::Argument(2),
                    E::Argument(3),
                    E::Argument(4),
                    E::Argument(5),
                ]),
            ),
            S::SetAttribute(E::Argument(0), "_hash_tuple", E::Local(0)),
            S::SetAttribute(E::Argument(0), "_hash", E::Hash(&E::Local(0))),
            S::SetAttribute(
                E::Argument(0),
                super::slim_po3_assembly::HEADER_FIELDS[0].0,
                E::Argument(super::slim_po3_assembly::HEADER_FIELDS[0].1),
            ),
            S::SetAttribute(
                E::Argument(0),
                super::slim_po3_assembly::HEADER_FIELDS[1].0,
                E::Argument(super::slim_po3_assembly::HEADER_FIELDS[1].1),
            ),
            S::SetAttribute(
                E::Argument(0),
                super::slim_po3_assembly::HEADER_FIELDS[2].0,
                E::Argument(super::slim_po3_assembly::HEADER_FIELDS[2].1),
            ),
            S::SetAttribute(
                E::Argument(0),
                super::slim_po3_assembly::HEADER_FIELDS[3].0,
                E::Argument(super::slim_po3_assembly::HEADER_FIELDS[3].1),
            ),
            RING_DTYPE,
        ],
    }
};
const RING_DTYPE: crate::object::program::Statement = {
    use crate::object::program::{Expr as E, Statement as S};
    S::SetAttribute(
        E::Argument(0),
        "dtype",
        E::Attribute(
            &E::Call(
                &E::GlobalClass(
                    "sympy.polys.rings",
                    "PolyElement",
                    &sparse_element_general14::CLASS,
                ),
                &[E::Argument(0), E::Tuple(&[])],
            ),
            "new",
        ),
    )
};
static RING_PREPARE: crate::object::program::Program = crate::object::program::Program {
    native_body: None,
    runtime_owner: None,
    parameters: 6,
    locals: 1,
    // The exact source prefix: only the final dtype statement is split out.
    body: RING_HEAD.body.split_last().unwrap().1,
};
static RING_PROTOTYPE: crate::object::program::Program = crate::object::program::Program {
    native_body: None,
    runtime_owner: None,
    parameters: 6,
    locals: 0,
    body: &[RING_DTYPE],
};
static RING_BIND: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 2,
        locals: 0,
        body: &[S::SetAttribute(E::Argument(0), "dtype", E::Argument(1))],
    }
};
fn native_head(c: &Ctx<'_>, args: &[Value]) -> Result<Option<Value>> {
    // Hashing AND ordinary parent setters remain outside the closed scope.
    // They run once, in source order, before checking the prototype protocol.
    if let Some(result) = c
        .host
        .owner_service(&super::slim_po3_assembly::RING_PREFIX, args)
    {
        result?;
    } else {
        RING_PREPARE.run(c, args)?;
    }
    let mut assemble = || -> Result<Value> {
        if !c.host.record_protocol(None, &GENERATOR_ELEMENT_PROTOCOL)?
            || !c
                .host
                .record_globals("sympy.polys.rings", &["PolyElement", "super"])?
        {
            return Ok(Value::None);
        }
        let prototype_fields = [("ring", args[0].clone())];
        let batch = crate::object::record_protocol::DictBatch {
            protocol: &GENERATOR_ELEMENT_PROTOCOL,
            fields: &prototype_fields,
            keys: &[None],
            item: &Value::None,
            suffixes: &[],
            method: Some("new"),
        };
        Ok(c.host.record_batch(&batch)?.unwrap_or(Value::None))
    };
    match c.host.closed_record_assembly(&mut assemble)? {
        Some(dtype) if !matches!(dtype, Value::None) => {
            // The parent setter may itself be caller code; resume GC first.
            RING_BIND.run(c, &[args[0].clone(), dtype])?;
        }
        _ => {
            RING_PROTOTYPE.run(c, args)?;
        }
    }
    Ok(Some(Value::None))
}
static RING_GENERATORS: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: Some(native_generators),
        runtime_owner: None,
        parameters: 2,
        locals: 0,
        body: &[
            S::SetAttribute(
                E::Argument(0),
                "gens",
                E::Call(&E::Attribute(&E::Argument(0), "_gens"), &[]),
            ),
            S::SetAttribute(
                E::Argument(0),
                "_gens_set",
                E::Call(
                    &E::Global("sympy.polys.rings", "set", "set"),
                    &[E::Attribute(&E::Argument(0), "gens")],
                ),
            ),
            S::SetAttribute(
                E::Argument(0),
                "_one",
                E::List(&[E::Tuple(&[
                    E::Attribute(&E::Argument(0), "zero_monom"),
                    E::Attribute(&E::Argument(1), "one"),
                ])]),
            ),
        ],
    }
};

pub static RING_NEW: Op = Op::method(
    "PolyRing.__new__",
    "sympy.polys.rings.PolyRing.__new__",
    "PolyRing",
    &[
        pos("cls", Ty::Any),
        pos("symbols", Ty::Any),
        pos("domain", Ty::Any),
        opt("order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    new_ring,
)
.staticmethod()
.borrow_objects();

// Internal programs, not separately exposed public operations. Both use the
// same source constructor body; only its installed domain-input profile differs.
static FACTORY_RING_NEW: Op = Op::method(
    RING_NEW.name,
    RING_NEW.sympy,
    "PolyRing",
    RING_NEW.params,
    RING_NEW.result,
    |c, a| new_ring_profile(c, a, true),
)
.staticmethod()
.borrow_objects();

pub fn factory_construct(
    c: &Ctx<'_>,
    class: &Value,
    field: bool,
    args: &[Value],
) -> Result<Value> {
    let (expected, program) = if field {
        (&FIELD_NEW, &FACTORY_FIELD_NEW)
    } else {
        (&RING_NEW, &FACTORY_RING_NEW)
    };
    if let Some(value) = c
        .host
        .construct_native_program(c, class, expected, program, args, &[])?
    {
        return Ok(value);
    }
    base::construct(c, class, args.to_vec(), vec![])
}

pub fn new_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    new_ring_profile(c, a, false)
}

fn new_ring_profile(c: &Ctx<'_>, a: &Args, factory: bool) -> Result<Value> {
    let cls = a.value(0);
    let parsed = super::slim_po3_parents::parse_symbol_objects(c, &a.value(1))?;
    let symbols = parsed.items;
    let n = symbols.len();
    let (domain, dom) = if factory {
        super::slim_po3_parents::factory_domain(c, a.value(2))?
    } else {
        super::slim_po3_parents::domain(c, a.value(2))?
    };
    let order = crate::ops::polys::order_object15::key_function(c, a.value(3), Value::None)?;
    // Same overlap validation as the typed constructor; all data remain in
    // source fields. The immutable mathematical projection is not authority.
    let exprs = symbols
        .iter()
        .map(|v| c.basic(v))
        .collect::<Result<Vec<_>>>()?;
    let monomial_order = crate::ops::polys::domains::order_of(c, &order)?;
    super::slim_po3_parents::validate_definition(c, exprs, dom, monomial_order)?;
    let symbols = parsed.tuple.unwrap_or(Value::Tuple(symbols));
    if let Some(result) = c.host.owner_service(
        &super::slim_po3_assembly::RING,
        &[
            cls.clone(),
            symbols.clone(),
            Value::int(n as i64),
            domain.clone(),
            order.clone(),
        ],
    ) {
        let result = result?;
        // Completed physical records need no continuation envelope. Only an
        // interrupted source generator program carries its resume operands.
        if matches!(result, Value::Foreign(_)) { return Ok(result) }
        let Value::Tuple(parts) = result else {
            unreachable!("ring assembly continuation")
        };
        let object = parts[1].clone();
        if matches!(parts[0], Value::Bool(true)) {
            return Ok(object);
        }
        generators_after_one(c, &[object.clone(), domain], parts[2].clone())?;
        return finish_ring(c, object, order, n);
    }
    let object = allocate(c, &cls, &ring_general14::CLASS)?;
    let symbols = c.host.runtime_literal(symbols)?;
    let ngens = c.host.runtime_literal(Value::int(n as i64))?;
    RING_HEAD.run(
        c,
        &[
            object.clone(),
            cls.clone(),
            symbols.clone(),
            ngens.clone(),
            domain.clone(),
            order.clone(),
        ],
    )?;
    let zero_monom = Value::Tuple(vec![Value::int(0); n]);
    set(c, &object, "zero_monom", zero_monom)?;
    RING_GENERATORS.run(c, &[object.clone(), domain.clone()])?;
    finish_ring(c, object, order, n)
}

fn finish_ring(c: &Ctx<'_>, object: Value, order: Value, n: usize) -> Result<Value> {
    let mut methods = monomials::constructor_fields(n)?;
    for entry in methods.by_ref() {
        let (name, function) = entry?;
        set(c, &object, name, function)?;
    }
    let lex = base::global_value(
        c,
        "sympy.polys.rings",
        "lex",
        crate::ops::polys::order_object15::default_order(0),
    )?;
    let leading = if c.host.same_object(&order, &lex) {
        base::global_value(c, "sympy.polys.rings", "max", Value::Builtin("max"))?
    } else {
        leading_function(order)
    };
    set(c, &object, "leading_expv", leading)?;
    aliases(c, &object, "sympy.polys.rings")?;
    Ok(object)
}

/// Source closure construction, shared with the typed runtime materializer.
pub fn leading_function(order: Value) -> Value {
    callable::function(callable::Function {
        op: &LEADING,
        captures: Value::Tuple(vec![order]),
        capture_names: &["order"],
        defaults: vec![],
        name: "<lambda>",
        qualname: "PolyRing.__new__.<locals>.<lambda>",
        module: "sympy.polys.rings",
    })
}

pub static FIELD_NEW: Op = Op::method(
    "FracField.__new__",
    "sympy.polys.fields.FracField.__new__",
    "FracField",
    &[
        pos("cls", Ty::Any),
        pos("symbols", Ty::Any),
        pos("domain", Ty::Any),
        opt("order", Ty::Any, Lit::None),
    ],
    Ty::Any,
    new_field,
)
.staticmethod()
.borrow_objects();

static FACTORY_FIELD_NEW: Op = Op::method(
    FIELD_NEW.name,
    FIELD_NEW.sympy,
    "FracField",
    FIELD_NEW.params,
    FIELD_NEW.result,
    |c, a| new_field_profile(c, a, true),
)
.staticmethod()
.borrow_objects();

pub fn new_field(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    new_field_profile(c, a, false)
}

fn new_field_profile(c: &Ctx<'_>, a: &Args, factory: bool) -> Result<Value> {
    let cls = a.value(0);
    let ring = if factory {
        let class = base::global_value(
            c,
            "sympy.polys.fields",
            "PolyRing",
            Value::ClassIdentity(ring_general14::CLASS.identity()),
        )?;
        factory_construct(c, &class, false, &[a.value(1), a.value(2), a.value(3)])?
    } else {
        construct(
            c,
            "sympy.polys.fields",
            "PolyRing",
            &ring_general14::CLASS,
            vec![a.value(1), a.value(2), a.value(3)],
        )?
    };
    let symbols = attr::get(c, &ring, "symbols")?;
    let n = attr::get(c, &ring, "ngens")?;
    let domain = attr::get(c, &ring, "domain")?;
    let order = attr::get(c, &ring, "order")?;
    let object = allocate(c, &cls, &field_general14::CLASS)?;
    hashed(
        c,
        &object,
        &cls,
        symbols.clone(),
        n.clone(),
        domain.clone(),
        order.clone(),
    )?;
    fields(
        c,
        &object,
        vec![
            ("ring", ring.clone()),
            ("symbols", symbols),
            ("ngens", n),
            ("domain", domain),
            ("order", order),
        ],
    )?;
    let zero = attr::get(c, &ring, "zero")?;
    let prototype = construct(
        c,
        "sympy.polys.fields",
        "FracElement",
        &fraction_element_general14::CLASS,
        vec![object.clone(), zero],
    )?;
    set(c, &object, "dtype", attr::get(c, &prototype, "raw_new")?)?;
    let zero = attr::get(c, &ring, "zero")?;
    let one = attr::get(c, &ring, "one")?;
    set(
        c,
        &object,
        "zero",
        attr::call(c, &object, "dtype", vec![zero])?,
    )?;
    set(
        c,
        &object,
        "one",
        attr::call(c, &object, "dtype", vec![one])?,
    )?;
    set(c, &object, "gens", attr::call(c, &object, "_gens", vec![])?)?;
    aliases(c, &object, "sympy.polys.fields")?;
    Ok(object)
}

pub static FIELD_GENS: Op = Op::method(
    "FracField._gens",
    "sympy.polys.fields.FracField._gens",
    "FracField",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let tuple = base::global_value(c, "sympy.polys.fields", "tuple", Value::Builtin("tuple"))?;
        let generators = attr::get(c, &attr::get(c, &this, "ring")?, "gens")?;
        let cursor = iter::of(c, &generators)?;
        let mut output = Vec::new();
        while let Some(generator) = c.host.next_object(&cursor)? {
            output.push(attr::call(c, &this, "dtype", vec![generator])?);
        }
        if matches!(tuple, Value::Builtin("tuple")) {
            Ok(Value::Tuple(output))
        } else {
            base::construct(
                c,
                &tuple,
                vec![Value::Shared(crate::object::list::new(output).object())],
                vec![],
            )
        }
    },
)
.borrow_objects()
.source_documentation(Some("Return a list of polynomial generators. "));

pub static LEADING: Op = Op::function(
    "_slim_po3_leading_expv",
    "sympy_bela._runtime.po3.leading_expv",
    &[pos("order", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    |c, a| {
        let captures = c.host.tuple_items(&a.value(0))?;
        let order = captures
            .first()
            .cloned()
            .ok_or_else(|| bela_core::Error::Type("missing captured monomial order".into()))?;
        let maximum = base::global_value(c, "sympy.polys.rings", "max", Value::Builtin("max"))?;
        base::construct(c, &maximum, vec![a.value(1)], vec![("key".into(), order)])
    },
)
.borrow_objects();

pub static RING_GETSTATE: Op = Op::method(
    "PolyRing.__getstate__",
    "sympy.polys.rings.PolyRing.__getstate__",
    "PolyRing",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let state = attr::call(c, &attr::get(c, &a.value(0), "__dict__")?, "copy", vec![])?;
        slot::del_item(c, &state, &Value::str("leading_expv"))?;
        let iterator = iter::of(c, &state)?;
        while let Some(key) = c.host.next_object(&iterator)? {
            let matches = if let Value::Str(value) = &key {
                value.starts_with("monomial_")
            } else {
                c.host.truthy(&attr::call(
                    c,
                    &key,
                    "startswith",
                    vec![Value::str("monomial_")],
                )?)?
            };
            if matches {
                slot::del_item(c, &state, &key)?;
            }
        }
        Ok(state)
    },
)
.borrow_objects();
// Exercise the full constructor graph in the facade's native tests without
// exposing a partially activated family in production adapters.

// The coupled switch will add RING_NEW, FIELD_NEW and RING_GETSTATE here.
crate::register_ops! { RING_NEW, FIELD_NEW, FIELD_GENS, RING_GETSTATE, LEADING, }

pub static GENERATOR_ENTRY_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &ring_general14::CLASS,
        ordinary_fields: &["domain"],
        none_members: &[],
        forbidden_members: &[],
        instance_required: &["domain"],
        instance_excludes: &["_gens"],
        methods: &[("_gens", &ring_general14::POLYRING_GENS)],
        getters: &[],
        builtin_members: &[],
        super_init: None,
    };
pub static GENERATOR_PARENT_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &ring_general14::CLASS,
        ordinary_fields: &[
            "_hash",
            "ngens",
            "domain",
            "dtype",
            "gens",
            "_gens_set",
            "_one",
        ],
        none_members: &[],
        forbidden_members: &[],
        instance_required: &["_hash", "ngens", "domain", "dtype"],
        instance_excludes: &["_gens", "monomial_basis", "gens", "_gens_set"],
        methods: &[
            ("_gens", &ring_general14::POLYRING_GENS),
            ("monomial_basis", &ring_general14::POLYRING_MONOMIAL_BASIS),
            ("__hash__", &ring_general14::POLYRING_DUNDER_HASH),
        ],
        getters: &[("zero", &super::slim_po3_properties::ZERO)],
        builtin_members: &[],
        super_init: None,
    };
pub static GENERATOR_ELEMENT_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &sparse_element_general14::CLASS,
        ordinary_fields: &["ring", "_hash"],
        none_members: &["_hash"],
        forbidden_members: &["__del__"],
        instance_required: &["ring"],
        instance_excludes: &[],
        methods: &[
            (
                "__init__",
                &sparse_element_general14::POLYELEMENT_DUNDER_INIT,
            ),
            ("new", &sparse_element_general14::POLYELEMENT_NEW),
            ("__hash__", &super::slim_po3_hash::HASH),
        ],
        getters: &[],
        builtin_members: &[
            ("__class__", "object"),
            ("__setitem__", "dict"),
            ("items", "dict"),
        ],
        super_init: Some("dict"),
    };
// Finish from a completed generator tuple. In particular domain.one is read
// a second time, independently of the value captured inside the source _gens.
static GENERATORS_FINISH: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 2,
        locals: 0,
        body: &[
            S::SetAttribute(
                E::Argument(0),
                "_gens_set",
                E::Call(
                    &E::Global("sympy.polys.rings", "set", "set"),
                    &[E::Attribute(&E::Argument(0), "gens")],
                ),
            ),
            S::SetAttribute(
                E::Argument(0),
                "_one",
                E::List(&[E::Tuple(&[
                    E::Attribute(&E::Argument(0), "zero_monom"),
                    E::Attribute(&E::Argument(1), "one"),
                ])]),
            ),
        ],
    }
};
static GENERATOR_ONE: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 2,
        locals: 0,
        body: &[S::SetAttribute(
            E::Argument(0),
            "_one",
            E::List(&[E::Tuple(&[
                E::Attribute(&E::Argument(0), "zero_monom"),
                E::Attribute(&E::Argument(1), "one"),
            ])]),
        )],
    }
};
fn generator_protocol(c: &Ctx<'_>, object: &Value) -> Result<bool> {
    if !c
        .host
        .record_protocol(Some(object), &GENERATOR_PARENT_PROTOCOL)?
        || !c.host.record_globals(
            "sympy.polys.rings",
            &["tuple", "range", "hash", "frozenset", "set"],
        )?
        || !c.host.record_globals("builtins", &["super"])?
    {
        return Ok(false);
    }
    let dtype = attr::get(c, object, "dtype")?;
    let Some((name, prototype)) = c.host.native_bound_operation(&dtype)? else {
        return Ok(false);
    };
    if name != sparse_element_general14::POLYELEMENT_NEW.name
        || !c
            .host
            .record_protocol(Some(&prototype), &GENERATOR_ELEMENT_PROTOCOL)?
    {
        return Ok(false);
    }
    Ok(c.host
        .same_object(&attr::get(c, &prototype, "ring")?, object))
}
fn generators_after_one(c: &Ctx<'_>, a: &[Value], one: Value) -> Result<Option<Value>> {
    let gens = ring_general14::GENS_FROM_ONE.run(c, &[a[0].clone(), one])?;
    set(c, &a[0], "gens", gens)?;
    GENERATORS_FINISH.run(c, a)?;
    Ok(Some(Value::None))
}
fn native_generators(c: &Ctx<'_>, a: &[Value]) -> Result<Option<Value>> {
    use num_traits::ToPrimitive;
    if std::mem::size_of::<isize>() != 8 {
        return Ok(None);
    }
    // Select the source _gens before its first caller operation. Metadata
    // probing is callback-free; pause collection so it cannot run a finalizer.
    let mut entry = || {
        Ok(Value::Bool(
            c.host
                .record_protocol(Some(&a[0]), &GENERATOR_ENTRY_PROTOCOL)?
                && c.host.record_globals("sympy.polys.rings", &[])?,
        ))
    };
    if !matches!(
        c.host.closed_record_assembly(&mut entry)?,
        Some(Value::Bool(true))
    ) {
        return Ok(None);
    }
    let one = {
        let domain = attr::get(c, &a[0], "domain")?;
        attr::get(c, &domain, "one")?
    };
    // Do not repeat this getter on decline. Validate and assemble together,
    // with no collection or user callback between proofs and their uses.
    let mut assembled = || -> Result<Value> {
        // One owner-specific adapter crossing for the complete typed batch.
        // A decline resumes from the already completed first domain.one read.
        if let Some(result) = c.host.owner_service(
            &super::slim_po3_assembly::GENERATORS,
            &[a[0].clone(), one.clone()],
        ) {
            return result;
        }
        if !generator_protocol(c, &a[0])? {
            return Ok(Value::None);
        }
        let Some(count) = c.host.exact_integer(&attr::get(c, &a[0], "ngens")?)? else {
            return Ok(Value::None);
        };
        let Some(n) = count.to_big().to_usize() else {
            return Ok(Value::None);
        };
        let Some(coefficient_hash) = c.host.immutable_scalar_hash(&one, false)? else {
            return Ok(Value::None);
        };
        let Some(parent_hash) = c
            .host
            .immutable_scalar_hash(&attr::get(c, &a[0], "_hash")?, true)?
        else {
            return Ok(Value::None);
        };
        let Some((keys, hashes)) =
            super::slim_po3_assembly::generator_plan(n, coefficient_hash, parent_hash)
        else {
            return Ok(Value::None);
        };
        let fields = [("ring", a[0].clone())];
        let hash_values = hashes.into_iter().map(Value::int).collect::<Vec<_>>();
        let suffixes = [("_hash", hash_values.as_slice())];
        let batch = crate::object::record_protocol::DictBatch {
            protocol: &GENERATOR_ELEMENT_PROTOCOL,
            fields: &fields,
            keys: &keys,
            item: &one,
            suffixes: &suffixes,
            method: None,
        };
        let Some(gens) = c.host.record_batch(&batch)? else {
            return Ok(Value::None);
        };
        set(c, &a[0], "gens", gens.clone())?;
        // The proved generic parent/element setters and paused collection
        // expose no observer between these plain writes. Install cached hashes
        // in the batch, before publishing the tuple, without a boxed round-trip.
        let constructor = base::global_value(c, "sympy.polys.rings", "set", Value::Builtin("set"))?;
        let set_value =
            base::construct(c, &constructor, vec![attr::get(c, &a[0], "gens")?], vec![])?;
        set(c, &a[0], "_gens_set", set_value)?;
        Ok(Value::Bool(true))
    };
    if !matches!(
        c.host.closed_record_assembly(&mut assembled)?,
        Some(Value::Bool(true))
    ) {
        return generators_after_one(c, a, one);
    }
    GENERATOR_ONE.run(c, a)?;
    Ok(Some(Value::None))
}

/// One callback-free core construction region. Existing header fields stay
/// authoritative; every field about to be written must still be absent.
pub static CORE_ASSEMBLY_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &ring_general14::CLASS,
        ordinary_fields: &[
            "_hash", "ngens", "domain", "dtype", "zero_monom", "gens", "_gens_set", "_one",
        ],
        none_members: &[],
        forbidden_members: &[],
        instance_required: &["_hash", "ngens", "domain"],
        instance_excludes: &["_gens", "monomial_basis", "dtype", "zero_monom", "gens", "_gens_set", "_one"],
        methods: &[
            ("_gens", &ring_general14::POLYRING_GENS),
            ("monomial_basis", &ring_general14::POLYRING_MONOMIAL_BASIS),
            ("__hash__", &ring_general14::POLYRING_DUNDER_HASH),
        ],
        getters: &[("zero", &super::slim_po3_properties::ZERO)],
        builtin_members: &[],
        super_init: None,
    };

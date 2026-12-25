//! Shared-table operations of `sympy.physics.secondquant` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::ClassSpec;
use crate::object::{attr, list, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `__init__(self, n_max)`
pub static VARBOSONICBASIS_INIT: Op = Op::method(
    "VarBosonicBasis.__init__",
    "sympy.physics.secondquant.VarBosonicBasis.__init__",
    "VarBosonicBasis",
    &[pos("self", Ty::Any), pos("n_max", Ty::Any)],
    Ty::Any,
    varbosonicbasis_init,
)
.borrow_objects();

pub fn varbosonicbasis_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "n_max", a.value(1))?;
    attr::call(c, &this, "_build_states", vec![])?;
    Ok(Value::None)
}

/// `_build_states(self)`
pub static VARBOSONICBASIS_BUILD_STATES: Op = Op::method(
    "VarBosonicBasis._build_states",
    "sympy.physics.secondquant.VarBosonicBasis._build_states",
    "VarBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    varbosonicbasis_build_states,
)
.borrow_objects();

pub fn varbosonicbasis_build_states(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "basis", Value::Shared(list::new(vec![]).object()))?;
    let maximum = attr::get(c, &this, "n_max")?;
    let maximum = c.host.index_integer(&maximum)?;
    let mut i = bela_core::Integer::from(0);
    while i < maximum {
        let basis = attr::get(c, &this, "basis")?;
        let append = if list::of(&basis).is_none() {
            Some(attr::get(c, &basis, "append")?)
        } else {
            None
        };
        let constructor = c.host.module_value(
            "sympy.physics.secondquant",
            "FockStateBosonKet",
            Value::Class("FockStateBosonKet".into()),
        )?;
        let input = Value::Shared(list::new(vec![Value::Int(i.clone())]).object());
        let state = if matches!(constructor, Value::Class(_)) {
            let bound = crate::bind(
                &super::secondquant6::NEW,
                vec![
                    Value::str("FockStateBosonKet"),
                    Value::List(vec![Value::Int(i.clone())]),
                ],
                std::iter::empty::<(&str, Value)>(),
            )?;
            super::secondquant6::NEW.run(c, &bound)?
        } else {
            c.host.call_object(&constructor, vec![input])?
        };
        if let Some(append) = append {
            c.host.call_object(&append, vec![state])?;
        } else {
            attr::call(c, &basis, "append", vec![state])?;
        }
        i = i.add(&bela_core::Integer::from(1));
    }
    let basis = attr::get(c, &this, "basis")?;
    attr::set(
        c,
        &this,
        "n_basis",
        Value::int(slot::len(c, &basis)? as i64),
    )?;
    Ok(Value::None)
}

/// `__getitem__(self, i)`
pub static VARBOSONICBASIS_GETITEM: Op = Op::method(
    "VarBosonicBasis.__getitem__",
    "sympy.physics.secondquant.VarBosonicBasis.__getitem__",
    "VarBosonicBasis",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    varbosonicbasis_getitem,
)
.borrow_objects();

pub fn varbosonicbasis_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &a.value(0), "state", vec![a.value(1)])
}

/// `__len__(self)`
pub static VARBOSONICBASIS_LEN: Op = Op::method(
    "VarBosonicBasis.__len__",
    "sympy.physics.secondquant.VarBosonicBasis.__len__",
    "VarBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    varbosonicbasis_len,
)
.borrow_objects();

pub fn varbosonicbasis_len(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let basis = attr::get(c, &a.value(0), "basis")?;
    Ok(Value::int(slot::len(c, &basis)? as i64))
}

/// `__repr__(self)`
pub static VARBOSONICBASIS_REPR: Op = Op::method(
    "VarBosonicBasis.__repr__",
    "sympy.physics.secondquant.VarBosonicBasis.__repr__",
    "VarBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    varbosonicbasis_repr,
)
.borrow_objects();

pub fn varbosonicbasis_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let basis = attr::get(c, &a.value(0), "basis")?;
    Ok(Value::str(&c.host.repr(&basis)?))
}

/// `index(self, state)`
pub static VARBOSONICBASIS_INDEX: Op = Op::method(
    "VarBosonicBasis.index",
    "sympy.physics.secondquant.VarBosonicBasis.index",
    "VarBosonicBasis",
    &[pos("self", Ty::Any), pos("state", Ty::Any)],
    Ty::Any,
    varbosonicbasis_index,
)
.borrow_objects();

pub fn varbosonicbasis_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let basis = attr::get(c, &a.value(0), "basis")?;
    attr::call(c, &basis, "index", vec![a.value(1)])
}

/// `state(self, i)`
pub static VARBOSONICBASIS_STATE: Op = Op::method(
    "VarBosonicBasis.state",
    "sympy.physics.secondquant.VarBosonicBasis.state",
    "VarBosonicBasis",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    varbosonicbasis_state,
)
.borrow_objects();

pub fn varbosonicbasis_state(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let basis = attr::get(c, &a.value(0), "basis")?;
    slot::get_item(c, &basis, &a.value(1))
}

crate::register_ops! {
    VARBOSONICBASIS_INIT,
    VARBOSONICBASIS_BUILD_STATES,
    VARBOSONICBASIS_GETITEM,
    VARBOSONICBASIS_LEN,
    VARBOSONICBASIS_REPR,
    VARBOSONICBASIS_INDEX,
    VARBOSONICBASIS_STATE,
    FIXEDBOSONICBASIS_INIT,
    FIXEDBOSONICBASIS_BUILD_PARTICLE_LOCATIONS,
    FIXEDBOSONICBASIS_BUILD_STATES,
    FIXEDBOSONICBASIS_GETITEM,
    FIXEDBOSONICBASIS_LEN,
    FIXEDBOSONICBASIS_REPR,
    FIXEDBOSONICBASIS_INDEX,
    FIXEDBOSONICBASIS_STATE,
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.secondquant.VarBosonicBasis",
    name: "VarBosonicBasis",
    module: "sympy.physics.secondquant",
    properties: &[],
    methods: &[
        &VARBOSONICBASIS_INIT,
        &VARBOSONICBASIS_BUILD_STATES,
        &VARBOSONICBASIS_GETITEM,
        &VARBOSONICBASIS_LEN,
        &VARBOSONICBASIS_REPR,
        &VARBOSONICBASIS_INDEX,
        &VARBOSONICBASIS_STATE,
    ],
};

/// `__init__(self, n_particles, n_levels)`
pub static FIXEDBOSONICBASIS_INIT: Op = Op::method(
    "FixedBosonicBasis.__init__",
    "sympy.physics.secondquant.FixedBosonicBasis.__init__",
    "FixedBosonicBasis",
    &[
        pos("self", Ty::Any),
        pos("n_particles", Ty::Any),
        pos("n_levels", Ty::Any),
    ],
    Ty::Any,
    fixedbosonicbasis_init,
)
.borrow_objects();

pub fn fixedbosonicbasis_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "n_particles", a.value(1))?;
    attr::set(c, &this, "n_levels", a.value(2))?;
    attr::call(c, &this, "_build_particle_locations", vec![])?;
    attr::call(c, &this, "_build_states", vec![])?;
    Ok(Value::None)
}

/// `_build_particle_locations(self)`
pub static FIXEDBOSONICBASIS_BUILD_PARTICLE_LOCATIONS: Op = Op::method(
    "FixedBosonicBasis._build_particle_locations",
    "sympy.physics.secondquant.FixedBosonicBasis._build_particle_locations",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_build_particle_locations,
)
.borrow_objects();

pub fn fixedbosonicbasis_build_particle_locations(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let particles = c.host.index_integer(&attr::get(c, &this, "n_particles")?)?;
    let levels = attr::get(c, &this, "n_levels")?;
    // Exact builtin tuple/scalar storage needs no runtime formatting. Keeping
    // its errors in the shared kernel also preserves their class when a C
    // call reaches a hosted receiver. Nonbuiltin members retain their hooks.
    let levels = if c.host.exact_tuple_items(&levels)?.is_some() {
        match c.host.scalar_sequence(&levels)? {
            Some(items) => Value::Tuple(items),
            None => levels,
        }
    } else {
        levels
    };
    // `%i` formats the loop bound before eval constructs range; it is not
    // range(n_levels), and in particular accepts a floating-point bound.
    let level_text = if matches!(levels, Value::Foreign(_)) {
        let formatted =
            c.host
                .call_method_preserving(&Value::str("%i"), "__mod__", vec![levels], vec![])?;
        c.host
            .str_arg(&formatted)
            .expect("str formatting returns str")
    } else {
        let (argument, supplied) = if let Value::Tuple(items) = &levels {
            let first = items.first().ok_or_else(|| {
                bela_core::Error::Type("not enough arguments for format string (got 0)".into())
            })?;
            (first, items.len())
        } else {
            (&levels, 1)
        };
        if !matches!(
            argument,
            Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::Expr(_)
        ) {
            return Err(bela_core::Error::Type(format!(
                "%d format: a real number is required, not {}",
                c.host.type_name(argument)
            ))
            .into());
        }
        let number = c.host.int(argument)?;
        if supplied > 1 {
            return Err(bela_core::Error::Type(format!(
                "not all arguments converted during string formatting (required 1, got {supplied})"
            ))
            .into());
        }
        number.to_string()
    };
    let levels = if level_text.starts_with('-') {
        0
    } else {
        level_text.parse::<i64>().map_err(|_| {
            bela_core::Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?
    };
    let count = if particles < bela_core::Integer::from(0) {
        0
    } else {
        particles.to_i64().ok_or_else(|| {
            bela_core::Error::Overflow("Python int too large to convert to C ssize_t".into())
        })? as usize
    };
    fn visit(levels: i64, count: usize, prefix: &mut Vec<Value>, out: &mut Vec<Value>) {
        if prefix.len() == count {
            out.push(Value::Tuple(prefix.clone()));
            return;
        }
        for index in 0..levels {
            prefix.push(Value::int(index));
            visit(index + 1, count, prefix, out);
            prefix.pop();
        }
    }
    let mut locations = Vec::new();
    if count == 0 {
        for _ in 0..levels {
            locations.push(Value::Tuple(vec![]));
        }
    } else {
        visit(levels, count, &mut Vec::new(), &mut locations);
    }
    // eval of `(i0)` yields integers, not 1-tuples. The subsequent source
    // condition reads n_particles again, so respect mutations by coercion hooks.
    if count == 1 {
        locations = locations
            .into_iter()
            .map(|v| {
                if let Value::Tuple(mut items) = v {
                    items.remove(0)
                } else {
                    unreachable!()
                }
            })
            .collect();
    }
    if crate::object::compare::equal(c, &attr::get(c, &this, "n_particles")?, &Value::int(1))? {
        locations = locations
            .into_iter()
            .map(|v| Value::Tuple(vec![v]))
            .collect();
    }
    attr::set(
        c,
        &this,
        "particle_locations",
        Value::Shared(list::new(locations).object()),
    )?;
    Ok(Value::None)
}

/// `_build_states(self)`
pub static FIXEDBOSONICBASIS_BUILD_STATES: Op = Op::method(
    "FixedBosonicBasis._build_states",
    "sympy.physics.secondquant.FixedBosonicBasis._build_states",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_build_states,
)
.borrow_objects();

pub fn fixedbosonicbasis_build_states(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "basis", Value::Shared(list::new(vec![]).object()))?;
    let locations = c.host.adopt(&attr::get(c, &this, "particle_locations")?)?;
    let it = crate::object::iter::of(c, &locations)?;
    while let Some(indices) = c.host.next_item(&it)? {
        let levels = attr::get(c, &this, "n_levels")?;
        // Source multiplies n_levels * [0]. An exact tuple has no caller
        // multiplication override, so the builtin error is adapter-independent.
        if c.host.exact_tuple_items(&levels)?.is_some() {
            return Err(bela_core::Error::Type(
                "can't multiply sequence by non-int of type 'list'".into(),
            )
            .into());
        }
        let occupations = if matches!(levels, Value::Foreign(_)) {
            c.host
                .binary_object("*", &levels, &Value::List(vec![Value::int(0)]))?
                .ok_or_else(|| bela_core::Error::Unsupported("sequence multiplication".into()))?
        } else {
            let count = c.host.index_integer(&levels).map_err(|_| {
                bela_core::Error::Type(format!(
                    "can't multiply sequence by non-int of type '{}'",
                    if matches!(
                        levels,
                        Value::Tuple(_) | Value::Str(_) | Value::Bytes(_) | Value::List(_)
                    ) || list::of(&levels).is_some()
                    {
                        "list".into()
                    } else {
                        c.host.type_name(&levels)
                    }
                ))
            })?;
            let count = count
                .to_i64()
                .ok_or_else(|| {
                    bela_core::Error::Overflow(
                        "cannot fit 'int' into an index-sized integer".into(),
                    )
                })?
                .max(0) as usize;
            Value::Shared(list::new(vec![Value::int(0); count]).object())
        };
        let indices = c.host.adopt(&indices)?;
        let levels = crate::object::iter::of(c, &indices)?;
        while let Some(level) = c.host.next_item(&levels)? {
            let value = slot::get_item(c, &occupations, &level)?;
            let value = if c.host.primitive_arithmetic_value(&value)?.is_some()
                || matches!(value, Value::Expr(_))
                || c.host.scalar_slot_is_default(
                    &value,
                    &Value::Class("Basic".into()),
                    "__iadd__",
                )? {
                crate::raw_ops::binary(c, crate::Arith::Add, &value, &Value::int(1))?
            } else {
                c.host
                    .call_function("operator", "iadd", vec![value, Value::int(1)], vec![])?
            };
            slot::set_item(c, &occupations, level, value)?;
        }
        let basis = attr::get(c, &this, "basis")?;
        let append = if list::of(&basis).is_none() {
            Some(attr::get(c, &basis, "append")?)
        } else {
            None
        };
        let constructor = c.host.module_value(
            "sympy.physics.secondquant",
            "FockStateBosonKet",
            Value::Class("FockStateBosonKet".into()),
        )?;
        let state = if matches!(constructor, Value::Class(_)) {
            let iterator = crate::object::iter::of(c, &occupations)?;
            let mut values = Vec::new();
            while let Some(value) = c.host.next_item(&iterator)? {
                values.push(value);
            }
            let args = crate::bind(
                &super::secondquant6::NEW,
                vec![Value::str("FockStateBosonKet"), Value::List(values)],
                std::iter::empty::<(&str, Value)>(),
            )?;
            super::secondquant6::NEW.run(c, &args)?
        } else {
            c.host.call_object(&constructor, vec![occupations])?
        };
        if let Some(append) = append {
            c.host.call_object(&append, vec![state])?;
        } else {
            attr::call(c, &basis, "append", vec![state])?;
        }
    }
    let basis = attr::get(c, &this, "basis")?;
    attr::set(
        c,
        &this,
        "n_basis",
        Value::int(slot::len(c, &basis)? as i64),
    )?;
    Ok(Value::None)
}

/// `__getitem__(self, i)`
pub static FIXEDBOSONICBASIS_GETITEM: Op = Op::method(
    "FixedBosonicBasis.__getitem__",
    "sympy.physics.secondquant.FixedBosonicBasis.__getitem__",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_getitem,
)
.borrow_objects();

pub fn fixedbosonicbasis_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    varbosonicbasis_getitem(c, a)
}

/// `__len__(self)`
pub static FIXEDBOSONICBASIS_LEN: Op = Op::method(
    "FixedBosonicBasis.__len__",
    "sympy.physics.secondquant.FixedBosonicBasis.__len__",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_len,
)
.borrow_objects();

pub fn fixedbosonicbasis_len(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    varbosonicbasis_len(c, a)
}

/// `__repr__(self)`
pub static FIXEDBOSONICBASIS_REPR: Op = Op::method(
    "FixedBosonicBasis.__repr__",
    "sympy.physics.secondquant.FixedBosonicBasis.__repr__",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_repr,
)
.borrow_objects();

pub fn fixedbosonicbasis_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    varbosonicbasis_repr(c, a)
}

/// `index(self, state)`
pub static FIXEDBOSONICBASIS_INDEX: Op = Op::method(
    "FixedBosonicBasis.index",
    "sympy.physics.secondquant.FixedBosonicBasis.index",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any), pos("state", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_index,
)
.borrow_objects();

pub fn fixedbosonicbasis_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    varbosonicbasis_index(c, a)
}

/// `state(self, i)`
pub static FIXEDBOSONICBASIS_STATE: Op = Op::method(
    "FixedBosonicBasis.state",
    "sympy.physics.secondquant.FixedBosonicBasis.state",
    "FixedBosonicBasis",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    fixedbosonicbasis_state,
)
.borrow_objects();

pub fn fixedbosonicbasis_state(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    varbosonicbasis_state(c, a)
}

pub static FIXED_CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.secondquant.FixedBosonicBasis",
    name: "FixedBosonicBasis",
    module: "sympy.physics.secondquant",
    properties: &[],
    methods: &[
        &FIXEDBOSONICBASIS_INIT,
        &FIXEDBOSONICBASIS_BUILD_PARTICLE_LOCATIONS,
        &FIXEDBOSONICBASIS_BUILD_STATES,
        &FIXEDBOSONICBASIS_GETITEM,
        &FIXEDBOSONICBASIS_LEN,
        &FIXEDBOSONICBASIS_REPR,
        &FIXEDBOSONICBASIS_INDEX,
        &FIXEDBOSONICBASIS_STATE,
    ],
};

pub static BASE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.secondquant.BosonicBasis",
    name: "BosonicBasis",
    module: "sympy.physics.secondquant",
    properties: &[],
    methods: &[],
};
pub static FIXED_SHAPE: crate::object::class::Shape = crate::object::class::Shape {
    class: &FIXED_CLASS,
    mro: &[&BASE_CLASS],
    layout: crate::object::class::Layout::Dict,
};
crate::register_classes! { BASE_CLASS, CLASS, FIXED_CLASS, }
crate::register_shapes! { FIXED_SHAPE, }

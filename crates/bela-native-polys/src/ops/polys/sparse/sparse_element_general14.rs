//! General dict-subclass ownership for sparse polynomial elements.
//!
//! The dictionary and the ordinary `ring` field are the only mutable source
//! state. Mathematical consumers take a transient coefficient snapshot.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{
    attr,
    class::{ClassSpec, Layout, Property, Shape},
    instance, iter,
};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    rings::{SPoly, big::BigPoly},
};

/// Scaffolded by just new-op --class sympy.polys.rings.PolyElement.
pub static POLYELEMENT_DUNDER_INIT: Op = Op::method(
    "PolyElement.__init__",
    "sympy.polys.rings.PolyElement.__init__",
    "PolyElement",
    &[
        pos("self", Ty::Any),
        pos("ring", Ty::Any),
        pos("init", Ty::Any),
    ],
    Ty::Any,
    initialize,
)
.with_object_program(&INITIALIZE_PROGRAM)
.borrow_objects();
pub static INITIALIZE_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 3,
        locals: 0,
        body: &[
            // super().__init__(init) precedes ring assignment, including errors.
            S::CallSuper {
                defined_in: &CLASS,
                receiver: 0,
                method: "__init__",
                arguments: &[2],
            },
            S::SetAttribute(E::Argument(0), "ring", E::Argument(1)),
        ],
    }
};
pub fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    INITIALIZE_PROGRAM.run(c, &[a.value(0), a.value(1), a.value(2)])
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.rings.PolyElement",
    name: "PolyElement",
    module: "sympy.polys.rings",
    properties: &[
        Property {
            name: "is_generator",
            get: property_is_generator,
            set: None,
        },
        Property {
            name: "is_ground",
            get: property_is_ground,
            set: None,
        },
        Property {
            name: "is_monomial",
            get: property_is_monomial,
            set: None,
        },
        Property {
            name: "is_term",
            get: property_is_term,
            set: None,
        },
        Property {
            name: "is_negative",
            get: property_is_negative,
            set: None,
        },
        Property {
            name: "is_positive",
            get: property_is_positive,
            set: None,
        },
        Property {
            name: "is_nonnegative",
            get: property_is_nonnegative,
            set: None,
        },
        Property {
            name: "is_nonpositive",
            get: property_is_nonpositive,
            set: None,
        },
        Property {
            name: "is_zero",
            get: property_is_zero,
            set: None,
        },
        Property {
            name: "is_one",
            get: property_is_one,
            set: None,
        },
        Property {
            name: "is_monic",
            get: property_is_monic,
            set: None,
        },
        Property {
            name: "is_primitive",
            get: property_is_primitive,
            set: None,
        },
        Property {
            name: "is_linear",
            get: property_is_linear,
            set: None,
        },
        Property {
            name: "is_quadratic",
            get: property_is_quadratic,
            set: None,
        },
        Property {
            name: "is_squarefree",
            get: property_is_squarefree,
            set: None,
        },
        Property {
            name: "is_irreducible",
            get: property_is_irreducible,
            set: None,
        },
        Property {
            name: "is_cyclotomic",
            get: property_is_cyclotomic,
            set: None,
        },
        Property {
            name: "LC",
            get: property_lc,
            set: None,
        },
        Property {
            name: "LM",
            get: property_lm,
            set: None,
        },
        Property {
            name: "LT",
            get: property_lt,
            set: None,
        },
    ],
    methods: &[
        &POLYELEMENT_DUNDER_INIT,
        &super::sparse_power22::POLYELEMENT_DUNDER_POW,
        &super::sparse_power22::POW_GENERIC,
        &super::sparse_power22::POW_MULTINOMIAL,
        &super::sparse_square22::POLYELEMENT_SQUARE,
        &super::sparse_imul22::POLYELEMENT_IMUL_NUM,
        &super::sparse_add22::POLYELEMENT_DUNDER_ADD,
        &super::sparse_add22::POLYELEMENT_DUNDER_RADD,
        &super::sparse_mul22::POLYELEMENT_DUNDER_MUL,
        &super::sparse_mul22::POLYELEMENT_DUNDER_RMUL,
        &super::sparse_degree43::POLYELEMENT_DEGREE,
        &super::sparse_degree43::POLYELEMENT_TAIL_DEGREE,
        &super::sparse_degrees44::POLYELEMENT_DEGREES,
        &super::sparse_degrees44::POLYELEMENT_TAIL_DEGREES,
        &super::sparse_leading41::POLYELEMENT_COEFF,
        &super::sparse_leading41::POLYELEMENT_LEADING_MONOM,
        &super::sparse_leading41::POLYELEMENT_LEADING_TERM,
        &super::sparse_views40::POLYELEMENT_AS_EXPR,
        &super::sparse_scalar39::POLYELEMENT_CONTENT,
        &super::sparse_ground55::POLYELEMENT_DUNDER_NEG,
        &super::sparse_ground55::POLYELEMENT_MUL_GROUND,
        &super::sparse_ground55::POLYELEMENT_QUO_GROUND,
        &super::sparse_ground55::POLYELEMENT_MONIC,
        &super::sparse_ground55::POLYELEMENT_PRIMITIVE,
        &super::sparse_ground55::POLYELEMENT_EXTRACT_GROUND,
        &super::sparse_scalar39::POLYELEMENT_NORM,
        &super::sparse_scalar39::POLYELEMENT_MAX_NORM,
        &super::sparse_scalar39::POLYELEMENT_L1_NORM,
        &super::sparse_scalar39::POLYELEMENT_CANONICAL_UNIT,
        &super::sparse_checks38::POLYELEMENT_CHECK,
        &super::sparse_checks38::POLYELEMENT_CLEAR_DENOMS,
        &super::sparse_checks38::POLYELEMENT_ALMOSTEQ,
        &POLYELEMENT_DUNDER_EQ,
        &POLYELEMENT_DUNDER_NE,
        &POLYELEMENT_NEW,
        &POLYELEMENT_DUNDER_GETNEWARGS,
        &POLYELEMENT_TO_DICT,
        &super::sparse_conversion30::POLYELEMENT_AS_EXPR_DICT,
        &super::sparse_conversion30::POLYELEMENT_TO_DENSE,
        &POLYELEMENT_STRIP_ZERO,
        &super::sparse_remainder56::POLYELEMENT_TRUNC_GROUND,
        &super::sparse_remainder56::POLYELEMENT_REM_GROUND,
        &POLYELEMENT_ITERMONOMS,
        &POLYELEMENT_ITERCOEFFS,
        &POLYELEMENT_ITERTERMS,
        &POLYELEMENT_SORT_KEY,
        &POLYELEMENT_SORTED,
        &POLYELEMENT_TERMS,
        &POLYELEMENT_COEFFS,
        &POLYELEMENT_MONOMS,
        &POLYELEMENT_GET_COEFF,
        &POLYELEMENT_CONST,
        &POLYELEMENT_LEADING_EXPV,
        &POLYELEMENT_CMP,
        &POLYELEMENT_DUNDER_LT,
        &POLYELEMENT_DUNDER_LE,
        &POLYELEMENT_DUNDER_GT,
        &POLYELEMENT_DUNDER_GE,
        &POLYELEMENT_DUNDER_HASH,
        &POLYELEMENT_COPY,
        &POLYELEMENT_PARENT,
        &POLYELEMENT_DUNDER_POS,
        &POLYELEMENT_LISTCOEFFS,
        &POLYELEMENT_LISTMONOMS,
        &POLYELEMENT_LISTTERMS,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::DictSubclass,
    mro: &[
        &super::domain_element_object9::CLASS,
        &super::sparse_printing38::CLASS,
        &super::builtin_dict22::CLASS,
    ],
};
// The shape can be exercised independently while public method migration is
// assembled. Public operation/class registration follows with that family.
crate::register_shapes! { SHAPE, }
// The native shape is available independently of the remaining canonical
// Python adapter cutover. Its source properties use the shared property API.
crate::register_classes! { CLASS, }

/// Reify only a general PolyElement owner, never a fake object selected by
/// attributes or a second mutable polynomial store. Inherited user classes
/// retain their general class identity and execute live field/item lookups.
pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<(Dom, Coef)>> {
    Ok(snapshot_owned(c, value)?.map(|value| match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let element = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            (element.dom.clone(), element.coef.clone())
        }
        _ => unreachable!("polynomial snapshot"),
    }))
}

// A bounded derived memo for *transport*, not a second coefficient store.
// `items()` has already run before this is entered. Only an exact built-in
// view backed by a revision-watched dict can hit, and only a previously proven
// immutable graph of exact integer tuples/integers is retained. Parent fields,
// domains, method lookup and all callbacks are still evaluated on every read.
mod integer_items_projection {
    use super::*;
    use std::{
        collections::VecDeque,
        sync::{Mutex, OnceLock},
    };
    use bela_core::Integer;
    pub(super) struct Projection {
        pub rows: Vec<(Vec<Integer>, Integer)>,
        // Domain-independent literal transport, not a mathematical parent or
        // coefficient cache. A revision change discards both representations.
        pub powers: Option<Vec<Vec<usize>>>,
    }
    type Data = Arc<Projection>;
    type Stamp = (u64, u64);
    static CACHE: OnceLock<Mutex<VecDeque<(Stamp, Data)>>> = OnceLock::new();
    fn cache() -> &'static Mutex<VecDeque<(Stamp, Data)>> {
        CACHE.get_or_init(Default::default)
    }
    fn small(data: &[(Vec<Integer>, Integer)]) -> bool {
        let mut bytes = 0u64;
        if data.len() > 128 {
            return false;
        }
        for (key, value) in data {
            bytes += 56 + (key.len() as u64) * 24;
            for integer in key.iter().chain(std::iter::once(value)) {
                if let Integer::Big(integer) = integer {
                    bytes = bytes.saturating_add(integer.bits() / 8 + 1);
                }
            }
            if bytes > 32768 {
                return false;
            }
        }
        true
    }
    pub(super) fn read(c: &Ctx<'_>, items: &Value) -> Result<Option<Data>> {
        let stamp = c.host.mapping_items_revision(items)?;
        if let Some(stamp) = stamp {
            let found = cache()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .find(|(candidate, _)| *candidate == stamp)
                .map(|(_, data)| data.clone());
            if found.is_some() {
                return Ok(found);
            }
        }
        let Some(data) = c.host.integer_tuple_mapping_items(items)? else {
            return Ok(None);
        };
        let powers = machine_integer_powers(&data);
        let data = Arc::new(Projection { rows: data, powers });
        if let Some(stamp) = stamp {
            // Allocation during transport may reenter callers; don't publish a
            // stale projection if any mutation happened while decoding.
            if small(&data.rows) && c.host.mapping_items_revision(items)? == Some(stamp) {
                let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
                cache.retain(|(old, _)| old.0 != stamp.0);
                if cache.len() == 128 {
                    cache.pop_front();
                }
                cache.push_back((stamp, data.clone()));
            }
        }
        Ok(Some(data))
    }
}

/// An escaping projection must retain its source owner, not only a weak
/// registry association that dies before Value::element can capture it.
pub fn snapshot_owned(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    let shared = match value {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.general_instance(value)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let source = Value::Shared(shared);
    let Some(state) = instance::of(&source) else {
        return Ok(None);
    };
    if !std::ptr::eq(instance::spec(&state)?, &CLASS) {
        return Ok(None);
    }
    let parent = attr::get(c, value, "ring")?;
    let owner = match &parent {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.general_instance(&parent)?,
    };
    let parent = owner
        .as_ref()
        .map(|owner| Value::Shared(owner.clone()))
        .unwrap_or(parent);
    let Some((ring, false)) = c.poly_ring(&parent)? else {
        return Err(bela_core::Error::Type("expected a polynomial ring".into()).into());
    };
    let items = attr::call(c, value, "items", vec![])?;
    // Bulk transport is legal only for a closed graph of language integers:
    // no indexing/coercion/iteration callbacks can interleave with this loop.
    // Every other items result retains the live, one-item-at-a-time protocol.
    let closed = if matches!(&ring.dom, Dom::ZZ | Dom::QQ) {
        integer_items_projection::read(c, &items)?
    } else {
        None
    };
    if let Some(closed) = &closed
        && let Some(powers) = &closed.powers
    {
        let coefficient = machine_integer_polynomial(c, &ring, powers, &closed.rows)?;
        return Ok(Some(Value::Elem(Arc::new(crate::Element {
            rational_source: Default::default(),
            parent: owner,
            dom: Dom::Poly(ring),
            coef: coefficient,
        }))));
    }
    let mut terms = Vec::new();
    if let Some(closed) = closed {
        for (exponents, coefficient) in closed.rows.iter() {
            terms.push((
                exponents.clone(),
                crate::elements::convert(c, &Value::Int(coefficient.clone()), &ring.dom)?,
            ));
        }
    } else {
        let iterator = iter::of(c, &items)?;
        while let Some(item) = next(c, &iterator)? {
            let pair = unpack_pair(c, &item)?;
            let integers = match &pair[0] {
                Value::Tuple(items) => items
                    .iter()
                    .map(|item| match item {
                        Value::Int(integer) => Some(integer.clone()),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>(),
                Value::Foreign(_) => c.host.exact_integer_tuple(&pair[0])?,
                _ => None,
            };
            let mut exponents = Vec::new();
            if let Some(integers) = integers {
                exponents.extend(integers);
            } else if let Some(powers) = iter::exact_tuple_items(c, &pair[0])? {
                for power in powers {
                    exponents.push(c.host.index_integer(&power)?);
                }
            } else {
                let powers = iter::of(c, &pair[0])?;
                while let Some(power) = next(c, &powers)? {
                    exponents.push(c.host.index_integer(&power)?);
                }
            }
            // Exact language integers have no coercion hooks. Preserve the full
            // conversion protocol for subclasses and every other coefficient.
            let integer = if matches!(&ring.dom, Dom::ZZ | Dom::QQ)
                && matches!(&pair[1], Value::Foreign(_))
            {
                c.host.exact_integer(&pair[1])?.map(Value::Int)
            } else {
                None
            };
            let coefficient =
                crate::elements::convert(c, integer.as_ref().unwrap_or(&pair[1]), &ring.dom)?;
            terms.push((exponents, coefficient));
        }
    }
    use num_traits::ToPrimitive;
    let small = terms
        .iter()
        .map(|(m, c)| {
            Some((
                m.iter()
                    .map(|e| match e {
                        bela_core::Integer::Small(e) => usize::try_from(*e).ok(),
                        bela_core::Integer::Big(e) => e.to_usize(),
                    })
                    .collect::<Option<Vec<_>>>()?,
                c.clone(),
            ))
        })
        .collect::<Option<Vec<_>>>();
    let coefficient = if let Some(terms) = small {
        Coef::Poly(Arc::new(SPoly {
            ring: ring.clone(),
            terms: terms.into_iter().collect(),
        }))
    } else {
        Coef::BigPoly(Arc::new(BigPoly {
            ring: ring.clone(),
            terms: terms
                .into_iter()
                .map(|(exponents, coefficient)| {
                    (
                        exponents
                            .into_iter()
                            .map(|integer| integer.to_big())
                            .collect(),
                        coefficient,
                    )
                })
                .collect(),
        }))
    };
    Ok(Some(Value::Elem(Arc::new(crate::Element {
        rational_source: Default::default(),
        parent: owner,
        dom: Dom::Poly(ring),
        coef: coefficient,
    }))))
}

/// Closed ZZ/QQ integer graphs have no runtime hooks. Decode machine powers
/// directly, without cloning the integer graph and then cloning coefficients
/// into a second intermediate term vector. Wide/negative powers still use the
/// established BigPoly path; never truncate them or normalize source keys.
fn machine_integer_powers(
    rows: &[(Vec<bela_core::Integer>, bela_core::Integer)],
) -> Option<Vec<Vec<usize>>> {
    use num_traits::ToPrimitive;
    rows.iter()
        .map(|(powers, _)| {
            powers
                .iter()
                .map(|power| match power {
                    bela_core::Integer::Small(power) => usize::try_from(*power).ok(),
                    bela_core::Integer::Big(power) => power.to_usize(),
                })
                .collect::<Option<Vec<_>>>()
        })
        .collect()
}

fn machine_integer_polynomial(
    c: &Ctx<'_>,
    ring: &Arc<bela_polys::rings::PolyRing>,
    powers: &[Vec<usize>],
    rows: &[(Vec<bela_core::Integer>, bela_core::Integer)],
) -> Result<Coef> {
    let terms = powers
        .iter()
        .zip(rows)
        .map(|(powers, (_, coefficient))| {
            let coefficient =
                crate::elements::convert(c, &Value::Int(coefficient.clone()), &ring.dom)?;
            Ok((powers.clone(), coefficient))
        })
        .collect::<Result<_>>()?;
    Ok(Coef::Poly(Arc::new(SPoly {
        ring: ring.clone(),
        terms,
    })))
}

pub fn unpack_pair(c: &Ctx<'_>, item: &Value) -> Result<[Value; 2]> {
    if let Some(values) = iter::exact_tuple_items(c, item)? {
        let count = values.len();
        return values.try_into().map_err(|_| {
            bela_core::Error::InvalidArgument(if count < 2 {
                format!("not enough values to unpack (expected 2, got {count})")
            } else {
                "too many values to unpack (expected 2)".into()
            })
            .into()
        });
    }
    let iterator = iter::of(c, item)?;
    let mut values = Vec::new();
    for count in 0..2 {
        values.push(next(c, &iterator)?.ok_or_else(|| {
            bela_core::Error::InvalidArgument(format!(
                "not enough values to unpack (expected 2, got {count})"
            ))
        })?);
    }
    if next(c, &iterator)?.is_some() {
        return Err(bela_core::Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        )
        .into());
    }
    Ok(values.try_into().expect("two unpacked values"))
}

pub fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(it),
    }
}

/// `new(self, init)`
pub static POLYELEMENT_NEW: Op = Op::method(
    "PolyElement.new",
    "sympy.polys.rings.PolyElement.new",
    "PolyElement",
    &[pos("self", Ty::Any), pos("init", Ty::Any)],
    Ty::Any,
    polyelement_new,
)
.with_object_program(&NEW_PROGRAM)
.borrow_objects();

pub static NEW_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 2,
        locals: 0,
        body: &[S::Return(E::Call(
            &E::Attribute(&E::Argument(0), "__class__"),
            &[E::Attribute(&E::Argument(0), "ring"), E::Argument(1)],
        ))],
    }
};
pub fn polyelement_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    NEW_PROGRAM.run(c, &[a.value(0), a.value(1)])
}

/// `__getnewargs__(self)`
pub static POLYELEMENT_DUNDER_GETNEWARGS: Op = Op::method(
    "PolyElement.__getnewargs__",
    "sympy.polys.rings.PolyElement.__getnewargs__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_dunder_getnewargs,
)
.borrow_objects();

pub fn polyelement_dunder_getnewargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ring = attr::get(c, &this, "ring")?;
    let constructor = source_builtin(c, "list")?;
    let terms = attr::call(c, &this, "iterterms", vec![])?;
    let terms = apply_builtin(c, constructor, "list", terms, |c, terms| {
        Ok(Value::Shared(
            crate::object::list::new(iter::items(c, &terms)?).object(),
        ))
    })?;
    Ok(Value::Tuple(vec![ring, terms]))
}

/// `to_dict(self)`
pub static POLYELEMENT_TO_DICT: Op = Op::method(
    "PolyElement.to_dict",
    "sympy.polys.rings.PolyElement.to_dict",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_to_dict,
)
.borrow_objects();

pub fn polyelement_to_dict(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor =
        crate::object::base::global_value(c, "sympy.polys.rings", "dict", Value::Builtin("dict"))?;
    if matches!(constructor, Value::Builtin("dict")) {
        let result =
            Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
        crate::object::init::builtin_init(c, &result, &[a.value(0)], &[])?;
        return Ok(result);
    }
    crate::object::base::construct(c, &constructor, vec![a.value(0)], vec![])
}

/// `strip_zero(self)`
pub static POLYELEMENT_STRIP_ZERO: Op = Op::method(
    "PolyElement.strip_zero",
    "sympy.polys.rings.PolyElement.strip_zero",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_strip_zero,
)
.borrow_objects();

pub fn polyelement_strip_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = source_owner(c, a.value(0))?;
    let constructor = source_builtin(c, "list")?;
    let items = attr::call(c, &this, "items", vec![])?;
    let copied = apply_builtin(c, constructor, "list", items, |c, items| {
        Ok(Value::Shared(
            crate::object::list::new(iter::items(c, &items)?).object(),
        ))
    })?;
    let iterator = iter::of(c, &copied)?;
    while let Some(pair) = next(c, &iterator)? {
        let pair = unpack_pair(c, &pair)?;
        if !c.host.truthy(&pair[1])? {
            crate::object::slot::del_item(c, &this, &pair[0])?;
        }
    }
    Ok(Value::None)
}

/// `itermonoms(self)`
pub static POLYELEMENT_ITERMONOMS: Op = Op::method(
    "PolyElement.itermonoms",
    "sympy.polys.rings.PolyElement.itermonoms",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_itermonoms,
)
.borrow_objects();

pub fn polyelement_itermonoms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_iterator(c, &a.value(0), "keys")
}

/// `itercoeffs(self)`
pub static POLYELEMENT_ITERCOEFFS: Op = Op::method(
    "PolyElement.itercoeffs",
    "sympy.polys.rings.PolyElement.itercoeffs",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_itercoeffs,
)
.borrow_objects();

pub fn polyelement_itercoeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_iterator(c, &a.value(0), "values")
}

/// `iterterms(self)`
pub static POLYELEMENT_ITERTERMS: Op = Op::method(
    "PolyElement.iterterms",
    "sympy.polys.rings.PolyElement.iterterms",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_iterterms,
)
.borrow_objects();

pub fn polyelement_iterterms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_iterator(c, &a.value(0), "items")
}

pub fn source_builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    crate::object::base::global_value(c, "sympy.polys.rings", name, Value::Builtin(name))
}

pub fn apply_builtin(
    c: &Ctx<'_>,
    function: Value,
    name: &'static str,
    argument: Value,
    native: impl FnOnce(&Ctx<'_>, Value) -> Result<Value>,
) -> Result<Value> {
    if matches!(function, Value::Builtin(actual) if actual == name) {
        native(c, argument)
    } else {
        crate::object::base::construct(c, &function, vec![argument], vec![])
    }
}

pub fn source_iterator(c: &Ctx<'_>, this: &Value, method: &str) -> Result<Value> {
    let function = source_builtin(c, "iter")?;
    let owner = source_owner(c, this.clone())?;
    let values = attr::call(c, &owner, method, vec![])?;
    apply_builtin(c, function, "iter", values, |c, values| {
        iter::of(c, &values)
    })
}

/// `sort_key(self)`
pub static POLYELEMENT_SORT_KEY: Op = Op::method(
    "PolyElement.sort_key",
    "sympy.polys.rings.PolyElement.sort_key",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_sort_key,
)
.borrow_objects();

pub fn polyelement_sort_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = source_owner(c, a.value(0))?;
    let function = source_builtin(c, "len")?;
    let length = apply_builtin(c, function, "len", this.clone(), |c, this| {
        Ok(Value::int(c.host.sequence_len(&this)? as i64))
    })?;
    let terms = attr::call(c, &this, "terms", vec![])?;
    Ok(Value::Tuple(vec![length, terms]))
}

/// `copy(self)`
pub static POLYELEMENT_COPY: Op = Op::method(
    "PolyElement.copy",
    "sympy.polys.rings.PolyElement.copy",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_copy,
)
.borrow_objects();

pub fn polyelement_copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &a.value(0), "new", vec![a.value(0)])
}

/// `parent(self)`
pub static POLYELEMENT_PARENT: Op = Op::method(
    "PolyElement.parent",
    "sympy.polys.rings.PolyElement.parent",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_parent,
)
.borrow_objects();

pub fn polyelement_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &attr::get(c, &a.value(0), "ring")?, "to_domain", vec![])
}

/// `__pos__(self)`
pub static POLYELEMENT_DUNDER_POS: Op = Op::method(
    "PolyElement.__pos__",
    "sympy.polys.rings.PolyElement.__pos__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_dunder_pos,
)
.borrow_objects();

pub fn polyelement_dunder_pos(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = c;
    Ok(a.value(0))
}

/// `listcoeffs(self)`
pub static POLYELEMENT_LISTCOEFFS: Op = Op::method(
    "PolyElement.listcoeffs",
    "sympy.polys.rings.PolyElement.listcoeffs",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_listcoeffs,
)
.borrow_objects();

pub fn polyelement_listcoeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_list(c, &a.value(0), "values")
}

/// `listmonoms(self)`
pub static POLYELEMENT_LISTMONOMS: Op = Op::method(
    "PolyElement.listmonoms",
    "sympy.polys.rings.PolyElement.listmonoms",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_listmonoms,
)
.borrow_objects();

pub fn polyelement_listmonoms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_list(c, &a.value(0), "keys")
}

/// `listterms(self)`
pub static POLYELEMENT_LISTTERMS: Op = Op::method(
    "PolyElement.listterms",
    "sympy.polys.rings.PolyElement.listterms",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_listterms,
)
.borrow_objects();

pub fn polyelement_listterms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_list(c, &a.value(0), "items")
}

pub fn source_list(c: &Ctx<'_>, this: &Value, method: &str) -> Result<Value> {
    let function = source_builtin(c, "list")?;
    let values = attr::call(c, this, method, vec![])?;
    apply_builtin(c, function, "list", values, |c, values| {
        Ok(Value::Shared(
            crate::object::list::new(iter::items(c, &values)?).object(),
        ))
    })
}

/// `_cmp(p1, p2, op)`
pub static POLYELEMENT_CMP: Op = Op::method(
    "PolyElement._cmp",
    "sympy.polys.rings.PolyElement._cmp",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any), pos("op", Ty::Any)],
    Ty::Any,
    polyelement_cmp,
)
.borrow_objects();

pub fn polyelement_cmp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = source_owner(c, a.value(0))?;
    let other = a.value(1);
    let ring = attr::get(c, &this, "ring")?;
    if !c
        .host
        .truthy(&attr::call(c, &ring, "is_element", vec![other.clone()])?)?
    {
        return Ok(Value::NotImplemented);
    }
    let left = attr::call(c, &this, "sort_key", vec![])?;
    let other = source_owner(c, other)?;
    let right = attr::call(c, &other, "sort_key", vec![])?;
    crate::object::base::construct(c, &a.value(2), vec![left, right], vec![])
}

/// `__lt__(p1, p2)`
pub static POLYELEMENT_DUNDER_LT: Op = Op::method(
    "PolyElement.__lt__",
    "sympy.polys.rings.PolyElement.__lt__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    polyelement_dunder_lt,
)
.borrow_objects();

pub fn polyelement_dunder_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::sparse_compare42::relation(
        c,
        a,
        "sympy.polys.rings",
        "lt",
        &super::fraction_element_general14::SOURCE_LT,
    )
}

/// `__le__(p1, p2)`
pub static POLYELEMENT_DUNDER_LE: Op = Op::method(
    "PolyElement.__le__",
    "sympy.polys.rings.PolyElement.__le__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    polyelement_dunder_le,
)
.borrow_objects();

pub fn polyelement_dunder_le(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::sparse_compare42::relation(
        c,
        a,
        "sympy.polys.rings",
        "le",
        &super::fraction_element_general14::SOURCE_LE,
    )
}

/// `__gt__(p1, p2)`
pub static POLYELEMENT_DUNDER_GT: Op = Op::method(
    "PolyElement.__gt__",
    "sympy.polys.rings.PolyElement.__gt__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    polyelement_dunder_gt,
)
.borrow_objects();

pub fn polyelement_dunder_gt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::sparse_compare42::relation(
        c,
        a,
        "sympy.polys.rings",
        "gt",
        &super::fraction_element_general14::SOURCE_GT,
    )
}

/// `__ge__(p1, p2)`
pub static POLYELEMENT_DUNDER_GE: Op = Op::method(
    "PolyElement.__ge__",
    "sympy.polys.rings.PolyElement.__ge__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    polyelement_dunder_ge,
)
.borrow_objects();

pub fn polyelement_dunder_ge(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    super::sparse_compare42::relation(
        c,
        a,
        "sympy.polys.rings",
        "ge",
        &super::fraction_element_general14::SOURCE_GE,
    )
}

/// `__hash__(self)`
pub static POLYELEMENT_DUNDER_HASH: Op = Op::method(
    "PolyElement.__hash__",
    "sympy.polys.rings.PolyElement.__hash__",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_dunder_hash,
)
.cached_hash("_hash")
.borrow_objects();

pub fn polyelement_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    HASH_PROGRAM.run(c, &[a.value(0)])
}

pub static HASH_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: Some(&CLASS),
        parameters: 1,
        locals: 1,
        body: &[
            S::Assign(0, E::Attribute(&E::Argument(0), "_hash")),
            S::ReturnIfNotNone(E::Local(0)),
            S::Assign(
                0,
                E::Call(
                    &E::Global("sympy.polys.rings", "hash", "hash"),
                    &[E::Tuple(&[
                        E::Attribute(&E::Argument(0), "ring"),
                        E::Call(
                            &E::Global("sympy.polys.rings", "frozenset", "frozenset"),
                            &[E::CallMethod(&E::Argument(0), "items", &[])],
                        ),
                    ])],
                ),
            ),
            S::SetAttribute(E::Argument(0), "_hash", E::Local(0)),
            S::Return(E::Local(0)),
        ],
    }
};

pub static ATTRS: crate::object::class::ClassAttrs = crate::object::class::ClassAttrs {
    class: &CLASS,
    attrs: &[("_hash", || Value::None)],
};
crate::register_class_attrs! { ATTRS, }
pub fn source_hash(c: &Ctx<'_>, function: Value, key: Value) -> Result<Value> {
    if matches!(function, Value::Builtin("hash")) {
        Ok(Value::int(crate::object::key::hash(&key)?))
    } else {
        crate::object::base::construct(c, &function, vec![key], vec![])
    }
}

/// `terms(self, order=None)`
pub static POLYELEMENT_TERMS: Op = Op::method(
    "PolyElement.terms",
    "sympy.polys.rings.PolyElement.terms",
    "PolyElement",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    polyelement_terms,
)
.borrow_objects();

pub fn polyelement_terms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = source_owner(c, a.value(0))?;
    let method = attr::get(c, &this, "_sorted")?;
    let constructor = source_builtin(c, "list")?;
    let items = attr::call(c, &this, "items", vec![])?;
    let items = apply_builtin(c, constructor, "list", items, |c, items| {
        Ok(Value::Shared(
            crate::object::list::new(iter::items(c, &items)?).object(),
        ))
    })?;
    crate::object::base::construct(c, &method, vec![items, a.value(1)], vec![])
}

/// `coeffs(self, order=None)`
pub static POLYELEMENT_COEFFS: Op = Op::method(
    "PolyElement.coeffs",
    "sympy.polys.rings.PolyElement.coeffs",
    "PolyElement",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    polyelement_coeffs,
)
.borrow_objects();

pub fn polyelement_coeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    term_components(c, a, 1)
}

/// `monoms(self, order=None)`
pub static POLYELEMENT_MONOMS: Op = Op::method(
    "PolyElement.monoms",
    "sympy.polys.rings.PolyElement.monoms",
    "PolyElement",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    polyelement_monoms,
)
.borrow_objects();

pub fn polyelement_monoms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    term_components(c, a, 0)
}

/// `_get_coeff(self, expv)`
pub static POLYELEMENT_GET_COEFF: Op = Op::method(
    "PolyElement._get_coeff",
    "sympy.polys.rings.PolyElement._get_coeff",
    "PolyElement",
    &[pos("self", Ty::Any), pos("expv", Ty::Any)],
    Ty::Any,
    polyelement_get_coeff,
)
.borrow_objects();

pub fn polyelement_get_coeff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::call_lazy(c, &this, "get", || {
        let zero = attr::get(
            c,
            &attr::get(c, &attr::get(c, &this, "ring")?, "domain")?,
            "zero",
        )?;
        Ok(vec![a.value(1), zero])
    })
}

/// `const(self)`
pub static POLYELEMENT_CONST: Op = Op::method(
    "PolyElement.const",
    "sympy.polys.rings.PolyElement.const",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_const,
)
.borrow_objects();

pub fn polyelement_const(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let method = attr::get(c, &this, "_get_coeff")?;
    let monom = attr::get(c, &attr::get(c, &this, "ring")?, "zero_monom")?;
    crate::object::base::construct(c, &method, vec![monom], vec![])
}

/// `leading_expv(self)`
pub static POLYELEMENT_LEADING_EXPV: Op = Op::method(
    "PolyElement.leading_expv",
    "sympy.polys.rings.PolyElement.leading_expv",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_leading_expv,
)
.borrow_objects();

pub fn polyelement_leading_expv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = source_owner(c, a.value(0))?;
    if c.host.truthy(&this)? {
        attr::call(c, &attr::get(c, &this, "ring")?, "leading_expv", vec![this])
    } else {
        Ok(Value::None)
    }
}

pub fn term_components(c: &Ctx<'_>, a: &Args, index: usize) -> Result<Value> {
    let this = source_owner(c, a.value(0))?;
    let terms = attr::call(c, &this, "terms", vec![a.value(1)])?;
    let iterator = iter::of(c, &terms)?;
    let mut values = Vec::new();
    while let Some(pair) = next(c, &iterator)? {
        values.push(unpack_pair(c, &pair)?[index].clone());
    }
    Ok(Value::Shared(crate::object::list::new(values).object()))
}

/// `__eq__(p1, p2)`
pub static POLYELEMENT_DUNDER_EQ: Op = Op::method(
    "PolyElement.__eq__",
    "sympy.polys.rings.PolyElement.__eq__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    polyelement_dunder_eq,
)
.borrow_objects();

pub fn polyelement_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = a.value(0);
    let right = a.value(1);
    if !c.host.truthy(&right)? {
        return Ok(Value::Bool(!c.host.truthy(&left)?));
    }
    let ring = attr::get(c, &left, "ring")?;
    if c.host
        .truthy(&attr::call(c, &ring, "is_element", vec![right.clone()])?)?
    {
        let class = source_builtin(c, "dict")?;
        return if matches!(class, Value::Builtin("dict")) {
            crate::object::base::call_on_class(
                c,
                crate::object::base::Base::Named("builtins", "dict"),
                "__eq__",
                vec![left, right],
                vec![],
            )
        } else {
            attr::call(c, &class, "__eq__", vec![left, right])
        };
    }
    let len = apply_builtin(c, source_builtin(c, "len")?, "len", left.clone(), |c, v| {
        c.host
            .len_object(&v)
            .map(|n| Value::Int(num_bigint::BigInt::from(n).into()))
    })?;
    if c.host
        .truthy(&c.host.rich_compare(">", &len, &Value::int(1))?)?
    {
        return Ok(Value::Bool(false));
    }
    let coefficient = attr::call_lazy(c, &left, "get", || {
        Ok(vec![attr::get(
            c,
            &attr::get(c, &left, "ring")?,
            "zero_monom",
        )?])
    })?;
    crate::object::compare::rich_equal(c, &coefficient, &right)
}

/// `__ne__(p1, p2)`
pub static POLYELEMENT_DUNDER_NE: Op = Op::method(
    "PolyElement.__ne__",
    "sympy.polys.rings.PolyElement.__ne__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    polyelement_dunder_ne,
)
.borrow_objects();

pub fn polyelement_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(!c.host.truthy(
        &crate::object::compare::rich_equal(c, &a.value(0), &a.value(1))?,
    )?))
}

// Source properties are ordinary field/slot lookups, not coefficient profiles.
pub fn property_is_generator(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    crate::object::slot::contains(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "_gens_set")?,
        this,
    )
    .map(Value::Bool)
}
pub fn property_is_ground(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if !c.host.truthy(this)? {
        return Ok(Value::Bool(true));
    }
    if !c.host.truthy(&crate::object::compare::rich_equal(
        c,
        &property_len(c, this)?,
        &Value::int(1),
    )?)? {
        return Ok(Value::Bool(false));
    }
    crate::object::slot::contains(
        c,
        this,
        &attr::get(c, &attr::get(c, this, "ring")?, "zero_monom")?,
    )
    .map(Value::Bool)
}
pub fn property_is_monomial(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if !c.host.truthy(this)? {
        return Ok(Value::Bool(true));
    }
    if !c.host.truthy(&crate::object::compare::rich_equal(
        c,
        &property_len(c, this)?,
        &Value::int(1),
    )?)? {
        return Ok(Value::Bool(false));
    }
    crate::object::compare::rich_equal(c, &attr::get(c, this, "LC")?, &Value::int(1))
}
pub fn property_len(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    apply_builtin(
        c,
        source_builtin(c, "len")?,
        "len",
        this.clone(),
        |c, value| {
            Ok(Value::Int(
                num_bigint::BigInt::from(c.host.len_object(&value)?).into(),
            ))
        },
    )
}
pub fn property_is_term(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    c.host
        .rich_compare("<=", &property_len(c, this)?, &Value::int(1))
}
pub fn property_is_zero(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(Value::Bool(!c.host.truthy(this)?))
}
pub fn property_is_one(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    crate::object::compare::rich_equal(c, this, &attr::get(c, &attr::get(c, this, "ring")?, "one")?)
}
pub fn property_lc(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(c, this, "_get_coeff")?;
    let exp = attr::call(c, this, "leading_expv", vec![])?;
    crate::object::base::construct(c, &method, vec![exp], vec![])
}
pub fn property_lm(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let exp = attr::call(c, this, "leading_expv", vec![])?;
    if c.host.same_object(&exp, &Value::None) {
        attr::get(c, &attr::get(c, this, "ring")?, "zero_monom")
    } else {
        Ok(exp)
    }
}
pub fn property_lt(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let exp = attr::call(c, this, "leading_expv", vec![])?;
    if c.host.same_object(&exp, &Value::None) {
        Ok(Value::Tuple(vec![
            attr::get(c, &attr::get(c, this, "ring")?, "zero_monom")?,
            attr::get(
                c,
                &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
                "zero",
            )?,
        ]))
    } else {
        let coeff = attr::call(c, this, "_get_coeff", vec![exp.clone()])?;
        Ok(Value::Tuple(vec![exp, coeff]))
    }
}

pub fn property_is_negative(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
        "is_negative",
    )?;
    let arg = attr::get(c, this, "LC")?;
    crate::object::base::construct(c, &method, vec![arg], vec![])
}

pub fn property_is_positive(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
        "is_positive",
    )?;
    let arg = attr::get(c, this, "LC")?;
    crate::object::base::construct(c, &method, vec![arg], vec![])
}

pub fn property_is_nonnegative(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
        "is_nonnegative",
    )?;
    let arg = attr::get(c, this, "LC")?;
    crate::object::base::construct(c, &method, vec![arg], vec![])
}

pub fn property_is_nonpositive(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
        "is_nonpositive",
    )?;
    let arg = attr::get(c, this, "LC")?;
    crate::object::base::construct(c, &method, vec![arg], vec![])
}

pub fn property_is_monic(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
        "is_one",
    )?;
    let arg = attr::get(c, this, "LC")?;
    crate::object::base::construct(c, &method, vec![arg], vec![])
}

pub fn property_is_primitive(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let method = attr::get(
        c,
        &attr::get(c, &attr::get(c, this, "ring")?, "domain")?,
        "is_one",
    )?;
    let arg = attr::call(c, this, "content", vec![])?;
    crate::object::base::construct(c, &method, vec![arg], vec![])
}

pub fn property_is_squarefree(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if !c
        .host
        .truthy(&attr::get(c, &attr::get(c, this, "ring")?, "ngens")?)?
    {
        return Ok(Value::Bool(true));
    }
    attr::call(
        c,
        &attr::get(c, this, "ring")?,
        "dmp_sqf_p",
        vec![this.clone()],
    )
}

pub fn property_is_irreducible(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if !c
        .host
        .truthy(&attr::get(c, &attr::get(c, this, "ring")?, "ngens")?)?
    {
        return Ok(Value::Bool(true));
    }
    attr::call(
        c,
        &attr::get(c, this, "ring")?,
        "dmp_irreducible_p",
        vec![this.clone()],
    )
}

pub fn property_is_cyclotomic(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if c.host.truthy(&attr::get(
        c,
        &attr::get(c, this, "ring")?,
        "is_univariate",
    )?)? {
        return attr::call(
            c,
            &attr::get(c, this, "ring")?,
            "dup_cyclotomic_p",
            vec![this.clone()],
        );
    }
    Err(crate::NativeError::raised(
        c,
        "sympy.polys.rings",
        "MultivariatePolynomialError",
        vec![Value::str("cyclotomic polynomial")],
    ))
}

crate::register_ops! {
    POLYELEMENT_DUNDER_INIT, POLYELEMENT_DUNDER_EQ, POLYELEMENT_DUNDER_NE,
    SORTED_LEX_KEY,
    SORTED_ORDER_KEY,
    POLYELEMENT_SORTED,
    POLYELEMENT_NEW,
    POLYELEMENT_PARENT,
    POLYELEMENT_DUNDER_GETNEWARGS,
    POLYELEMENT_DUNDER_POS,
    POLYELEMENT_GET_COEFF,
    POLYELEMENT_CONST,
    POLYELEMENT_TO_DICT,
    POLYELEMENT_LISTCOEFFS,
    POLYELEMENT_LISTMONOMS,
    POLYELEMENT_LISTTERMS,
    POLYELEMENT_ITERMONOMS,
    POLYELEMENT_ITERCOEFFS,
}

pub fn property_is_linear(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    property_degree_bound(c, this, 1)
}
pub fn property_is_quadratic(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    property_degree_bound(c, this, 2)
}
pub fn property_degree_bound(c: &Ctx<'_>, this: &Value, bound: i64) -> Result<Value> {
    // all(...) is resolved before the outermost generator iterable. sum is
    // resolved inside the generator, anew for each consumed monomial.
    let all = source_builtin(c, "all")?;
    let monomials = attr::call(c, this, "itermonoms", vec![])?;
    let iterator = iter::of(c, &monomials)?;
    let generated =
        crate::object::generator::generator(vec![iterator, Value::None], move |c, locals| {
            let Some(monomial) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            locals[1] = monomial;
            let sum = source_builtin(c, "sum")?;
            let degree = if matches!(sum, Value::Builtin("sum")) {
                let powers = iter::of(c, &locals[1])?;
                let mut total = Value::int(0);
                while let Some(power) = c.host.next_object(&powers)? {
                    total = crate::raw_ops::binary(c, crate::Arith::Add, &total, &power)?;
                }
                total
            } else {
                crate::object::base::construct(c, &sum, vec![locals[1].clone()], vec![])?
            };
            c.host
                .rich_compare("<=", &degree, &Value::int(bound))
                .map(Some)
        });
    if !matches!(all, Value::Builtin("all")) {
        return crate::object::base::construct(c, &all, vec![generated], vec![]);
    }
    while let Some(test) = c.host.next_object(&generated)? {
        if !c.host.truthy(&test)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}

/// Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
pub static POLYELEMENT_SORTED: Op = Op::method(
    "PolyElement._sorted",
    "sympy.polys.rings.PolyElement._sorted",
    "PolyElement",
    &[
        pos("self", Ty::Any),
        pos("seq", Ty::Any),
        pos("order", Ty::Any),
    ],
    Ty::Any,
    polyelement_sorted,
)
.borrow_objects();

pub static SORTED_LEX_KEY: Op = Op::function(
    "_sparse_sorted_lex_key37",
    "sympy_bela._runtime.sparse_lex_key",
    &[pos("captures", Ty::Any), pos("monom", Ty::Any)],
    Ty::Any,
    |c, a| crate::object::slot::get_item(c, &a.value(1), &Value::int(0)),
)
.borrow_objects();
pub static SORTED_ORDER_KEY: Op = Op::function(
    "_sparse_sorted_order_key37",
    "sympy_bela._runtime.sparse_order_key",
    &[pos("captures", Ty::Any), pos("monom", Ty::Any)],
    Ty::Any,
    |c, a| {
        let order = crate::object::slot::get_item(c, &a.value(0), &Value::int(0))?;
        let monomial = crate::object::slot::get_item(c, &a.value(1), &Value::int(0))?;
        crate::object::base::construct(c, &order, vec![monomial], vec![])
    },
)
.borrow_objects();

pub fn polyelement_sorted(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use crate::object::{base, callable};
    let mut order = a.value(2);
    if c.host.same_object(&order, &Value::None) {
        order = attr::get(c, &attr::get(c, &a.value(0), "ring")?, "order")?;
    } else {
        let option = source_builtin(c, "OrderOpt")?;
        order = if matches!(option, Value::Builtin("OrderOpt")) {
            // Default immutable option helper: its shared mathematical kernel.
            let op = &super::order_object15::MONOMIAL_KEY;
            op.run(
                c,
                &crate::bind(op, vec![order], Vec::<(String, Value)>::new())?,
            )?
        } else {
            attr::call(c, &option, "preprocess", vec![order])?
        };
    }
    let lex = base::global_value(
        c,
        "sympy.polys.rings",
        "lex",
        super::order_object15::default_order(0),
    )?;
    let lexical = c.host.same_object(&order, &lex);
    // sorted is selected before the lambda is allocated, as in the source.
    let sorted = source_builtin(c, "sorted")?;
    let items = a.value(1);
    if lexical
        && (c.host.builtin_type_is(&items, "list", true)?
            || c.host.builtin_type_is(&items, "tuple", true)?)
        && c.host.sequence_len(&items)? <= 1
        && c.host.language_builtin(&sorted, "sorted")?
        && let Some(items) = c.host.exact_unpack_items(&items)?
        && match items.as_slice() {
            [] => true,
            [row] => c.host.builtin_type_is(row, "tuple", true)? && c.host.sequence_len(row)? != 0,
            _ => false,
        }
    {
        // A lexical singleton would only read row[0] of an exact tuple.
        // Return a new list retaining the original row; custom keys and
        // malformed or observable rows keep the regular sort protocol.
        return c.host.fresh_list(items);
    }
    let key = callable::function(callable::Function {
        op: if lexical {
            &SORTED_LEX_KEY
        } else {
            &SORTED_ORDER_KEY
        },
        captures: if lexical {
            Value::Tuple(vec![])
        } else {
            Value::Tuple(vec![order])
        },
        capture_names: if lexical { &[] } else { &["order"] },
        defaults: vec![],
        name: "<lambda>",
        qualname: "PolyElement._sorted.<locals>.<lambda>",
        module: "sympy.polys.rings",
    });
    if matches!(sorted, Value::Builtin("sorted")) {
        crate::object::sort::sorted(c, &a.value(1), Some(key), Some(Value::Bool(true)))
    } else {
        base::construct(
            c,
            &sorted,
            vec![a.value(1)],
            vec![("key".into(), key), ("reverse".into(), Value::Bool(true))],
        )
    }
}

/// Existing C mathematical leaves have no Python instance dictionary or
/// overridable methods. Materialize their coefficient representation through
/// the ordinary source constructor when a source-level method needs that dict.
/// Actual source owners and runtime objects are returned unchanged.
pub fn source_owner(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers()
        || !(match &(value) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            Value::Shared(_) => true,
            _ => false,
        })
        || instance::of(&value).is_some()
    {
        return Ok(value);
    }
    let Some((Dom::Poly(ring), coefficient)) = crate::elements::element_of(c, &value)? else {
        return Ok(value);
    };
    // This is a data projection, not a conversion into the wide mathematical
    // engine (which intentionally supports lex order only). Ordinary source
    // dictionaries retain every existing ring's order, including non-lex.
    let entries = match &coefficient {
        Coef::Poly(poly) => poly
            .terms
            .in_order()
            .map(|(monomial, coefficient)| {
                (
                    Value::Tuple(
                        monomial
                            .iter()
                            .map(|&exponent| Value::int_u64(exponent as u64))
                            .collect(),
                    ),
                    Value::element(&ring.dom, coefficient.clone()),
                )
            })
            .collect(),
        Coef::BigPoly(poly) => poly
            .terms
            .in_order()
            .map(|(monomial, coefficient)| {
                (
                    Value::Tuple(
                        monomial
                            .iter()
                            .map(|exponent| Value::Int(exponent.clone().into()))
                            .collect(),
                    ),
                    Value::element(&ring.dom, coefficient.clone()),
                )
            })
            .collect(),
        _ => return Ok(value),
    };
    // The existing parent registry is keyed by immutable storage identity,
    // not equality. Keep that actual parent (including its callable fields)
    // when projecting a mathematical coefficient into a source owner.
    let parent = crate::method_dispatch::invoke(c, &super::parent_protocol::OF, value, vec![])?;
    crate::object::base::construct(
        c,
        &Value::ClassIdentity(CLASS.identity()),
        vec![parent, Value::Dict(entries)],
        vec![],
    )
}

/// Inspect polynomial carriers using actual type metadata before asking for
/// their record. Broad shared-object adoption probes legacy attribute names;
/// doing that to an arbitrary operand would run user code before __bool__.
pub fn coefficient_carrier(c: &Ctx<'_>, v: &Value) -> Result<Option<(Dom, Coef)>> {
    if matches!(v, Value::Foreign(_)) {
        let actual = c.host.class_of(v)?;
        let mut recognized = false;
        for spec in [
            &crate::ops::polys::sparse_element_general14::CLASS,
            &crate::ops::polys::fraction_element_general14::CLASS,
        ] {
            if let Some(base) = c.host.native_class_object(spec)?
                && c.host.subclass_of(&actual, &base)?
            {
                recognized = true;
                break;
            }
        }
        if !recognized {
            return Ok(None);
        }
    }
    crate::elements::element_of(c, v)
}
pub fn machine_polynomial(c: &Ctx<'_>, v: &Value) -> Result<Arc<SPoly>> {
    match coefficient_carrier(c, v)? {
        Some((_, Coef::Poly(p))) => Ok(p),
        Some((_, Coef::BigPoly(_))) => Err(Error::NotImplemented(
            "this polynomial operation requires machine-word exponents".into(),
        )
        .into()),
        _ => Err(Error::Type("expected a PolyElement".into()).into()),
    }
}

/// A transient read of expression-series dictionaries. No second coefficient
/// store is attached to the source object; numeric powers retain exact ratios.
pub type SeriesDictionary = (
    Arc<bela_polys::rings::PolyRing>,
    Vec<(Vec<num_rational::BigRational>, Coef)>,
);
pub fn series_dictionary(c: &Ctx<'_>, value: &Value) -> Result<Option<SeriesDictionary>> {
    let shared = match value {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.general_instance(value)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let Some(state) = instance::of(&Value::Shared(shared)) else {
        return Ok(None);
    };
    if !std::ptr::eq(instance::spec(&state)?, &CLASS) {
        return Ok(None);
    }
    let parent = attr::get(c, value, "ring")?;
    let owner = match &parent {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.general_instance(&parent)?,
    };
    let parent = owner.map(Value::Shared).unwrap_or(parent);
    let Some((ring, false)) = c.poly_ring(&parent)? else {
        return Ok(None);
    };
    if !bela_polytools::ring_series::polynomial_print::series_dictionary_parent(&ring) {
        return Ok(None);
    }
    let items = attr::call(c, value, "items", vec![])?;
    let iterator = iter::of(c, &items)?;
    let mut terms = vec![];
    while let Some(item) = next(c, &iterator)? {
        let [monomial, coefficient] = unpack_pair(c, &item)?;
        let mut powers = vec![];
        for power in iter::items(c, &monomial)? {
            let expression = c.sympify_expr(&power)?;
            let Some(number @ (bela_core::Number::Integer(_) | bela_core::Number::Rational(_))) =
                expression.as_number()
            else {
                return Ok(None);
            };
            powers.push(
                number
                    .to_big_rational()
                    .ok_or_else(|| Error::Type("expected a rational monomial exponent".into()))?,
            );
        }
        terms.push((
            powers,
            crate::elements::convert(c, &coefficient, &ring.dom)?,
        ));
    }
    bela_polytools::ring_series::polynomial_print::order_series_terms(&mut terms);
    Ok(Some((ring, terms)))
}

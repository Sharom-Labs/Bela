//! Shared-table operations of `sympy.polys.rings` and related.
//!
//! Scaffolded by `just new-op --class`; public registration awaits family cutover.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, Property, Shape},
    instance, iter,
};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use std::sync::Arc;
use bela_polys::rings::PolyRing;

/// `__getnewargs__(self)`
pub static POLYRING_DUNDER_GETNEWARGS: Op = Op::method(
    "PolyRing.__getnewargs__",
    "sympy.polys.rings.PolyRing.__getnewargs__",
    "PolyRing",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyring_dunder_getnewargs,
)
.borrow_objects();

pub fn polyring_dunder_getnewargs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    Ok(Value::Tuple(vec![
        attr::get(c, &this, "symbols")?,
        attr::get(c, &this, "domain")?,
        attr::get(c, &this, "order")?,
    ]))
}

/// `__hash__(self)`
pub static POLYRING_DUNDER_HASH: Op = Op::method(
    "PolyRing.__hash__",
    "sympy.polys.rings.PolyRing.__hash__",
    "PolyRing",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyring_dunder_hash,
)
.cached_hash("_hash")
.borrow_objects();

pub fn polyring_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "_hash")
}

/// `__eq__(self, other)`
pub static POLYRING_DUNDER_EQ: Op = Op::method(
    "PolyRing.__eq__",
    "sympy.polys.rings.PolyRing.__eq__",
    "PolyRing",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    polyring_dunder_eq,
)
.borrow_objects();

pub fn polyring_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = comparison_owner(c, a.value(0))?;
    let other = comparison_owner(c, a.value(1))?;
    let test = source_instance_of(c, &other, "sympy.polys.rings", "PolyRing", &CLASS)?;
    if !c.host.truthy(&test)? {
        return Ok(test);
    }
    let fields = ["symbols", "domain", "ngens", "order"];
    let mut left = Vec::new();
    for name in fields {
        left.push(attr::get(c, &this, name)?);
    }
    let mut right = Vec::new();
    for name in fields {
        right.push(attr::get(c, &other, name)?);
    }
    crate::object::compare::rich_equal(c, &Value::Tuple(left), &Value::Tuple(right))
}

/// `__ne__(self, other)`
pub static POLYRING_DUNDER_NE: Op = Op::method(
    "PolyRing.__ne__",
    "sympy.polys.rings.PolyRing.__ne__",
    "PolyRing",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    polyring_dunder_ne,
)
.borrow_objects();

pub fn polyring_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = comparison_owner(c, a.value(0))?;
    let right = comparison_owner(c, a.value(1))?;
    super::sparse_inequality58::negate_equal(c, &left, &right)
}

/// Transient source equality representation of an intrinsic mathematical
/// parent. Never profiles a source object or replaces its authoritative fields.
pub fn comparison_owner(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers()
        || instance::of(&value).is_some()
        || !(match &(value) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, (_, false))) =>
            {
                let (_, false) = crate::models::transport::RING
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                true
            }
            Value::Shared(_) => true,
            _ => false,
        })
    {
        return Ok(value);
    }
    let Some((_, false)) = c.poly_ring(&value)? else {
        return Ok(value);
    };
    let owner = Value::Shared(instance::new(&CLASS, CLASS.identity()).object());
    for field in ["symbols", "domain", "ngens", "order"] {
        attr::set(c, &owner, field, attr::get(c, &value, field)?)?;
    }
    Ok(owner)
}

/// `monomial_basis(self, i)`
pub static POLYRING_MONOMIAL_BASIS: Op = Op::method(
    "PolyRing.monomial_basis",
    "sympy.polys.rings.PolyRing.monomial_basis",
    "PolyRing",
    &[pos("self", Ty::Any), pos("i", Ty::Any)],
    Ty::Any,
    polyring_monomial_basis,
)
.with_object_program(&MONOMIAL_BASIS_PROGRAM)
.borrow_objects();

pub static MONOMIAL_BASIS_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 2,
        locals: 1,
        body: &[
            S::Assign(
                0,
                E::RepeatList(&[E::Integer(0)], &E::Attribute(&E::Argument(0), "ngens")),
            ),
            S::SetItem(E::Local(0), E::Argument(1), E::Integer(1)),
            S::Return(E::Call(
                &E::Global(MODULE, "tuple", "tuple"),
                &[E::Local(0)],
            )),
        ],
    }
};
pub fn polyring_monomial_basis(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    MONOMIAL_BASIS_PROGRAM.run(c, &[a.value(0), a.value(1)])
}

/// `is_element(self, element)`
pub static POLYRING_IS_ELEMENT: Op = Op::method(
    "PolyRing.is_element",
    "sympy.polys.rings.PolyRing.is_element",
    "PolyRing",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    polyring_is_element,
)
.borrow_objects();

pub fn polyring_is_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let element = super::sparse_element_general14::source_owner(c, a.value(1))?;
    let test = source_instance_of(
        c,
        &element,
        "sympy.polys.rings",
        "PolyElement",
        &super::sparse_element_general14::CLASS,
    )?;
    if !c.host.truthy(&test)? {
        return Ok(test);
    }
    crate::object::compare::rich_equal(c, &attr::get(c, &element, "ring")?, &a.value(0))
}

/// `_gens(self)`
pub static POLYRING_GENS: Op = Op::method(
    "PolyRing._gens",
    "sympy.polys.rings.PolyRing._gens",
    "PolyRing",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyring_gens,
)
.with_object_program(&GENS_PROGRAM)
.borrow_objects();

/// `domain_new(self, element, orig_domain=None)`
pub static POLYRING_DOMAIN_NEW: Op = Op::method(
    "PolyRing.domain_new",
    "sympy.polys.rings.PolyRing.domain_new",
    "PolyRing",
    &[
        pos("self", Ty::Any),
        pos("element", Ty::Any),
        opt("orig_domain", Ty::Any, Lit::None),
    ],
    Ty::Any,
    polyring_domain_new,
)
.borrow_objects();

/// `ground_new(self, coeff)`
pub static POLYRING_GROUND_NEW: Op = Op::method(
    "PolyRing.ground_new",
    "sympy.polys.rings.PolyRing.ground_new",
    "PolyRing",
    &[pos("self", Ty::Any), pos("coeff", Ty::Any)],
    Ty::Any,
    polyring_ground_new,
)
.borrow_objects();

/// `term_new(self, monom, coeff)`
pub static POLYRING_TERM_NEW: Op = Op::method(
    "PolyRing.term_new",
    "sympy.polys.rings.PolyRing.term_new",
    "PolyRing",
    &[
        pos("self", Ty::Any),
        pos("monom", Ty::Any),
        pos("coeff", Ty::Any),
    ],
    Ty::Any,
    polyring_term_new,
)
.borrow_objects();

/// `from_dict(self, element, orig_domain=None)`
pub static POLYRING_FROM_DICT: Op = Op::method(
    "PolyRing.from_dict",
    "sympy.polys.rings.PolyRing.from_dict",
    "PolyRing",
    &[
        pos("self", Ty::Any),
        pos("element", Ty::Any),
        opt("orig_domain", Ty::Any, Lit::None),
    ],
    Ty::Any,
    polyring_from_dict,
)
.borrow_objects();

/// `from_terms(self, element, orig_domain=None)`
pub static POLYRING_FROM_TERMS: Op = Op::method(
    "PolyRing.from_terms",
    "sympy.polys.rings.PolyRing.from_terms",
    "PolyRing",
    &[
        pos("self", Ty::Any),
        pos("element", Ty::Any),
        opt("orig_domain", Ty::Any, Lit::None),
    ],
    Ty::Any,
    polyring_from_terms,
)
.borrow_objects();

pub const MODULE: &str = "sympy.polys.rings";
pub static ZERO_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 0,
        body: &[S::Return(E::Call(
            &E::Attribute(&E::Argument(0), "dtype"),
            &[E::List(&[])],
        ))],
    }
};
pub static ONE_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 0,
        body: &[S::Return(E::Call(
            &E::Attribute(&E::Argument(0), "dtype"),
            &[E::Attribute(&E::Argument(0), "_one")],
        ))],
    }
};
pub fn zero(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    ZERO_PROGRAM.run(c, &[owner.clone()])
}
pub fn one(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    ONE_PROGRAM.run(c, &[owner.clone()])
}
fn generator_count(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let len = base::global_value(c, MODULE, "len", Value::Builtin("len"))?;
    let generators = attr::get(c, owner, "gens")?;
    if matches!(len, Value::Builtin("len")) {
        Ok(Value::int_u64(
            crate::object::slot::len(c, &generators)? as u64
        ))
    } else {
        base::construct(c, &len, vec![generators], vec![])
    }
}
pub fn is_univariate(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    c.host
        .rich_compare("==", &generator_count(c, owner)?, &Value::int(1))
}
pub fn is_multivariate(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    c.host
        .rich_compare(">", &generator_count(c, owner)?, &Value::int(1))
}
pub fn tuple(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let constructor = base::global_value(c, MODULE, "tuple", Value::Builtin("tuple"))?;
    if c.host.language_builtin(&constructor, "tuple")? {
        Ok(Value::Tuple(values))
    } else {
        base::construct(c, &constructor, vec![Value::List(values)], vec![])
    }
}
pub static GENS_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 5,
        body: &[
            S::Assign(
                0,
                E::Attribute(&E::Attribute(&E::Argument(0), "domain"), "one"),
            ),
            S::Assign(1, E::List(&[])),
            S::For {
                local: 2,
                iterable: E::Call(
                    &E::Global(MODULE, "range", "range"),
                    &[E::Attribute(&E::Argument(0), "ngens")],
                ),
                body: &[
                    S::Assign(
                        3,
                        E::Call(
                            &E::Attribute(&E::Argument(0), "monomial_basis"),
                            &[E::Local(2)],
                        ),
                    ),
                    S::Assign(4, E::Attribute(&E::Argument(0), "zero")),
                    S::SetItem(E::Local(4), E::Local(3), E::Local(0)),
                    S::ListAppend(E::Local(1), E::Local(4)),
                ],
            },
            S::Return(E::Call(
                &E::Global(MODULE, "tuple", "tuple"),
                &[E::Local(1)],
            )),
        ],
    }
};
pub static GENS_FROM_ONE: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 2,
        locals: 5,
        body: &[
            S::Assign(0, E::Argument(1)),
            S::Assign(1, E::List(&[])),
            S::For {
                local: 2,
                iterable: E::Call(
                    &E::Global(MODULE, "range", "range"),
                    &[E::Attribute(&E::Argument(0), "ngens")],
                ),
                body: &[
                    S::Assign(
                        3,
                        E::Call(
                            &E::Attribute(&E::Argument(0), "monomial_basis"),
                            &[E::Local(2)],
                        ),
                    ),
                    S::Assign(4, E::Attribute(&E::Argument(0), "zero")),
                    S::SetItem(E::Local(4), E::Local(3), E::Local(0)),
                    S::ListAppend(E::Local(1), E::Local(4)),
                ],
            },
            S::Return(E::Call(
                &E::Global(MODULE, "tuple", "tuple"),
                &[E::Local(1)],
            )),
        ],
    }
};
pub fn polyring_gens(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    GENS_PROGRAM.run(c, &[a.value(0)])
}
pub fn polyring_domain_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(
        c,
        &attr::get(c, &a.value(0), "domain")?,
        "convert",
        vec![a.value(1), a.value(2)],
    )
}
pub fn polyring_ground_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call_lazy(c, &a.value(0), "term_new", || {
        Ok(vec![attr::get(c, &a.value(0), "zero_monom")?, a.value(1)])
    })
}
pub fn polyring_term_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let coefficient = attr::call(c, &a.value(0), "domain_new", vec![a.value(2)])?;
    let poly = attr::get(c, &a.value(0), "zero")?;
    if c.host.truthy(&coefficient)? {
        crate::object::slot::set_item(c, &poly, a.value(1), coefficient)?;
    }
    Ok(poly)
}
pub fn polyring_from_dict(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let convert = attr::get(c, &a.value(0), "domain_new")?;
    let poly = attr::get(c, &a.value(0), "zero")?;
    // C's literal mapping codec is a snapshot, not a source instance. Give
    // that exact builtin its ordinary dict store; live mappings stay live.
    let mut element = a.value(1);
    if !c.host.exports_containers() && matches!(element, Value::Dict(_)) {
        element =
            crate::object::construct::construct_like(c, &element, vec![element.clone()], vec![])?;
    }
    let pairs = iter::of(c, &attr::call(c, &element, "items", vec![])?)?;
    let mut bindings = [Value::None, Value::None];
    while let Some(pair) = c.host.next_object(&pairs)? {
        bindings = super::ddm_object10::unpack_shape(c, &pair)?;
        drop(pair);
        bindings[1] = base::construct(c, &convert, vec![bindings[1].clone(), a.value(2)], vec![])?;
        if c.host.truthy(&bindings[1])? {
            crate::object::slot::set_item(c, &poly, bindings[0].clone(), bindings[1].clone())?;
        }
    }
    drop(bindings);
    Ok(poly)
}
pub fn polyring_from_terms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call_lazy(c, &a.value(0), "from_dict", || {
        let dictionary = base::global_value(c, MODULE, "dict", Value::Builtin("dict"))?;
        let data = if matches!(dictionary, Value::Builtin("dict")) {
            crate::object::construct::construct_like(
                c,
                &Value::Dict(vec![]),
                vec![a.value(1)],
                vec![],
            )?
        } else {
            base::construct(c, &dictionary, vec![a.value(1)], vec![])?
        };
        Ok(vec![data, a.value(2)])
    })
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.rings.PolyRing",
    name: "PolyRing",
    module: "sympy.polys.rings",
    properties: &[
        Property {
            name: "zero",
            get: zero,
            set: None,
        },
        Property {
            name: "one",
            get: one,
            set: None,
        },
        Property {
            name: "is_univariate",
            get: is_univariate,
            set: None,
        },
        Property {
            name: "is_multivariate",
            get: is_multivariate,
            set: None,
        },
    ],
    methods: &[
        &POLYRING_DUNDER_GETNEWARGS,
        &POLYRING_DUNDER_HASH,
        &POLYRING_DUNDER_EQ,
        &POLYRING_DUNDER_NE,
        &POLYRING_MONOMIAL_BASIS,
        &POLYRING_IS_ELEMENT,
        &POLYRING_GENS,
        &POLYRING_DOMAIN_NEW,
        &POLYRING_GROUND_NEW,
        &POLYRING_TERM_NEW,
        &POLYRING_FROM_DICT,
        &POLYRING_FROM_TERMS,
    ],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[&super::compatibility10::CLASS],
};
crate::register_shapes! { SHAPE, }
crate::register_classes! { CLASS, }
crate::register_ops! {
    POLYRING_DUNDER_HASH,
    POLYRING_DUNDER_GETNEWARGS, POLYRING_GENS, POLYRING_TERM_NEW,
    POLYRING_FROM_DICT, POLYRING_FROM_TERMS,
}

pub fn source_instance_of(
    c: &Ctx<'_>,
    object: &Value,
    module: &'static str,
    name: &'static str,
    class: &'static ClassSpec,
) -> Result<Value> {
    let function = base::global_value(c, module, "isinstance", Value::Builtin("isinstance"))?;
    let declared = class;
    let class = base::global_value(c, module, name, Value::ClassIdentity(class.identity()))?;
    // Preserve the typed binding's callback-free carrier check for its
    // unchanged default class/builtin. A rebound class or isinstance remains
    // a live source call, including its uncoerced comparison result.
    if c.host.exports_containers()
        && c.host
            .same_object(&class, &Value::Class(declared.key.into()))
        && c.host.same_object(&function, &Value::Builtin("isinstance"))
    {
        let actual = match c.host.general_instance(object)? {
            Some(shared) => instance::of(&Value::Shared(shared)),
            None => None,
        };
        if !actual
            .map(|state| {
                instance::spec(&state).map(|spec| {
                    crate::object::class::mro(spec)
                        .any(|candidate| std::ptr::eq(candidate, declared))
                })
            })
            .transpose()?
            .unwrap_or(false)
        {
            return Ok(Value::Bool(false));
        }
    }
    if matches!(function, Value::Builtin("isinstance")) {
        Ok(Value::Bool(c.host.instance_of(object, &class)?))
    } else {
        base::construct(c, &function, vec![object.clone(), class], vec![])
    }
}

/// Mathematical projection of an actual source owner, never attribute profiling.
/// The source fields remain authoritative; no parent cache is retained here.
pub fn snapshot(c: &Ctx<'_>, value: &Value) -> Result<Option<Arc<PolyRing>>> {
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
    let core = definition(c, value)?;
    let source = state.object();
    super::parents::remember_source(&core, false, &source);
    c.retain_source(source);
    Ok(Some(core))
}

pub fn definition(c: &Ctx<'_>, value: &Value) -> Result<Arc<PolyRing>> {
    let symbols = attr::get(c, value, "symbols")?;
    let symbols = if let Some(expressions) = c.host.readonly_expression_tuple(&symbols)? {
        expressions
            .iter()
            .map(|expression| c.core.expr_gen(expression))
            .collect()
    } else {
        iter::items(c, &symbols)?
            .iter()
            .map(|s| Ok(c.core.expr_gen(&c.basic(s)?)))
            .collect::<Result<Vec<_>>>()?
    };
    let domain = attr::get(c, value, "domain")?;
    let domain = c
        .domain(&domain)?
        .ok_or_else(|| bela_core::Error::Type("expected a polynomial domain".into()))?;
    let order = super::domains::order_of(c, &attr::get(c, value, "order")?)?;
    Ok(PolyRing::with_order(symbols, domain, order))
}

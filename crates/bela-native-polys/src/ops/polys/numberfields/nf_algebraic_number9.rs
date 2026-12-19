//! Shared-table operations of `sympy.core.numbers` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_algebraic_support9::*;
use crate::Arith;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::raw_ops::binary;
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `__new__(cls, expr, coeffs=None, alias=None, **args)`
pub static ALGEBRAICNUMBER_DUNDER_NEW: Op = Op::method(
    "AlgebraicNumber.__new__",
    "sympy.core.numbers.AlgebraicNumber.__new__",
    "AlgebraicNumber",
    &[
        pos("cls", Ty::Any),
        pos("expr", Ty::Any),
        opt("coeffs", Ty::Any, Lit::None),
        opt("alias", Ty::Any, Lit::None),
        varkw("args"),
    ],
    Ty::Any,
    algebraicnumber_dunder_new,
)
.staticmethod()
.borrow_objects();

fn algebraicnumber_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    new(c, a)
}

/// `__hash__(self)`
pub static ALGEBRAICNUMBER_DUNDER_HASH: Op = Op::method(
    "AlgebraicNumber.__hash__",
    "sympy.core.numbers.AlgebraicNumber.__hash__",
    "AlgebraicNumber",
    &[pos("self", Ty::Any)],
    Ty::Any,
    algebraicnumber_dunder_hash,
)
.borrow_objects();

fn algebraicnumber_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.exports_containers() {
        return base::call_on_class(
            c,
            base::Base::Named("sympy.core.expr", "Expr"),
            "__hash__",
            vec![a.value(0)],
            vec![],
        );
    }
    let node = c.host.convert(c.core, &a.value(0))?;
    Ok(Value::int(c.host.hash_value(&Value::Expr(node))?))
}

/// `_eval_evalf(self, prec)`
pub static ALGEBRAICNUMBER_EVAL_EVALF: Op = Op::method(
    "AlgebraicNumber._eval_evalf",
    "sympy.core.numbers.AlgebraicNumber._eval_evalf",
    "AlgebraicNumber",
    &[pos("self", Ty::Any), pos("prec", Ty::Any)],
    Ty::Any,
    algebraicnumber_eval_evalf,
)
.borrow_objects();

fn algebraicnumber_eval_evalf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(
        c,
        &method(c, &a.value(0), "as_expr", vec![])?,
        "_evalf",
        vec![a.value(1)],
    )
}

/// `as_poly(self, x=None)`
pub static ALGEBRAICNUMBER_AS_POLY: Op = Op::method(
    "AlgebraicNumber.as_poly",
    "sympy.core.numbers.AlgebraicNumber.as_poly",
    "AlgebraicNumber",
    &[pos("self", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    algebraicnumber_as_poly,
)
.borrow_objects();

fn algebraicnumber_as_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    as_poly(c, a)
}

/// `as_expr(self, x=None)`
pub static ALGEBRAICNUMBER_AS_EXPR: Op = Op::method(
    "AlgebraicNumber.as_expr",
    "sympy.core.numbers.AlgebraicNumber.as_expr",
    "AlgebraicNumber",
    &[pos("self", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    algebraicnumber_as_expr,
)
.borrow_objects();

fn algebraicnumber_as_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let poly = attr::call_lazy(c, &this, "as_poly", || {
        let x = if c.host.truthy(&a.value(1))? {
            a.value(1)
        } else {
            get(c, &this, "root")?
        };
        Ok(vec![x])
    })?;
    let expr = method(c, &poly, "as_expr", vec![])?;
    method(c, &expr, "expand", vec![])
}

/// `coeffs(self)`
pub static ALGEBRAICNUMBER_COEFFS: Op = Op::method(
    "AlgebraicNumber.coeffs",
    "sympy.core.numbers.AlgebraicNumber.coeffs",
    "AlgebraicNumber",
    &[pos("self", Ty::Any)],
    Ty::Any,
    algebraicnumber_coeffs,
)
.borrow_objects();

fn algebraicnumber_coeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cs = method(c, &get(c, &this, "rep")?, "all_coeffs", vec![])?;
    let mut out = vec![];
    let coefficients = crate::object::iter::of(c, &cs)?;
    while let Some(coefficient) = c.host.next_object(&coefficients)? {
        let dom = get(c, &get(c, &this, "rep")?, "dom")?;
        out.push(method(c, &dom, "to_sympy", vec![coefficient])?);
    }
    Ok(owned(out))
}

/// `native_coeffs(self)`
pub static ALGEBRAICNUMBER_NATIVE_COEFFS: Op = Op::method(
    "AlgebraicNumber.native_coeffs",
    "sympy.core.numbers.AlgebraicNumber.native_coeffs",
    "AlgebraicNumber",
    &[pos("self", Ty::Any)],
    Ty::Any,
    algebraicnumber_native_coeffs,
)
.borrow_objects();

fn algebraicnumber_native_coeffs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(c, &get(c, &a.value(0), "rep")?, "all_coeffs", vec![])
}

/// `to_algebraic_integer(self)`
pub static ALGEBRAICNUMBER_TO_ALGEBRAIC_INTEGER: Op = Op::method(
    "AlgebraicNumber.to_algebraic_integer",
    "sympy.core.numbers.AlgebraicNumber.to_algebraic_integer",
    "AlgebraicNumber",
    &[pos("self", Ty::Any)],
    Ty::Any,
    algebraicnumber_to_algebraic_integer,
)
.borrow_objects();

fn algebraicnumber_to_algebraic_integer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let f = get(c, &this, "minpoly")?;
    if c.host.eq(&method(c, &f, "LC", vec![])?, &Value::int(1))? {
        return Ok(this);
    }
    let coeff = power(
        c,
        &method(c, &f, "LC", vec![])?,
        &binary(
            c,
            Arith::Sub,
            &method(c, &f, "degree", vec![])?,
            &Value::int(1),
        )?,
    )?;
    let expr = divide(c, &get(c, &f, "gen")?, &method(c, &f, "LC", vec![])?)?;
    let poly = base::call_global(
        c,
        "sympy.polys.polytools",
        "Poly",
        vec![expr],
        vec![],
        |c, args| {
            let mut xs = vec![Value::Class("Poly".into())];
            xs.extend(args);
            table(c, "Poly.__new__", xs, vec![])
        },
    )?;
    let poly = method(c, &f, "compose", vec![poly])?;
    let mp = binary(c, Arith::Mul, &poly, &coeff)?;
    let root = binary(
        c,
        Arith::Mul,
        &method(c, &f, "LC", vec![])?,
        &get(c, &this, "root")?,
    )?;
    construct(
        c,
        vec![
            Value::Tuple(vec![mp, root]),
            method(c, &this, "coeffs", vec![])?,
        ],
        vec![],
    )
}

/// `_eval_simplify(self, **kwargs)`
pub static ALGEBRAICNUMBER_EVAL_SIMPLIFY: Op = Op::method(
    "AlgebraicNumber._eval_simplify",
    "sympy.core.numbers.AlgebraicNumber._eval_simplify",
    "AlgebraicNumber",
    &[pos("self", Ty::Any), varkw("kwargs")],
    Ty::Any,
    algebraicnumber_eval_simplify,
)
.borrow_objects();

fn algebraicnumber_eval_simplify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let kwargs = Value::Dict(
        a.varkw
            .iter()
            .map(|(k, v)| (Value::str(k), v.clone()))
            .collect(),
    );
    let measure = slot::get_item(c, &kwargs, &Value::str("measure"))?;
    let ratio = slot::get_item(c, &kwargs, &Value::str("ratio"))?;
    let roots = method(c, &get(c, &this, "minpoly")?, "all_roots", vec![])?;
    let cr = base::global_value(
        c,
        "sympy.polys.rootoftools",
        "CRootOf",
        Value::Class("ComplexRootOf".into()),
    )?;
    let mut candidates = vec![];
    for root in crate::object::iter::items(c, &roots)? {
        if c.host
            .truthy(&c.host.rich_compare("!=", &get(c, &root, "func")?, &cr)?)?
        {
            candidates.push(root);
        }
    }
    for root in candidates {
        let diff = binary(c, Arith::Sub, &get(c, &this, "root")?, &root)?;
        let mp = global(c, "sympy.polys", "minpoly", vec![diff], vec![], "minpoly")?;
        if c.host.truthy(&get(c, &mp, "is_Symbol")?)? {
            let measured = c
                .host
                .call_kw_preserving(&measure, vec![root.clone()], vec![])?;
            let original =
                c.host
                    .call_kw_preserving(&measure, vec![get(c, &this, "root")?], vec![])?;
            let limit = binary(c, Arith::Mul, &ratio, &original)?;
            if c.host.compare("<", &measured, &limit)? {
                return construct(c, vec![root], vec![]);
            }
        }
    }
    Ok(this)
}

/// `field_element(self, coeffs)`
pub static ALGEBRAICNUMBER_FIELD_ELEMENT: Op = Op::method(
    "AlgebraicNumber.field_element",
    "sympy.core.numbers.AlgebraicNumber.field_element",
    "AlgebraicNumber",
    &[pos("self", Ty::Any), pos("coeffs", Ty::Any)],
    Ty::Any,
    algebraicnumber_field_element,
)
.borrow_objects();

fn algebraicnumber_field_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let pair = Value::Tuple(vec![get(c, &this, "minpoly")?, get(c, &this, "root")?]);
    construct(
        c,
        vec![pair],
        vec![
            ("coeffs".into(), a.value(1)),
            ("alias".into(), get(c, &this, "alias")?),
        ],
    )
}

/// `primitive_element(self)`
pub static ALGEBRAICNUMBER_PRIMITIVE_ELEMENT: Op = Op::method(
    "AlgebraicNumber.primitive_element",
    "sympy.core.numbers.AlgebraicNumber.primitive_element",
    "AlgebraicNumber",
    &[pos("self", Ty::Any)],
    Ty::Any,
    algebraicnumber_primitive_element,
)
.borrow_objects();

fn algebraicnumber_primitive_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host.truthy(&get(c, &this, "is_primitive_element")?)? {
        return Ok(this);
    }
    method(
        c,
        &this,
        "field_element",
        vec![owned(vec![Value::int(1), Value::int(0)])],
    )
}

/// `to_primitive_element(self, radicals=True)`
pub static ALGEBRAICNUMBER_TO_PRIMITIVE_ELEMENT: Op = Op::method(
    "AlgebraicNumber.to_primitive_element",
    "sympy.core.numbers.AlgebraicNumber.to_primitive_element",
    "AlgebraicNumber",
    &[
        pos("self", Ty::Any),
        opt("radicals", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    algebraicnumber_to_primitive_element,
)
.borrow_objects();

fn algebraicnumber_to_primitive_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host.truthy(&get(c, &this, "is_primitive_element")?)? {
        return Ok(this);
    }
    let mp = method(c, &this, "minpoly_of_element", vec![])?;
    let root = attr::call_kw(
        c,
        &this,
        "to_root",
        vec![],
        vec![("radicals".into(), a.value(1))],
    )?;
    construct(c, vec![Value::Tuple(vec![mp, root])], vec![])
}

/// `minpoly_of_element(self)`
pub static ALGEBRAICNUMBER_MINPOLY_OF_ELEMENT: Op = Op::method(
    "AlgebraicNumber.minpoly_of_element",
    "sympy.core.numbers.AlgebraicNumber.minpoly_of_element",
    "AlgebraicNumber",
    &[pos("self", Ty::Any)],
    Ty::Any,
    algebraicnumber_minpoly_of_element,
)
.borrow_objects();

fn algebraicnumber_minpoly_of_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    minpoly_of_element(c, &a.value(0))
}

/// `to_root(self, radicals=True, minpoly=None)`
pub static ALGEBRAICNUMBER_TO_ROOT: Op = Op::method(
    "AlgebraicNumber.to_root",
    "sympy.core.numbers.AlgebraicNumber.to_root",
    "AlgebraicNumber",
    &[
        pos("self", Ty::Any),
        opt("radicals", Ty::Truthy, Lit::Bool(true)),
        opt("minpoly", Ty::Any, Lit::None),
    ],
    Ty::Any,
    algebraicnumber_to_root,
)
.borrow_objects();

fn algebraicnumber_to_root(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    to_root(c, a)
}

crate::register_ops! {
    ALGEBRAICNUMBER_DUNDER_NEW,
    ALGEBRAICNUMBER_DUNDER_HASH,
    ALGEBRAICNUMBER_EVAL_EVALF,
    ALGEBRAICNUMBER_AS_POLY,
    ALGEBRAICNUMBER_AS_EXPR,
    ALGEBRAICNUMBER_COEFFS,
    ALGEBRAICNUMBER_NATIVE_COEFFS,
    ALGEBRAICNUMBER_TO_ALGEBRAIC_INTEGER,
    ALGEBRAICNUMBER_EVAL_SIMPLIFY,
    ALGEBRAICNUMBER_FIELD_ELEMENT,
    ALGEBRAICNUMBER_PRIMITIVE_ELEMENT,
    ALGEBRAICNUMBER_TO_PRIMITIVE_ELEMENT,
    ALGEBRAICNUMBER_MINPOLY_OF_ELEMENT,
    ALGEBRAICNUMBER_TO_ROOT,
}

use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.core.numbers.AlgebraicNumber",
    name: "AlgebraicNumber",
    module: "sympy.core.numbers",
    properties: &[
        Property {
            name: "is_aliased",
            get: is_aliased,
            set: None,
        },
        Property {
            name: "is_primitive_element",
            get: is_primitive,
            set: None,
        },
    ],
    methods: &[
        &ALGEBRAICNUMBER_DUNDER_NEW,
        &ALGEBRAICNUMBER_DUNDER_HASH,
        &ALGEBRAICNUMBER_EVAL_EVALF,
        &ALGEBRAICNUMBER_AS_POLY,
        &ALGEBRAICNUMBER_AS_EXPR,
        &ALGEBRAICNUMBER_COEFFS,
        &ALGEBRAICNUMBER_NATIVE_COEFFS,
        &ALGEBRAICNUMBER_TO_ALGEBRAIC_INTEGER,
        &ALGEBRAICNUMBER_EVAL_SIMPLIFY,
        &ALGEBRAICNUMBER_FIELD_ELEMENT,
        &ALGEBRAICNUMBER_PRIMITIVE_ELEMENT,
        &ALGEBRAICNUMBER_TO_PRIMITIVE_ELEMENT,
        &ALGEBRAICNUMBER_MINPOLY_OF_ELEMENT,
        &ALGEBRAICNUMBER_TO_ROOT,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::BasicSlots {
        names: &["rep", "root", "alias", "minpoly", "_own_minpoly"],
        dict: false,
    },
    mro: &[],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("is_AlgebraicNumber", || Value::Bool(true)),
        ("is_algebraic", || Value::Bool(true)),
        ("is_number", || Value::Bool(true)),
        ("free_symbols", || {
            Value::Shared(
                crate::object::set::new(
                    &crate::protocols::native_ctx(),
                    crate::object::set::Flavor::Set,
                )
                .expect("empty set")
                .object(),
            )
        }),
    ],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }

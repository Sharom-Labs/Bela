//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_module9::{MODULE, equal, get, helper, is_class, items, method, none, owned, set};
use super::nf_module9::{construct, hnf, matrix_div, method_kw, method_lazy, multiply};
use crate::Arith;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, class, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::raw_ops::binary;
use crate::raw_ops::floor_divide;
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `add(self, other, hnf=True, hnf_modulus=None)`
pub static SUBMODULE_ADD: Op = Op::method(
    "Submodule.add",
    "sympy.polys.numberfields.modules.Submodule.add",
    "Submodule",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("hnf", Ty::Any, Lit::Bool(true)),
        opt("hnf_modulus", Ty::Any, Lit::None),
    ],
    Ty::Any,
    submodule_add,
)
.borrow_objects();

fn submodule_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let d = get(c, &this, "denom")?;
    let e = get(c, &other, "denom")?;
    let modulus = helper(c, "ilcm", vec![d.clone(), e.clone()])?;
    let left = floor_divide(c, &modulus, &d)?;
    let right = floor_divide(c, &modulus, &e)?;
    let matrix = multiply(c, &left, &get(c, &this, "matrix")?)?;
    let mut matrix = method_lazy(c, &matrix, "hstack", || {
        Ok(vec![multiply(c, &right, &get(c, &other, "matrix")?)?])
    })?;
    if c.host.truthy(&a.value(2))? {
        matrix = hnf(c, matrix, a.value(3))?;
    }
    method_kw(
        c,
        &get(c, &this, "parent")?,
        "submodule_from_matrix",
        vec![matrix],
        vec![("denom".into(), modulus)],
    )
}

/// `basis_element_pullbacks(self)`
pub static SUBMODULE_BASIS_ELEMENT_PULLBACKS: Op = Op::method(
    "Submodule.basis_element_pullbacks",
    "sympy.polys.numberfields.modules.Submodule.basis_element_pullbacks",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_basis_element_pullbacks,
)
.borrow_objects();

fn submodule_basis_element_pullbacks(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let basis = method(c, &a.value(0), "basis_elements", vec![])?;
    let iterator = crate::object::iter::of(c, &basis)?;
    let mut elements = vec![];
    while let Some(element) = c.host.next_object(&iterator)? {
        elements.push(method(c, &element, "to_parent", vec![])?);
    }
    Ok(owned(elements))
}

/// `compute_mult_tab(self)`
pub static SUBMODULE_COMPUTE_MULT_TAB: Op = Op::method(
    "Submodule.compute_mult_tab",
    "sympy.polys.numberfields.modules.Submodule.compute_mult_tab",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_compute_mult_tab,
)
.borrow_objects();

fn submodule_compute_mult_tab(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let generators = method(c, &this, "basis_element_pullbacks", vec![])?;
    let table = Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
    let n = get(c, &this, "n")?;
    let index = |v: &Value| -> Result<i64> {
        c.host.index_integer(v)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
        })
    };
    for u in 0..index(&n)? {
        slot::set_item(
            c,
            &table,
            Value::int(u),
            Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object()),
        )?;
        for v in u..index(&n)? {
            let represented = attr::call_lazy(c, &this, "represent", || {
                Ok(vec![multiply(
                    c,
                    &slot::get_item(c, &generators, &Value::int(u))?,
                    &slot::get_item(c, &generators, &Value::int(v))?,
                )?])
            })?;
            let row = method(c, &represented, "flat", vec![])?;
            let target = slot::get_item(c, &table, &Value::int(u))?;
            slot::set_item(c, &target, Value::int(v), row)?;
        }
    }
    set(c, &this, "_mult_tab", table)?;
    Ok(Value::None)
}

/// `discard_before(self, r)`
pub static SUBMODULE_DISCARD_BEFORE: Op = Op::method(
    "Submodule.discard_before",
    "sympy.polys.numberfields.modules.Submodule.discard_before",
    "Submodule",
    &[pos("self", Ty::Any), pos("r", Ty::Any)],
    Ty::Any,
    submodule_discard_before,
)
.borrow_objects();

fn submodule_discard_before(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let r = a.value(1);
    let matrix = super::nf_module9::columns_from(c, &get(c, &this, "matrix")?, r.clone())?;
    let size = binary(c, Arith::Sub, &get(c, &this, "n")?, &r)?;
    let mut table = Value::None;
    let old = get(c, &this, "_mult_tab")?;
    if !none(c, &old) {
        table = Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
        let size = c.host.index_integer(&size)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
        for u in 0..size {
            slot::set_item(
                c,
                &table,
                Value::int(u),
                Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object()),
            )?;
            for v in u..size {
                let row = slot::get_item(c, &old, &binary(c, Arith::Add, &r, &Value::int(u))?)?;
                let row = slot::get_item(c, &row, &binary(c, Arith::Add, &r, &Value::int(v))?)?;
                let sliced = slot::get_item(
                    c,
                    &row,
                    &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                        start: r.clone(),
                        stop: Value::None,
                        step: Value::None,
                        original: None,
                    })),
                )?;
                let target = slot::get_item(c, &table, &Value::int(u))?;
                slot::set_item(c, &target, Value::int(v), sliced)?;
            }
        }
    }
    construct(
        c,
        "Submodule",
        vec![get(c, &this, "parent")?, matrix],
        vec![
            ("denom".into(), get(c, &this, "denom")?),
            ("mult_tab".into(), table),
        ],
    )
}

/// `element_from_rational(self, a)`
pub static SUBMODULE_ELEMENT_FROM_RATIONAL: Op = Op::method(
    "Submodule.element_from_rational",
    "sympy.polys.numberfields.modules.Submodule.element_from_rational",
    "Submodule",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    submodule_element_from_rational,
)
.borrow_objects();

fn submodule_element_from_rational(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host
        .truthy(&method(c, &this, "starts_with_unity", vec![])?)?
    {
        let first = c.host.call_object(&this, vec![Value::int(0)])?;
        return super::nf_module9::multiply(c, &first, &a.value(1));
    }
    method(
        c,
        &get(c, &this, "parent")?,
        "element_from_rational",
        vec![a.value(1)],
    )
}

/// `is_compat_submodule(self, other)`
pub static SUBMODULE_IS_COMPAT_SUBMODULE: Op = Op::method(
    "Submodule.is_compat_submodule",
    "sympy.polys.numberfields.modules.Submodule.is_compat_submodule",
    "Submodule",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    submodule_is_compat_submodule,
)
.borrow_objects();

fn submodule_is_compat_submodule(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    Ok(Value::Bool(
        is_class(c, &other, "Submodule")?
            && equal(
                c,
                &get(c, &other, "parent")?,
                &get(c, &a.value(0), "parent")?,
            )?,
    ))
}

/// `is_power_basis_submodule(self)`
pub static SUBMODULE_IS_POWER_BASIS_SUBMODULE: Op = Op::method(
    "Submodule.is_power_basis_submodule",
    "sympy.polys.numberfields.modules.Submodule.is_power_basis_submodule",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_is_power_basis_submodule,
)
.borrow_objects();

fn submodule_is_power_basis_submodule(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(is_class(
        c,
        &get(c, &a.value(0), "parent")?,
        "PowerBasis",
    )?))
}

/// `is_sq_maxrank_HNF(self)`
pub static SUBMODULE_IS_SQ_MAXRANK_HNF: Op = Op::method(
    "Submodule.is_sq_maxrank_HNF",
    "sympy.polys.numberfields.modules.Submodule.is_sq_maxrank_HNF",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_is_sq_maxrank_hnf,
)
.borrow_objects();

fn submodule_is_sq_maxrank_hnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if none(c, &get(c, &this, "_is_sq_maxrank_HNF")?) {
        let result = helper(c, "is_sq_maxrank_HNF", vec![get(c, &this, "_matrix")?])?;
        set(c, &this, "_is_sq_maxrank_HNF", result)?;
    }
    get(c, &this, "_is_sq_maxrank_HNF")
}

/// `mul(self, other, hnf=True, hnf_modulus=None)`
pub static SUBMODULE_MUL: Op = Op::method(
    "Submodule.mul",
    "sympy.polys.numberfields.modules.Submodule.mul",
    "Submodule",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("hnf", Ty::Any, Lit::Bool(true)),
        opt("hnf_modulus", Ty::Any, Lit::None),
    ],
    Ty::Any,
    submodule_mul,
)
.borrow_objects();

fn submodule_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if c.host.truthy(&helper(c, "is_rat", vec![other.clone()])?)? {
        let pair = items(c, &helper(c, "get_num_denom", vec![other])?)?;
        let (a, b) = (&pair[0], &pair[1]);
        if equal(c, a, b)? && equal(c, b, &Value::int(1))? {
            return Ok(this);
        }
        let parent = get(c, &this, "parent")?;
        let matrix = multiply(c, &get(c, &this, "matrix")?, a)?;
        let denom = multiply(c, &get(c, &this, "denom")?, b)?;
        let result = construct(
            c,
            "Submodule",
            vec![parent, matrix],
            vec![("denom".into(), denom), ("mult_tab".into(), Value::None)],
        )?;
        return method(c, &result, "reduced", vec![]);
    }
    let generators = if is_class(c, &other, "ModuleElement")?
        && equal(c, &get(c, &other, "module")?, &get(c, &this, "parent")?)?
    {
        let basis = method(c, &this, "basis_element_pullbacks", vec![])?;
        let iterator = crate::object::iter::of(c, &basis)?;
        let mut values = vec![];
        while let Some(e) = c.host.next_object(&iterator)? {
            values.push(multiply(c, &other, &e)?);
        }
        owned(values)
    } else if c.host.truthy(&method(
        c,
        &this,
        "is_compat_submodule",
        vec![other.clone()],
    )?)? {
        let left = method(c, &this, "basis_element_pullbacks", vec![])?;
        let right = method(c, &other, "basis_element_pullbacks", vec![])?;
        let left = crate::object::iter::of(c, &left)?;
        let mut values = vec![];
        while let Some(l) = c.host.next_object(&left)? {
            let right = crate::object::iter::of(c, &right)?;
            while let Some(r) = c.host.next_object(&right)? {
                values.push(multiply(c, &l, &r)?);
            }
        }
        owned(values)
    } else {
        return Ok(Value::NotImplemented);
    };
    method_kw(
        c,
        &get(c, &this, "parent")?,
        "submodule_from_gens",
        vec![generators],
        vec![
            ("hnf".into(), a.value(2)),
            ("hnf_modulus".into(), a.value(3)),
        ],
    )
}

/// `mult_tab(self)`
pub static SUBMODULE_MULT_TAB: Op = Op::method(
    "Submodule.mult_tab",
    "sympy.polys.numberfields.modules.Submodule.mult_tab",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_mult_tab,
)
.borrow_objects();

fn submodule_mult_tab(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if none(c, &get(c, &this, "_mult_tab")?) {
        method(c, &this, "compute_mult_tab", vec![])?;
    }
    get(c, &this, "_mult_tab")
}

/// `reduce_element(self, elt)`
pub static SUBMODULE_REDUCE_ELEMENT: Op = Op::method(
    "Submodule.reduce_element",
    "sympy.polys.numberfields.modules.Submodule.reduce_element",
    "Submodule",
    &[pos("self", Ty::Any), pos("elt", Ty::Any)],
    Ty::Any,
    submodule_reduce_element,
)
.borrow_objects();

fn submodule_reduce_element(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let elt = a.value(1);
    if !equal(c, &get(c, &elt, "module")?, &get(c, &this, "parent")?)? {
        return Err(Error::NotImplemented(String::new()).into());
    }
    if !c
        .host
        .truthy(&method(c, &this, "is_sq_maxrank_HNF", vec![])?)?
    {
        let msg = "Reduction not implemented unless matrix square max-rank HNF";
        return Err(crate::error::NativeError::Raised {
            module: "sympy.polys.numberfields.exceptions",
            class: "StructureError",
            args: vec![Value::str(msg)],
            message: msg.into(),
        });
    }
    let basis = method(c, &this, "basis_element_pullbacks", vec![])?;
    let mut element = elt;
    let n = binary(c, Arith::Sub, &get(c, &this, "n")?, &Value::int(1))?;
    let n =
        c.host.index_integer(&n)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
    for i in (0..=n).rev() {
        let b = slot::get_item(c, &basis, &Value::int(i))?;
        let numerator = multiply(
            c,
            &slot::get_item(c, &get(c, &element, "coeffs")?, &Value::int(i))?,
            &get(c, &b, "denom")?,
        )?;
        let denominator = multiply(
            c,
            &slot::get_item(c, &get(c, &b, "coeffs")?, &Value::int(i))?,
            &get(c, &element, "denom")?,
        )?;
        let q = floor_divide(c, &numerator, &denominator)?;
        element = binary(c, Arith::Sub, &element, &multiply(c, &q, &b)?)?;
    }
    Ok(element)
}

/// `reduced(self)`
pub static SUBMODULE_REDUCED: Op = Op::method(
    "Submodule.reduced",
    "sympy.polys.numberfields.modules.Submodule.reduced",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_reduced,
)
.borrow_objects();

fn submodule_reduced(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if equal(c, &get(c, &this, "denom")?, &Value::int(1))? {
        return Ok(this);
    }
    let mut args = vec![get(c, &this, "denom")?];
    args.extend(items(c, &get(c, &this, "coeffs")?)?);
    let gcd = helper(c, "igcd", args)?;
    if equal(c, &gcd, &Value::int(1))? {
        return Ok(this);
    }
    let cls = crate::object::base::type_of(c, &this)?;
    let parent = get(c, &this, "parent")?;
    let divided = matrix_div(c, &get(c, &this, "matrix")?, &gcd)?;
    let zz = crate::object::base::global_value(
        c,
        MODULE,
        "ZZ",
        Value::Domain(bela_polys::domain::Dom::ZZ),
    )?;
    let matrix = method(c, &divided, "convert_to", vec![zz])?;
    let denom = floor_divide(c, &get(c, &this, "denom")?, &gcd)?;
    let table = get(c, &this, "_mult_tab")?;
    crate::object::base::construct(
        c,
        &cls,
        vec![parent, matrix],
        vec![("denom".into(), denom), ("mult_tab".into(), table)],
    )
}

/// `represent(self, elt)`
pub static SUBMODULE_REPRESENT: Op = Op::method(
    "Submodule.represent",
    "sympy.polys.numberfields.modules.Submodule.represent",
    "Submodule",
    &[pos("self", Ty::Any), pos("elt", Ty::Any)],
    Ty::Any,
    submodule_represent,
)
.borrow_objects();

fn submodule_represent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let elt = a.value(1);
    if equal(c, &get(c, &elt, "module")?, &this)? {
        return method(c, &elt, "column", vec![]);
    }
    if equal(c, &get(c, &elt, "module")?, &get(c, &this, "parent")?)? {
        let attempt = (|| -> Result<Value> {
            let matrix = get(c, &this, "QQ_matrix")?;
            let column = get(c, &elt, "QQ_col")?;
            let solved = method(c, &matrix, "_solve", vec![column])?;
            let solution = slot::get_item(c, &solved, &Value::int(0))?;
            let solution = method(c, &solution, "transpose", vec![])?;
            let zz = crate::object::base::global_value(
                c,
                MODULE,
                "ZZ",
                Value::Domain(bela_polys::domain::Dom::ZZ),
            )?;
            method(c, &solution, "convert_to", vec![zz])
        })();
        return match attempt {
            Err(e) if super::nf_module9::is_bad_input(c, &e)? => {
                Err(closure("Element outside QQ-span of this basis."))
            }
            Err(e) if c.host.is_coercion_error(&e) => {
                Err(closure("Element in QQ-span but not ZZ-span of this basis."))
            }
            result => result,
        };
    }
    if is_class(c, &get(c, &this, "parent")?, "Submodule")? {
        let coeffs = method(c, &get(c, &this, "parent")?, "represent", vec![elt])?;
        let parent = c
            .host
            .call_object(&get(c, &this, "parent")?, vec![coeffs])?;
        return method(c, &this, "represent", vec![parent]);
    }
    Err(closure("Element outside ancestor chain of this module."))
}

/// `starts_with_unity(self)`
pub static SUBMODULE_STARTS_WITH_UNITY: Op = Op::method(
    "Submodule.starts_with_unity",
    "sympy.polys.numberfields.modules.Submodule.starts_with_unity",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_starts_with_unity,
)
.borrow_objects();

fn submodule_starts_with_unity(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if none(c, &get(c, &this, "_starts_with_unity")?) {
        let first = c.host.call_object(&this, vec![Value::int(0)])?;
        let equiv = method(c, &first, "equiv", vec![Value::int(1)])?;
        set(c, &this, "_starts_with_unity", equiv)?;
    }
    get(c, &this, "_starts_with_unity")
}

crate::register_ops! {
    SUBMODULE_DUNDER_RMUL,
    SUBMODULE_DUNDER_RADD,
 SUBMODULE_DUNDER_ADD, SUBMODULE_DUNDER_MUL,
    SUBMODULE_ADD,
    SUBMODULE_BASIS_ELEMENT_PULLBACKS,
    SUBMODULE_COMPUTE_MULT_TAB,
    SUBMODULE_DISCARD_BEFORE,
    SUBMODULE_ELEMENT_FROM_RATIONAL,
    SUBMODULE_IS_COMPAT_SUBMODULE,
    SUBMODULE_IS_POWER_BASIS_SUBMODULE,
    SUBMODULE_IS_SQ_MAXRANK_HNF,
    SUBMODULE_MUL,
    SUBMODULE_MULT_TAB,
    SUBMODULE_REDUCE_ELEMENT,
    SUBMODULE_REDUCED,
    SUBMODULE_REPRESENT,
    SUBMODULE_STARTS_WITH_UNITY,
    SUBMODULE_INIT,
    SUBMODULE_REPR,
    SUBMODULE_EQ,
    SUBMODULE_FIRST_POWER,
}

/// `__init__(self, parent, matrix, denom=1, mult_tab=None)`
pub static SUBMODULE_INIT: Op = Op::method(
    "Submodule.__init__",
    "sympy.polys.numberfields.modules.Submodule.__init__",
    "Submodule",
    &[
        pos("self", Ty::Any),
        pos("parent", Ty::Any),
        pos("matrix", Ty::Any),
        opt("denom", Ty::Any, Lit::Int(1)),
        opt("mult_tab", Ty::Any, Lit::None),
    ],
    Ty::Any,
    submodule_init,
)
.borrow_objects();

fn submodule_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    set(c, &this, "_parent", a.value(1))?;
    set(c, &this, "_matrix", a.value(2))?;
    set(c, &this, "_denom", a.value(3))?;
    set(c, &this, "_mult_tab", a.value(4))?;
    let n = slot::get_item(c, &get(c, &a.value(2), "shape")?, &Value::int(1))?;
    set(c, &this, "_n", n)?;
    for field in ["_QQ_matrix", "_starts_with_unity", "_is_sq_maxrank_HNF"] {
        set(c, &this, field, Value::None)?;
    }
    Ok(Value::None)
}

/// `__repr__(self)`
pub static SUBMODULE_REPR: Op = Op::method(
    "Submodule.__repr__",
    "sympy.polys.numberfields.modules.Submodule.__repr__",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_repr,
)
.borrow_objects();

fn submodule_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let matrix = method(c, &get(c, &this, "matrix")?, "transpose", vec![])?;
    let matrix = method(c, &matrix, "to_Matrix", vec![])?;
    let lists = if !c.host.exports_containers() {
        let m = crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
            c.core,
            c.host,
            "matrix.data",
            &matrix,
        )?;
        let rows = (0..m.rows)
            .map(|i| {
                Value::List(
                    m.data[i * m.cols..(i + 1) * m.cols]
                        .iter()
                        .cloned()
                        .map(Value::Expr)
                        .collect(),
                )
            })
            .collect();
        Value::List(rows)
    } else {
        method(c, &matrix, "tolist", vec![])?
    };
    let mut text = format!("Submodule{}", c.host.repr(&lists)?);
    if c.host
        .compare(">", &get(c, &this, "denom")?, &Value::int(1))?
    {
        text.push('/');
        text.push_str(&c.host.format_object(&get(c, &this, "denom")?)?);
    }
    Ok(Value::str(&text))
}

/// `__eq__(self, other)`
pub static SUBMODULE_EQ: Op = Op::method(
    "Submodule.__eq__",
    "sympy.polys.numberfields.modules.Submodule.__eq__",
    "Submodule",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    submodule_eq,
)
.borrow_objects();

fn submodule_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.truthy(&method(
        c,
        &a.value(0),
        "is_compat_submodule",
        vec![a.value(1)],
    )?)? {
        let other = get(c, &a.value(1), "QQ_matrix")?;
        let this = get(c, &a.value(0), "QQ_matrix")?;
        return Ok(Value::Bool(equal(c, &other, &this)?));
    }
    Ok(Value::NotImplemented)
}

/// `_first_power(self)`
pub static SUBMODULE_FIRST_POWER: Op = Op::method(
    "Submodule._first_power",
    "sympy.polys.numberfields.modules.Submodule._first_power",
    "Submodule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodule_first_power,
)
.borrow_objects();

fn submodule_first_power(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(a.value(0))
}

// new-op normalizes add and __add__ to the same Rust identifier; distinct
// identifiers retain the two distinct source operations and signatures.
pub static SUBMODULE_DUNDER_ADD: Op = Op::method(
    "Submodule.__add__",
    "sympy.polys.numberfields.modules.Submodule.__add__",
    "Submodule",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        if c.host.truthy(&method(
            c,
            &a.value(0),
            "is_compat_submodule",
            vec![a.value(1)],
        )?)? {
            return method(c, &a.value(0), "add", vec![a.value(1)]);
        }
        Ok(Value::NotImplemented)
    },
)
.borrow_objects();
pub static SUBMODULE_DUNDER_MUL: Op = Op::method(
    "Submodule.__mul__",
    "sympy.polys.numberfields.modules.Submodule.__mul__",
    "Submodule",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| method(c, &a.value(0), "mul", vec![a.value(1)]),
)
.borrow_objects();

fn n_property(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, v, "_n")
}
fn parent(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, v, "_parent")
}
fn matrix(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, v, "_matrix")
}
fn denominator(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, v, "_denom")
}
fn coefficients(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    method(c, &get(c, v, "matrix")?, "flat", vec![])
}
fn rational_matrix(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if none(c, &get(c, v, "_QQ_matrix")?) {
        let matrix = get(c, v, "matrix")?;
        let denom = get(c, v, "denom")?;
        let divided = super::nf_module9::matrix_div(c, &matrix, &denom)?;
        let dense = method(c, &divided, "to_dense", vec![])?;
        set(c, v, "_QQ_matrix", dense)?;
    }
    get(c, v, "_QQ_matrix")
}
pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.polys.numberfields.modules.Submodule",
    name: "Submodule",
    module: MODULE,
    properties: &[
        class::Property {
            name: "n",
            get: n_property,
            set: None,
        },
        class::Property {
            name: "parent",
            get: parent,
            set: None,
        },
        class::Property {
            name: "matrix",
            get: matrix,
            set: None,
        },
        class::Property {
            name: "denom",
            get: denominator,
            set: None,
        },
        class::Property {
            name: "coeffs",
            get: coefficients,
            set: None,
        },
        class::Property {
            name: "QQ_matrix",
            get: rational_matrix,
            set: None,
        },
    ],
    methods: &[
        &SUBMODULE_DUNDER_RMUL,
        &SUBMODULE_DUNDER_RADD,
        &SUBMODULE_ADD,
        &SUBMODULE_BASIS_ELEMENT_PULLBACKS,
        &SUBMODULE_COMPUTE_MULT_TAB,
        &SUBMODULE_DISCARD_BEFORE,
        &SUBMODULE_ELEMENT_FROM_RATIONAL,
        &SUBMODULE_IS_COMPAT_SUBMODULE,
        &SUBMODULE_IS_POWER_BASIS_SUBMODULE,
        &SUBMODULE_IS_SQ_MAXRANK_HNF,
        &SUBMODULE_MUL,
        &SUBMODULE_MULT_TAB,
        &SUBMODULE_REDUCE_ELEMENT,
        &SUBMODULE_REDUCED,
        &SUBMODULE_REPRESENT,
        &SUBMODULE_STARTS_WITH_UNITY,
        &SUBMODULE_INIT,
        &SUBMODULE_REPR,
        &SUBMODULE_EQ,
        &SUBMODULE_FIRST_POWER,
        &SUBMODULE_DUNDER_ADD,
        &SUBMODULE_DUNDER_MUL,
    ],
};
static SHAPE: class::Shape = class::Shape {
    class: &CLASS,
    layout: class::Layout::Dict,
    mro: &[&super::nf_module9::CLASS, &super::integer_powerable9::CLASS],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}

fn closure(msg: &'static str) -> crate::error::NativeError {
    crate::error::NativeError::Raised {
        module: "sympy.polys.numberfields.exceptions",
        class: "ClosureFailure",
        args: vec![Value::str(msg)],
        message: msg.into(),
    }
}

pub static SUBMODULE_DUNDER_RADD: Op = Op::alias(
    &SUBMODULE_DUNDER_ADD,
    "Submodule.__radd__",
    "sympy.polys.numberfields.modules.Submodule.__radd__",
    "Submodule",
);

pub static SUBMODULE_DUNDER_RMUL: Op = Op::alias(
    &SUBMODULE_DUNDER_MUL,
    "Submodule.__rmul__",
    "sympy.polys.numberfields.modules.Submodule.__rmul__",
    "Submodule",
);

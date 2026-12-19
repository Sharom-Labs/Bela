//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_module9::negate;
use super::nf_module9::{MODULE, get, helper, method, method_kw, none, set};
use super::nf_module9::{equal, is_class, items, matrix_div, multiply, owned};
use crate::Arith;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, iter, slot};
use crate::object::{base, class};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::raw_ops::binary;
use crate::raw_ops::floor_divide;
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `column(self, domain=None)`
pub static MODULEELEMENT_COLUMN: Op = Op::method(
    "NFModuleElement.column",
    "sympy.polys.numberfields.modules.ModuleElement.column",
    "NFModuleElement",
    &[pos("self", Ty::Any), opt("domain", Ty::Any, Lit::None)],
    Ty::Any,
    moduleelement_column,
)
.borrow_objects();

fn moduleelement_column(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let col = get(c, &a.value(0), "col")?;
    let domain = a.value(1);
    if none(c, &domain) {
        method(c, &col, "copy", vec![])
    } else {
        method(c, &col, "convert_to", vec![domain])
    }
}

/// `equiv(self, other)`
pub static MODULEELEMENT_EQUIV: Op = Op::method(
    "NFModuleElement.equiv",
    "sympy.polys.numberfields.modules.ModuleElement.equiv",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_equiv,
)
.borrow_objects();

fn moduleelement_equiv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if equal(c, &this, &other)? {
        return Ok(Value::Bool(true));
    }
    if is_class(c, &other, "ModuleElement")? {
        let pair = method(c, &this, "unify", vec![other])?;
        let pair = items(c, &pair)?;
        return Ok(Value::Bool(equal(c, &pair[0], &pair[1])?));
    }
    if c.host.truthy(&helper(c, "is_rat", vec![other.clone()])?)? {
        if is_class(c, &this, "PowerBasisElement")? {
            let one = c
                .host
                .call_object(&get(c, &this, "module")?, vec![Value::int(0)])?;
            return Ok(Value::Bool(equal(c, &this, &multiply(c, &one, &other)?)?));
        }
        return method(
            c,
            &method(c, &this, "over_power_basis", vec![])?,
            "equiv",
            vec![other],
        );
    }
    Ok(Value::Bool(false))
}

/// `from_int_list(cls, module, coeffs, denom=1)`
pub static MODULEELEMENT_FROM_INT_LIST: Op = Op::method(
    "NFModuleElement.from_int_list",
    "sympy.polys.numberfields.modules.ModuleElement.from_int_list",
    "NFModuleElement",
    &[
        pos("cls", Ty::Any),
        pos("module", Ty::Any),
        pos("coeffs", Ty::Any),
        opt("denom", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    moduleelement_from_int_list,
)
.classmethod()
.borrow_objects();

fn moduleelement_from_int_list(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let col = helper(c, "to_col", vec![a.value(2)])?;
    base::construct(
        c,
        &a.value(0),
        vec![a.value(1), col],
        vec![("denom".into(), a.value(3))],
    )
}

/// `is_compat(self, other)`
pub static MODULEELEMENT_IS_COMPAT: Op = Op::method(
    "NFModuleElement.is_compat",
    "sympy.polys.numberfields.modules.ModuleElement.is_compat",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_is_compat,
)
.borrow_objects();

fn moduleelement_is_compat(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    if !super::nf_module9::is_class(c, &other, "ModuleElement")? {
        return Ok(Value::Bool(false));
    }
    Ok(Value::Bool(super::nf_module9::equal(
        c,
        &get(c, &other, "module")?,
        &get(c, &a.value(0), "module")?,
    )?))
}

/// `over_power_basis(self)`
pub static MODULEELEMENT_OVER_POWER_BASIS: Op = Op::method(
    "NFModuleElement.over_power_basis",
    "sympy.polys.numberfields.modules.ModuleElement.over_power_basis",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_over_power_basis,
)
.borrow_objects();

fn moduleelement_over_power_basis(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut element = a.value(0);
    while !is_class(c, &get(c, &element, "module")?, "PowerBasis")? {
        element = method(c, &element, "to_parent", vec![])?;
    }
    Ok(element)
}

/// `reduced(self)`
pub static MODULEELEMENT_REDUCED: Op = Op::method(
    "NFModuleElement.reduced",
    "sympy.polys.numberfields.modules.ModuleElement.reduced",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_reduced,
)
.borrow_objects();

fn moduleelement_reduced(c: &Ctx<'_>, a: &Args) -> Result<Value> {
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
    let cls = base::type_of(c, &this)?;
    let module = get(c, &this, "module")?;
    let col = matrix_div(c, &get(c, &this, "col")?, &gcd)?;
    let zz = base::global_value(c, MODULE, "ZZ", Value::Domain(bela_polys::domain::Dom::ZZ))?;
    let col = method(c, &col, "convert_to", vec![zz])?;
    let denom = floor_divide(c, &get(c, &this, "denom")?, &gcd)?;
    base::construct(c, &cls, vec![module, col], vec![("denom".into(), denom)])
}

/// `reduced_mod_p(self, p)`
pub static MODULEELEMENT_REDUCED_MOD_P: Op = Op::method(
    "NFModuleElement.reduced_mod_p",
    "sympy.polys.numberfields.modules.ModuleElement.reduced_mod_p",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    moduleelement_reduced_mod_p,
)
.borrow_objects();

fn moduleelement_reduced_mod_p(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let module = get(c, &this, "module")?;
    let col = get(c, &this, "col")?;
    let ff = super::nf_module9::finite_field(c, a.value(1))?;
    let col = method(c, &col, "convert_to", vec![ff])?;
    let zz = base::global_value(c, MODULE, "ZZ", Value::Domain(bela_polys::domain::Dom::ZZ))?;
    let col = method(c, &col, "convert_to", vec![zz])?;
    let denom = get(c, &this, "denom")?;
    make(c, vec![module, col], vec![("denom".into(), denom)])
}

/// `to_ancestor(self, anc)`
pub static MODULEELEMENT_TO_ANCESTOR: Op = Op::method(
    "NFModuleElement.to_ancestor",
    "sympy.polys.numberfields.modules.ModuleElement.to_ancestor",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("anc", Ty::Any)],
    Ty::Any,
    moduleelement_to_ancestor,
)
.borrow_objects();

fn moduleelement_to_ancestor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let ancestor = a.value(1);
    if equal(c, &ancestor, &get(c, &this, "module")?)? {
        return Ok(this);
    }
    let parent = method(c, &this, "to_parent", vec![])?;
    method(c, &parent, "to_ancestor", vec![ancestor])
}

/// `to_parent(self)`
pub static MODULEELEMENT_TO_PARENT: Op = Op::method(
    "NFModuleElement.to_parent",
    "sympy.polys.numberfields.modules.ModuleElement.to_parent",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_to_parent,
)
.borrow_objects();

fn moduleelement_to_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !is_class(c, &get(c, &this, "module")?, "Submodule")? {
        return Err(Error::InvalidArgument("Not an element of a Submodule.".into()).into());
    }
    let module = get(c, &get(c, &this, "module")?, "parent")?;
    let matrix = get(c, &get(c, &this, "module")?, "matrix")?;
    let col = get(c, &this, "col")?;
    let col = multiply(c, &matrix, &col)?;
    let denom = multiply(
        c,
        &get(c, &get(c, &this, "module")?, "denom")?,
        &get(c, &this, "denom")?,
    )?;
    make(c, vec![module, col], vec![("denom".into(), denom)])
}

/// `unify(self, other)`
pub static MODULEELEMENT_UNIFY: Op = Op::method(
    "NFModuleElement.unify",
    "sympy.polys.numberfields.modules.ModuleElement.unify",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_unify,
)
.borrow_objects();

fn moduleelement_unify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if equal(c, &get(c, &this, "module")?, &get(c, &other, "module")?)? {
        return Ok(Value::Tuple(vec![this, other]));
    }
    let module = get(c, &this, "module")?;
    let common = attr::call_lazy(c, &module, "nearest_common_ancestor", || {
        Ok(vec![get(c, &other, "module")?])
    })?;
    if !none(c, &common) {
        return Ok(Value::Tuple(vec![
            method(c, &this, "to_ancestor", vec![common.clone()])?,
            method(c, &other, "to_ancestor", vec![common])?,
        ]));
    }
    Err(crate::error::NativeError::Raised {
        module: "sympy.polys.polyerrors",
        class: "UnificationFailed",
        args: vec![Value::str(&format!(
            "Cannot unify {} with {}",
            c.host.format_object(&this)?,
            c.host.format_object(&other)?
        ))],
        message: format!(
            "Cannot unify {} with {}",
            c.host.format_object(&this)?,
            c.host.format_object(&other)?
        ),
    })
}

crate::register_ops! {
    MODULEELEMENT_RMUL,
    MODULEELEMENT_RADD,
    MODULEELEMENT_COLUMN,
    MODULEELEMENT_EQUIV,
    MODULEELEMENT_FROM_INT_LIST,
    MODULEELEMENT_IS_COMPAT,
    MODULEELEMENT_OVER_POWER_BASIS,
    MODULEELEMENT_REDUCED,
    MODULEELEMENT_REDUCED_MOD_P,
    MODULEELEMENT_TO_ANCESTOR,
    MODULEELEMENT_TO_PARENT,
    MODULEELEMENT_UNIFY,
    MODULEELEMENT_INIT,
    MODULEELEMENT_REPR,
    MODULEELEMENT_LEN,
    MODULEELEMENT_EQ,
    MODULEELEMENT_ADD,
    MODULEELEMENT_NEG,
    MODULEELEMENT_SUB,
    MODULEELEMENT_RSUB,
    MODULEELEMENT_MUL,
    MODULEELEMENT_ZEROTH_POWER,
    MODULEELEMENT_FIRST_POWER,
    MODULEELEMENT_FLOORDIV,
    MODULEELEMENT_RFLOORDIV,
    MODULEELEMENT_MOD,
}

/// `__init__(self, module, col, denom=1)`
pub static MODULEELEMENT_INIT: Op = Op::method(
    "NFModuleElement.__init__",
    "sympy.polys.numberfields.modules.ModuleElement.__init__",
    "NFModuleElement",
    &[
        pos("self", Ty::Any),
        pos("module", Ty::Any),
        pos("col", Ty::Any),
        opt("denom", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    moduleelement_init,
)
.borrow_objects();

fn moduleelement_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    set(c, &this, "module", a.value(1))?;
    set(c, &this, "col", a.value(2))?;
    set(c, &this, "denom", a.value(3))?;
    set(c, &this, "_QQ_col", Value::None)?;
    Ok(Value::None)
}

/// `__repr__(self)`
pub static MODULEELEMENT_REPR: Op = Op::method(
    "NFModuleElement.__repr__",
    "sympy.polys.numberfields.modules.ModuleElement.__repr__",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_repr,
)
.borrow_objects();

fn moduleelement_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let col = get(c, &this, "col")?;
    let flat = method(c, &col, "flat", vec![])?;
    let iterator = iter::of(c, &flat)?;
    let mut integers = vec![];
    while let Some(v) = c.host.next_object(&iterator)? {
        integers.push(Value::Int(c.host.int(&v)?));
    }
    let mut text = crate::object::repr::of(c, &owned(integers))?;
    if c.host
        .compare(">", &get(c, &this, "denom")?, &Value::int(1))?
    {
        text.push('/');
        text.push_str(&c.host.format_object(&get(c, &this, "denom")?)?);
    }
    Ok(Value::str(&text))
}

/// `__len__(self)`
pub static MODULEELEMENT_LEN: Op = Op::method(
    "NFModuleElement.__len__",
    "sympy.polys.numberfields.modules.ModuleElement.__len__",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_len,
)
.borrow_objects();

fn moduleelement_len(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    get(c, &a.value(0), "n")
}

/// `__eq__(self, other)`
pub static MODULEELEMENT_EQ: Op = Op::method(
    "NFModuleElement.__eq__",
    "sympy.polys.numberfields.modules.ModuleElement.__eq__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_eq,
)
.borrow_objects();

fn moduleelement_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host
        .truthy(&method(c, &a.value(0), "is_compat", vec![a.value(1)])?)?
    {
        let left = get(c, &a.value(0), "QQ_col")?;
        let right = get(c, &a.value(1), "QQ_col")?;
        return Ok(Value::Bool(super::nf_module9::equal(c, &left, &right)?));
    }
    Ok(Value::NotImplemented)
}

/// `__add__(self, other)`
pub static MODULEELEMENT_ADD: Op = Op::method(
    "NFModuleElement.__add__",
    "sympy.polys.numberfields.modules.ModuleElement.__add__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_add,
)
.borrow_objects();

fn moduleelement_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if c.host
        .truthy(&method(c, &this, "is_compat", vec![other.clone()])?)?
    {
        let d = get(c, &this, "denom")?;
        let e = get(c, &other, "denom")?;
        let m = helper(c, "ilcm", vec![d.clone(), e.clone()])?;
        let u = floor_divide(c, &m, &d)?;
        let v = floor_divide(c, &m, &e)?;
        let left = get(c, &this, "coeffs")?;
        let right = get(c, &other, "coeffs")?;
        let left = iter::of(c, &left)?;
        let right = iter::of(c, &right)?;
        let mut values = vec![];
        loop {
            let Some(l) = c.host.next_object(&left)? else {
                break;
            };
            let Some(r) = c.host.next_object(&right)? else {
                break;
            };
            values.push(binary(
                c,
                Arith::Add,
                &multiply(c, &u, &l)?,
                &multiply(c, &v, &r)?,
            )?);
        }
        let col = helper(c, "to_col", vec![owned(values)])?;
        let cls = base::type_of(c, &this)?;
        let sum = base::construct(
            c,
            &cls,
            vec![get(c, &this, "module")?, col],
            vec![("denom".into(), m)],
        )?;
        return method(c, &sum, "reduced", vec![]);
    }
    if is_class(c, &other, "ModuleElement")? {
        let pair = match method(c, &this, "unify", vec![other]) {
            Err(e) if c.host.is_unification_error(&e) => return Ok(Value::NotImplemented),
            v => v?,
        };
        let pair = items(c, &pair)?;
        return binary(c, Arith::Add, &pair[0], &pair[1]);
    }
    if c.host.truthy(&helper(c, "is_rat", vec![other.clone()])?)? {
        let module = get(c, &this, "module")?;
        let rational = method(c, &module, "element_from_rational", vec![other])?;
        return binary(c, Arith::Add, &this, &rational);
    }
    Ok(Value::NotImplemented)
}

/// `__neg__(self)`
pub static MODULEELEMENT_NEG: Op = Op::method(
    "NFModuleElement.__neg__",
    "sympy.polys.numberfields.modules.ModuleElement.__neg__",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_neg,
)
.borrow_objects();

fn moduleelement_neg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    multiply(c, &a.value(0), &Value::int(-1))
}

/// `__sub__(self, other)`
pub static MODULEELEMENT_SUB: Op = Op::method(
    "NFModuleElement.__sub__",
    "sympy.polys.numberfields.modules.ModuleElement.__sub__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_sub,
)
.borrow_objects();

fn moduleelement_sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(c, Arith::Add, &a.value(0), &negate(c, &a.value(1))?)
}

/// `__rsub__(self, other)`
pub static MODULEELEMENT_RSUB: Op = Op::method(
    "NFModuleElement.__rsub__",
    "sympy.polys.numberfields.modules.ModuleElement.__rsub__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_rsub,
)
.borrow_objects();

fn moduleelement_rsub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    binary(c, Arith::Add, &negate(c, &a.value(0))?, &a.value(1))
}

/// `__mul__(self, other)`
pub static MODULEELEMENT_MUL: Op = Op::method(
    "NFModuleElement.__mul__",
    "sympy.polys.numberfields.modules.ModuleElement.__mul__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    moduleelement_mul,
)
.borrow_objects();

fn moduleelement_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if c.host
        .truthy(&method(c, &this, "is_compat", vec![other.clone()])?)?
    {
        let table = method(c, &get(c, &this, "module")?, "mult_tab", vec![])?;
        let left = method(c, &get(c, &this, "col")?, "flat", vec![])?;
        let right = method(c, &get(c, &other, "col")?, "flat", vec![])?;
        let n = get(c, &this, "n")?;
        let index = |v: &Value| -> Result<i64> {
            c.host.index_integer(v)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
            })
        };
        let coefficients = owned((0..index(&n)?).map(|_| Value::int(0)).collect());
        for u in 0..index(&n)? {
            for v in u..index(&n)? {
                let l = slot::get_item(c, &left, &Value::int(u))?;
                let r = slot::get_item(c, &right, &Value::int(v))?;
                let mut product = multiply(c, &l, &r)?;
                if v > u {
                    let l = slot::get_item(c, &left, &Value::int(v))?;
                    let r = slot::get_item(c, &right, &Value::int(u))?;
                    product = super::nf_module9::inplace_add(c, &product, &multiply(c, &l, &r)?)?;
                }
                if c.host
                    .truthy(&c.host.rich_compare("!=", &product, &Value::int(0))?)?
                {
                    let row = slot::get_item(c, &table, &Value::int(u))?;
                    let row = slot::get_item(c, &row, &Value::int(v))?;
                    for k in 0..index(&n)? {
                        let old = slot::get_item(c, &coefficients, &Value::int(k))?;
                        let scalar = slot::get_item(c, &row, &Value::int(k))?;
                        let value = super::nf_module9::inplace_add(
                            c,
                            &old,
                            &multiply(c, &product, &scalar)?,
                        )?;
                        slot::set_item(c, &coefficients, Value::int(k), value)?;
                    }
                }
            }
        }
        let denominator = multiply(c, &get(c, &this, "denom")?, &get(c, &other, "denom")?)?;
        return method_kw(
            c,
            &this,
            "from_int_list",
            vec![get(c, &this, "module")?, coefficients],
            vec![("denom".into(), denominator)],
        );
    }
    if is_class(c, &other, "ModuleElement")? {
        let pair = match method(c, &this, "unify", vec![other]) {
            Err(e) if c.host.is_unification_error(&e) => return Ok(Value::NotImplemented),
            v => v?,
        };
        let pair = items(c, &pair)?;
        return multiply(c, &pair[0], &pair[1]);
    }
    if c.host.truthy(&helper(c, "is_rat", vec![other.clone()])?)? {
        let pair = helper(c, "get_num_denom", vec![other])?;
        let pair = items(c, &pair)?;
        let (numer, denom) = (&pair[0], &pair[1]);
        if equal(c, numer, denom)? && equal(c, denom, &Value::int(1))? {
            return Ok(this);
        }
        let module = get(c, &this, "module")?;
        let col = multiply(c, &get(c, &this, "col")?, numer)?;
        let denominator = multiply(c, &get(c, &this, "denom")?, denom)?;
        let element = make(c, vec![module, col], vec![("denom".into(), denominator)])?;
        return method(c, &element, "reduced", vec![]);
    }
    Ok(Value::NotImplemented)
}

/// `_zeroth_power(self)`
pub static MODULEELEMENT_ZEROTH_POWER: Op = Op::method(
    "NFModuleElement._zeroth_power",
    "sympy.polys.numberfields.modules.ModuleElement._zeroth_power",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_zeroth_power,
)
.borrow_objects();

fn moduleelement_zeroth_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(c, &get(c, &a.value(0), "module")?, "one", vec![])
}

/// `_first_power(self)`
pub static MODULEELEMENT_FIRST_POWER: Op = Op::method(
    "NFModuleElement._first_power",
    "sympy.polys.numberfields.modules.ModuleElement._first_power",
    "NFModuleElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    moduleelement_first_power,
)
.borrow_objects();

fn moduleelement_first_power(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(a.value(0))
}

/// `__floordiv__(self, a)`
pub static MODULEELEMENT_FLOORDIV: Op = Op::method(
    "NFModuleElement.__floordiv__",
    "sympy.polys.numberfields.modules.ModuleElement.__floordiv__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    moduleelement_floordiv,
)
.borrow_objects();

fn moduleelement_floordiv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let divisor = a.value(1);
    if c.host
        .truthy(&helper(c, "is_rat", vec![divisor.clone()])?)?
    {
        let inverse = super::nf_module9::inverse_rational(c, &divisor)?;
        return multiply(c, &this, &inverse);
    }
    if is_class(c, &divisor, "ModuleElement")? {
        return multiply(c, &this, &floor_divide(c, &Value::int(1), &divisor)?);
    }
    Ok(Value::NotImplemented)
}

/// `__rfloordiv__(self, a)`
pub static MODULEELEMENT_RFLOORDIV: Op = Op::method(
    "NFModuleElement.__rfloordiv__",
    "sympy.polys.numberfields.modules.ModuleElement.__rfloordiv__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    moduleelement_rfloordiv,
)
.borrow_objects();

fn moduleelement_rfloordiv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    floor_divide(
        c,
        &a.value(1),
        &method(c, &a.value(0), "over_power_basis", vec![])?,
    )
}

/// `__mod__(self, m)`
pub static MODULEELEMENT_MOD: Op = Op::method(
    "NFModuleElement.__mod__",
    "sympy.polys.numberfields.modules.ModuleElement.__mod__",
    "NFModuleElement",
    &[pos("self", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    moduleelement_mod,
)
.borrow_objects();

fn moduleelement_mod(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut modulus = a.value(1);
    if c.host
        .truthy(&helper(c, "is_rat", vec![modulus.clone()])?)?
    {
        let whole = method(c, &get(c, &this, "module")?, "whole_submodule", vec![])?;
        modulus = multiply(c, &modulus, &whole)?;
    }
    if is_class(c, &modulus, "Submodule")?
        && equal(c, &get(c, &modulus, "parent")?, &get(c, &this, "module")?)?
    {
        return method(c, &modulus, "reduce_element", vec![this]);
    }
    Ok(Value::NotImplemented)
}

fn n_property(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, &get(c, v, "module")?, "n")
}
fn coefficients(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    method(c, &get(c, v, "col")?, "flat", vec![])
}
fn rational_column(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if none(c, &get(c, v, "_QQ_col")?) {
        let col = get(c, v, "col")?;
        let denom = get(c, v, "denom")?;
        let matrix = super::nf_module9::matrix_div(c, &col, &denom)?;
        let dense = method(c, &matrix, "to_dense", vec![])?;
        set(c, v, "_QQ_col", dense)?;
    }
    get(c, v, "_QQ_col")
}
pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.polys.numberfields.modules.ModuleElement",
    name: "ModuleElement",
    module: MODULE,
    properties: &[
        class::Property {
            name: "n",
            get: n_property,
            set: None,
        },
        class::Property {
            name: "coeffs",
            get: coefficients,
            set: None,
        },
        class::Property {
            name: "QQ_col",
            get: rational_column,
            set: None,
        },
    ],
    methods: &[
        &MODULEELEMENT_RMUL,
        &MODULEELEMENT_RADD,
        &MODULEELEMENT_COLUMN,
        &MODULEELEMENT_EQUIV,
        &MODULEELEMENT_FROM_INT_LIST,
        &MODULEELEMENT_IS_COMPAT,
        &MODULEELEMENT_OVER_POWER_BASIS,
        &MODULEELEMENT_REDUCED,
        &MODULEELEMENT_REDUCED_MOD_P,
        &MODULEELEMENT_TO_ANCESTOR,
        &MODULEELEMENT_TO_PARENT,
        &MODULEELEMENT_UNIFY,
        &MODULEELEMENT_INIT,
        &MODULEELEMENT_REPR,
        &MODULEELEMENT_LEN,
        &MODULEELEMENT_EQ,
        &MODULEELEMENT_ADD,
        &MODULEELEMENT_NEG,
        &MODULEELEMENT_SUB,
        &MODULEELEMENT_RSUB,
        &MODULEELEMENT_MUL,
        &MODULEELEMENT_ZEROTH_POWER,
        &MODULEELEMENT_FIRST_POWER,
        &MODULEELEMENT_FLOORDIV,
        &MODULEELEMENT_RFLOORDIV,
        &MODULEELEMENT_MOD,
    ],
};
static SHAPE: class::Shape = class::Shape {
    class: &CLASS,
    layout: class::Layout::Dict,
    mro: &[&super::integer_powerable9::CLASS],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}

fn make(c: &Ctx<'_>, args: Vec<Value>, kw: Vec<(String, Value)>) -> Result<Value> {
    const OP: &str = "make_mod_elt";
    let function = c.host.module_operation(MODULE, OP)?;
    if matches!(function, Value::Builtin(_)) {
        super::nf_module9::table_call(c, &super::nf_module_helpers9::MAKE_MOD_ELT, args, kw)
    } else {
        c.host.call_kw(&function, args, kw)
    }
}

pub static MODULEELEMENT_RADD: Op = Op::alias(
    &MODULEELEMENT_ADD,
    "NFModuleElement.__radd__",
    "sympy.polys.numberfields.modules.ModuleElement.__radd__",
    "NFModuleElement",
);

pub static MODULEELEMENT_RMUL: Op = Op::alias(
    &MODULEELEMENT_MUL,
    "NFModuleElement.__rmul__",
    "sympy.polys.numberfields.modules.ModuleElement.__rmul__",
    "NFModuleElement",
);

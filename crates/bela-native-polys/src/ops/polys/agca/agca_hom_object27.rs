//! Shared-table operations of `sympy.polys.agca.homomorphisms` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, Shape},
    compare, iter, slot,
};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::agca::hom::{Hom, HomKind};
const MODULE: &str = "sympy.polys.agca.homomorphisms";

/// `__init__(self, domain, codomain)`
pub static MODULEHOMOMORPHISM_DUNDER_INIT: Op = Op::method(
    "ModuleHomomorphism.__init__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__init__",
    "ModuleHomomorphism",
    &[
        pos("self", Ty::Any),
        pos("domain", Ty::Any),
        pos("codomain", Ty::Any),
    ],
    Ty::Any,
    modulehomomorphism_dunder_init,
)
.borrow_objects();

fn modulehomomorphism_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for (index, label) in [(1, "Source"), (2, "Target")] {
        if !is_a(c, &a.value(index), "Module")? {
            return Err(Error::Type(format!(
                "{label} must be a module, got {}",
                c.host.to_str(&a.value(index))?
            ))
            .into());
        }
    }
    let domain = a.value(1);
    let codomain = a.value(2);
    let unequal = c.host.rich_compare(
        "!=",
        &attr::get(c, &domain, "ring")?,
        &attr::get(c, &codomain, "ring")?,
    )?;
    if c.truthy(&unequal)? {
        return Err(Error::InvalidArgument(format!(
            "Source and codomain must be over same ring, got {} != {}",
            c.host.to_str(&domain)?,
            c.host.to_str(&codomain)?
        ))
        .into());
    }
    attr::set(c, &this, "domain", domain.clone())?;
    attr::set(c, &this, "codomain", codomain)?;
    attr::set(c, &this, "ring", attr::get(c, &domain, "ring")?)?;
    attr::set(c, &this, "_ker", Value::None)?;
    attr::set(c, &this, "_img", Value::None)?;
    Ok(Value::None)
}

/// `kernel(self)`
pub static MODULEHOMOMORPHISM_KERNEL: Op = Op::method(
    "ModuleHomomorphism.kernel",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.kernel",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_kernel,
)
.borrow_objects();

fn modulehomomorphism_kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "_ker", "_kernel")
}

/// `image(self)`
pub static MODULEHOMOMORPHISM_IMAGE: Op = Op::method(
    "ModuleHomomorphism.image",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.image",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_image,
)
.borrow_objects();

fn modulehomomorphism_image(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    cached(c, &a.value(0), "_img", "_image")
}

/// `_kernel(self)`
pub static MODULEHOMOMORPHISM_KERNEL_METHOD: Op = Op::method(
    "ModuleHomomorphism._kernel",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._kernel",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_kernel_method,
)
.borrow_objects();

fn modulehomomorphism_kernel_method(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_image(self)`
pub static MODULEHOMOMORPHISM_IMAGE_METHOD: Op = Op::method(
    "ModuleHomomorphism._image",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._image",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_image_method,
)
.borrow_objects();

fn modulehomomorphism_image_method(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_restrict_domain(self, sm)`
pub static MODULEHOMOMORPHISM_RESTRICT_DOMAIN: Op = Op::method(
    "ModuleHomomorphism._restrict_domain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._restrict_domain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_restrict_domain,
)
.borrow_objects();

fn modulehomomorphism_restrict_domain(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_restrict_codomain(self, sm)`
pub static MODULEHOMOMORPHISM_RESTRICT_CODOMAIN: Op = Op::method(
    "ModuleHomomorphism._restrict_codomain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._restrict_codomain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_restrict_codomain,
)
.borrow_objects();

fn modulehomomorphism_restrict_codomain(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_quotient_domain(self, sm)`
pub static MODULEHOMOMORPHISM_QUOTIENT_DOMAIN: Op = Op::method(
    "ModuleHomomorphism._quotient_domain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._quotient_domain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_quotient_domain,
)
.borrow_objects();

fn modulehomomorphism_quotient_domain(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_quotient_codomain(self, sm)`
pub static MODULEHOMOMORPHISM_QUOTIENT_CODOMAIN: Op = Op::method(
    "ModuleHomomorphism._quotient_codomain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._quotient_codomain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_quotient_codomain,
)
.borrow_objects();

fn modulehomomorphism_quotient_codomain(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `restrict_domain(self, sm)`
pub static MODULEHOMOMORPHISM_RESTRICT_DOMAIN_METHOD: Op = Op::method(
    "ModuleHomomorphism.restrict_domain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.restrict_domain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_restrict_domain_method,
)
.borrow_objects();

fn modulehomomorphism_restrict_domain_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    restrict(c, &a.value(0), &a.value(1), "restrict_domain")
}

/// `restrict_codomain(self, sm)`
pub static MODULEHOMOMORPHISM_RESTRICT_CODOMAIN_METHOD: Op = Op::method(
    "ModuleHomomorphism.restrict_codomain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.restrict_codomain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_restrict_codomain_method,
)
.borrow_objects();

fn modulehomomorphism_restrict_codomain_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    restrict(c, &a.value(0), &a.value(1), "restrict_codomain")
}

/// `quotient_domain(self, sm)`
pub static MODULEHOMOMORPHISM_QUOTIENT_DOMAIN_METHOD: Op = Op::method(
    "ModuleHomomorphism.quotient_domain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.quotient_domain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_quotient_domain_method,
)
.borrow_objects();

fn modulehomomorphism_quotient_domain_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    restrict(c, &a.value(0), &a.value(1), "quotient_domain")
}

/// `quotient_codomain(self, sm)`
pub static MODULEHOMOMORPHISM_QUOTIENT_CODOMAIN_METHOD: Op = Op::method(
    "ModuleHomomorphism.quotient_codomain",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.quotient_codomain",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    modulehomomorphism_quotient_codomain_method,
)
.borrow_objects();

fn modulehomomorphism_quotient_codomain_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    restrict(c, &a.value(0), &a.value(1), "quotient_codomain")
}

/// `_apply(self, elem)`
pub static MODULEHOMOMORPHISM_APPLY: Op = Op::method(
    "ModuleHomomorphism._apply",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._apply",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    modulehomomorphism_apply,
)
.borrow_objects();

fn modulehomomorphism_apply(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `__call__(self, elem)`
pub static MODULEHOMOMORPHISM_DUNDER_CALL: Op = Op::method(
    "ModuleHomomorphism.__call__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__call__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_call,
)
.borrow_objects();

fn modulehomomorphism_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::call_lazy(c, &attr::get(c, &this, "codomain")?, "convert", || {
        Ok(vec![attr::call_lazy(c, &this, "_apply", || {
            Ok(vec![attr::call(
                c,
                &attr::get(c, &this, "domain")?,
                "convert",
                vec![a.value(1)],
            )?])
        })?])
    })
}

/// `_compose(self, oth)`
pub static MODULEHOMOMORPHISM_COMPOSE: Op = Op::method(
    "ModuleHomomorphism._compose",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._compose",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_compose,
)
.borrow_objects();

fn modulehomomorphism_compose(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_mul_scalar(self, c)`
pub static MODULEHOMOMORPHISM_MUL_SCALAR: Op = Op::method(
    "ModuleHomomorphism._mul_scalar",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._mul_scalar",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    modulehomomorphism_mul_scalar,
)
.borrow_objects();

fn modulehomomorphism_mul_scalar(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_add(self, oth)`
pub static MODULEHOMOMORPHISM_ADD: Op = Op::method(
    "ModuleHomomorphism._add",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._add",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_add,
)
.borrow_objects();

fn modulehomomorphism_add(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `_check_hom(self, oth)`
pub static MODULEHOMOMORPHISM_CHECK_HOM: Op = Op::method(
    "ModuleHomomorphism._check_hom",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism._check_hom",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_check_hom,
)
.borrow_objects();

fn modulehomomorphism_check_hom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if !is_a(c, &other, "ModuleHomomorphism")? {
        return Ok(Value::Bool(false));
    }
    let first = source_equal(
        c,
        &attr::get(c, &other, "domain")?,
        &attr::get(c, &this, "domain")?,
    )?;
    if !c.truthy(&first)? {
        return Ok(first);
    }
    source_equal(
        c,
        &attr::get(c, &other, "codomain")?,
        &attr::get(c, &this, "codomain")?,
    )
}

/// `__mul__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_MUL: Op = Op::method(
    "ModuleHomomorphism.__mul__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__mul__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_mul,
)
.borrow_objects();

fn modulehomomorphism_dunder_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if is_a(c, &other, "ModuleHomomorphism")?
        && c.truthy(&source_equal(
            c,
            &attr::get(c, &this, "domain")?,
            &attr::get(c, &other, "codomain")?,
        )?)?
    {
        return attr::call(c, &other, "_compose", vec![this]);
    }
    match attr::call_lazy(c, &this, "_mul_scalar", || {
        Ok(vec![attr::call(
            c,
            &attr::get(c, &this, "ring")?,
            "convert",
            vec![other],
        )?])
    }) {
        Err(e) if c.host.is_coercion_error(&e) => Ok(Value::NotImplemented),
        result => result,
    }
}

/// `__rmul__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_RMUL: Op = Op::method(
    "ModuleHomomorphism.__rmul__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__rmul__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_rmul,
)
.borrow_objects();

fn modulehomomorphism_dunder_rmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    modulehomomorphism_dunder_mul(c, a)
}

/// `__truediv__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_TRUEDIV: Op = Op::method(
    "ModuleHomomorphism.__truediv__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__truediv__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_truediv,
)
.borrow_objects();

fn modulehomomorphism_dunder_truediv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    match attr::call_lazy(c, &this, "_mul_scalar", || {
        let converted = attr::call(
            c,
            &attr::get(c, &this, "ring")?,
            "convert",
            vec![a.value(1)],
        )?;
        Ok(vec![binary(c, "/", &Value::int(1), &converted)?])
    }) {
        Err(e) if c.host.is_coercion_error(&e) => Ok(Value::NotImplemented),
        result => result,
    }
}

/// `__add__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_ADD: Op = Op::method(
    "ModuleHomomorphism.__add__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__add__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_add,
)
.borrow_objects();

fn modulehomomorphism_dunder_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if c.truthy(&attr::call(c, &this, "_check_hom", vec![other.clone()])?)? {
        attr::call(c, &this, "_add", vec![other])
    } else {
        Ok(Value::NotImplemented)
    }
}

/// `__sub__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_SUB: Op = Op::method(
    "ModuleHomomorphism.__sub__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__sub__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_sub,
)
.borrow_objects();

fn modulehomomorphism_dunder_sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    if !c.truthy(&attr::call(c, &this, "_check_hom", vec![other.clone()])?)? {
        return Ok(Value::NotImplemented);
    }
    attr::call_lazy(c, &this, "_add", || {
        Ok(vec![attr::call_lazy(c, &other, "_mul_scalar", || {
            Ok(vec![attr::call(
                c,
                &attr::get(c, &this, "ring")?,
                "convert",
                vec![Value::int(-1)],
            )?])
        })?])
    })
}

/// `is_injective(self)`
pub static MODULEHOMOMORPHISM_IS_INJECTIVE: Op = Op::method(
    "ModuleHomomorphism.is_injective",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.is_injective",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_is_injective,
)
.borrow_objects();

fn modulehomomorphism_is_injective(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(
        c,
        &attr::call(c, &a.value(0), "kernel", vec![])?,
        "is_zero",
        vec![],
    )
}

/// `is_surjective(self)`
pub static MODULEHOMOMORPHISM_IS_SURJECTIVE: Op = Op::method(
    "ModuleHomomorphism.is_surjective",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.is_surjective",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_is_surjective,
)
.borrow_objects();

fn modulehomomorphism_is_surjective(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    source_equal(
        c,
        &attr::call(c, &a.value(0), "image", vec![])?,
        &attr::get(c, &a.value(0), "codomain")?,
    )
}

/// `is_isomorphism(self)`
pub static MODULEHOMOMORPHISM_IS_ISOMORPHISM: Op = Op::method(
    "ModuleHomomorphism.is_isomorphism",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.is_isomorphism",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_is_isomorphism,
)
.borrow_objects();

fn modulehomomorphism_is_isomorphism(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let first = attr::call(c, &a.value(0), "is_injective", vec![])?;
    if c.truthy(&first)? {
        attr::call(c, &a.value(0), "is_surjective", vec![])
    } else {
        Ok(first)
    }
}

/// `is_zero(self)`
pub static MODULEHOMOMORPHISM_IS_ZERO: Op = Op::method(
    "ModuleHomomorphism.is_zero",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.is_zero",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    modulehomomorphism_is_zero,
)
.borrow_objects();

fn modulehomomorphism_is_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(
        c,
        &attr::call(c, &a.value(0), "image", vec![])?,
        "is_zero",
        vec![],
    )
}

/// `__eq__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_EQ: Op = Op::method(
    "ModuleHomomorphism.__eq__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__eq__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_eq,
)
.borrow_objects();

fn modulehomomorphism_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    match binary(c, "-", &a.value(0), &a.value(1))
        .and_then(|v| attr::call(c, &v, "is_zero", vec![]))
    {
        Err(e) if c.host.is_type_error(&e) => Ok(Value::Bool(false)),
        result => result,
    }
}

/// `__ne__(self, oth)`
pub static MODULEHOMOMORPHISM_DUNDER_NE: Op = Op::method(
    "ModuleHomomorphism.__ne__",
    "sympy.polys.agca.homomorphisms.ModuleHomomorphism.__ne__",
    "ModuleHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    modulehomomorphism_dunder_ne,
)
.borrow_objects();

fn modulehomomorphism_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(!c.truthy(&source_equal(
        c,
        &a.value(0),
        &a.value(1),
    )?)?))
}

crate::register_ops! {
    MODULEHOMOMORPHISM_DUNDER_INIT,
    MODULEHOMOMORPHISM_KERNEL,
    MODULEHOMOMORPHISM_IMAGE,
    MODULEHOMOMORPHISM_KERNEL_METHOD,
    MODULEHOMOMORPHISM_IMAGE_METHOD,
    MODULEHOMOMORPHISM_RESTRICT_DOMAIN,
    MODULEHOMOMORPHISM_RESTRICT_CODOMAIN,
    MODULEHOMOMORPHISM_QUOTIENT_DOMAIN,
    MODULEHOMOMORPHISM_QUOTIENT_CODOMAIN,
    MODULEHOMOMORPHISM_RESTRICT_DOMAIN_METHOD,
    MODULEHOMOMORPHISM_RESTRICT_CODOMAIN_METHOD,
    MODULEHOMOMORPHISM_QUOTIENT_DOMAIN_METHOD,
    MODULEHOMOMORPHISM_QUOTIENT_CODOMAIN_METHOD,
    MODULEHOMOMORPHISM_APPLY,
    MODULEHOMOMORPHISM_DUNDER_CALL,
    MODULEHOMOMORPHISM_COMPOSE,
    MODULEHOMOMORPHISM_MUL_SCALAR,
    MODULEHOMOMORPHISM_ADD,
    MODULEHOMOMORPHISM_CHECK_HOM,
    MODULEHOMOMORPHISM_DUNDER_MUL,
    MODULEHOMOMORPHISM_DUNDER_RMUL,
    MODULEHOMOMORPHISM_DUNDER_TRUEDIV,
    MODULEHOMOMORPHISM_DUNDER_ADD,
    MODULEHOMOMORPHISM_DUNDER_SUB,
    MODULEHOMOMORPHISM_IS_INJECTIVE,
    MODULEHOMOMORPHISM_IS_SURJECTIVE,
    MODULEHOMOMORPHISM_IS_ISOMORPHISM,
    MODULEHOMOMORPHISM_IS_ZERO,
    MODULEHOMOMORPHISM_DUNDER_EQ,
    MODULEHOMOMORPHISM_DUNDER_NE,
    MATRIXHOMOMORPHISM_DUNDER_INIT,
    MATRIXHOMOMORPHISM_SYMPY_MATRIX,
    MATRIXHOMOMORPHISM_DUNDER_REPR,
    MATRIXHOMOMORPHISM_RESTRICT_DOMAIN,
    MATRIXHOMOMORPHISM_RESTRICT_CODOMAIN,
    MATRIXHOMOMORPHISM_QUOTIENT_DOMAIN,
    MATRIXHOMOMORPHISM_QUOTIENT_CODOMAIN,
    MATRIXHOMOMORPHISM_ADD,
    MATRIXHOMOMORPHISM_MUL_SCALAR,
    MATRIXHOMOMORPHISM_COMPOSE,
    FREEMODULEHOMOMORPHISM_APPLY,
    FREEMODULEHOMOMORPHISM_IMAGE,
    FREEMODULEHOMOMORPHISM_KERNEL,
    SUBMODULEHOMOMORPHISM_APPLY,
    SUBMODULEHOMOMORPHISM_IMAGE,
    SUBMODULEHOMOMORPHISM_KERNEL,
}

/// `__init__(self, domain, codomain, matrix)`
pub static MATRIXHOMOMORPHISM_DUNDER_INIT: Op = Op::method(
    "MatrixHomomorphism.__init__",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism.__init__",
    "MatrixHomomorphism",
    &[
        pos("self", Ty::Any),
        pos("domain", Ty::Any),
        pos("codomain", Ty::Any),
        pos("matrix", Ty::Any),
    ],
    Ty::Any,
    matrixhomomorphism_dunder_init,
)
.borrow_objects();

fn matrixhomomorphism_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    base::call_on_class(
        c,
        base::Base::Imported(MODULE, "ModuleHomomorphism", &BASE_CLASS),
        "__init__",
        vec![this.clone(), a.value(1), a.value(2)],
        vec![],
    )?;
    let matrix = a.value(3);
    let length = source_len(c, &matrix)?;
    let rank = attr::get(c, &a.value(1), "rank")?;
    if c.truthy(&c.host.rich_compare("!=", &length, &rank)?)? {
        return Err(Error::InvalidArgument(format!(
            "Need to provide {} elements, got {}",
            c.host.to_str(&attr::get(c, &a.value(1), "rank")?)?,
            c.host.to_str(&source_len(c, &matrix)?)?
        ))
        .into());
    }
    let codomain = attr::get(c, &this, "codomain")?;
    let mut converter = attr::get(c, &codomain, "convert")?;
    if is_any(c, &codomain, &["SubModule", "SubQuotientModule"])? {
        converter = attr::get(c, &attr::get(c, &codomain, "container")?, "convert")?;
    }
    let tuple = base::global_value(c, MODULE, "tuple", Value::Builtin("tuple"))?;
    let iterator = iter::of(c, &matrix)?;
    let generator = crate::object::generator::generator(vec![converter, iterator], |c, locals| {
        let Some(item) = c.host.next_object(&locals[1])? else {
            return Ok(None);
        };
        let value = c.host.call_object(&locals[0], vec![item])?;
        general_element(c, value).map(Some)
    });
    let output = if matches!(tuple, Value::Builtin("tuple")) {
        Value::Tuple(iter::items(c, &generator)?)
    } else {
        base::construct(c, &tuple, vec![generator], vec![])?
    };
    attr::set(c, &this, "matrix", output)?;
    Ok(Value::None)
}

/// `_sympy_matrix(self)`
pub static MATRIXHOMOMORPHISM_SYMPY_MATRIX: Op = Op::method(
    "MatrixHomomorphism._sympy_matrix",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._sympy_matrix",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_sympy_matrix,
)
.borrow_objects();

fn matrixhomomorphism_sympy_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    sympy_matrix(c, &a.value(0))
}

/// `__repr__(self)`
pub static MATRIXHOMOMORPHISM_DUNDER_REPR: Op = Op::method(
    "MatrixHomomorphism.__repr__",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism.__repr__",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_dunder_repr,
)
.borrow_objects();

fn matrixhomomorphism_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let printed = attr::call(c, &this, "_sympy_matrix", vec![])?;
    let repr = base::global_value(c, MODULE, "repr", Value::Builtin("repr"))?;
    let printed = if matches!(repr, Value::Builtin("repr")) {
        c.host.repr(&printed)?
    } else {
        let value = base::construct(c, &repr, vec![printed], vec![])?;
        c.host.to_str(&value)?
    };
    let mut lines = printed.split('\n').map(str::to_owned).collect::<Vec<_>>();
    let suffix = format!(
        " : {} -> {}",
        c.host.to_str(&attr::get(c, &this, "domain")?)?,
        c.host.to_str(&attr::get(c, &this, "codomain")?)?
    );
    let middle = lines.len() / 2;
    let padding = " ".repeat(suffix.chars().count());
    for (index, line) in lines.iter_mut().enumerate() {
        line.push_str(if index == middle { &suffix } else { &padding });
    }
    Ok(Value::str(&lines.join("\n")))
}

/// `_restrict_domain(self, sm)`
pub static MATRIXHOMOMORPHISM_RESTRICT_DOMAIN: Op = Op::method(
    "MatrixHomomorphism._restrict_domain",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._restrict_domain",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_restrict_domain,
)
.borrow_objects();

fn matrixhomomorphism_restrict_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = global(c, "SubModuleHomomorphism")?;
    base::construct(
        c,
        &class,
        vec![
            a.value(1),
            attr::get(c, &a.value(0), "codomain")?,
            attr::get(c, &a.value(0), "matrix")?,
        ],
        vec![],
    )
}

/// `_restrict_codomain(self, sm)`
pub static MATRIXHOMOMORPHISM_RESTRICT_CODOMAIN: Op = Op::method(
    "MatrixHomomorphism._restrict_codomain",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._restrict_codomain",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_restrict_codomain,
)
.borrow_objects();

fn matrixhomomorphism_restrict_codomain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    base::construct(
        c,
        &class,
        vec![
            attr::get(c, &this, "domain")?,
            a.value(1),
            attr::get(c, &this, "matrix")?,
        ],
        vec![],
    )
}

/// `_quotient_domain(self, sm)`
pub static MATRIXHOMOMORPHISM_QUOTIENT_DOMAIN: Op = Op::method(
    "MatrixHomomorphism._quotient_domain",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._quotient_domain",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_quotient_domain,
)
.borrow_objects();

fn matrixhomomorphism_quotient_domain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    base::construct(
        c,
        &class,
        vec![
            binary(c, "/", &attr::get(c, &this, "domain")?, &a.value(1))?,
            attr::get(c, &this, "codomain")?,
            attr::get(c, &this, "matrix")?,
        ],
        vec![],
    )
}

/// `_quotient_codomain(self, sm)`
pub static MATRIXHOMOMORPHISM_QUOTIENT_CODOMAIN: Op = Op::method(
    "MatrixHomomorphism._quotient_codomain",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._quotient_codomain",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("sm", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_quotient_codomain,
)
.borrow_objects();

fn matrixhomomorphism_quotient_codomain(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let q = binary(c, "/", &attr::get(c, &this, "codomain")?, &a.value(1))?;
    let mut converter = attr::get(c, &q, "convert")?;
    if is_a(c, &attr::get(c, &this, "codomain")?, "SubModule")? {
        converter = attr::get(c, &attr::get(c, &q, "container")?, "convert")?;
    }
    let class = attr::get(c, &this, "__class__")?;
    let domain = attr::get(c, &this, "domain")?;
    let codomain = binary(c, "/", &attr::get(c, &this, "codomain")?, &a.value(1))?;
    let values = map(c, &attr::get(c, &this, "matrix")?, |item| {
        c.host.call_object(&converter, vec![item])
    })?;
    base::construct(c, &class, vec![domain, codomain, values], vec![])
}

/// `_add(self, oth)`
pub static MATRIXHOMOMORPHISM_ADD: Op = Op::method(
    "MatrixHomomorphism._add",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._add",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_add,
)
.borrow_objects();

fn matrixhomomorphism_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    let domain = attr::get(c, &this, "domain")?;
    let codomain = attr::get(c, &this, "codomain")?;
    let zipped = source_zip(
        c,
        &attr::get(c, &this, "matrix")?,
        &attr::get(c, &a.value(1), "matrix")?,
    )?;
    let iterator = iter::of(c, &zipped)?;
    let mut values = vec![];
    while let Some(pair) = c.host.next_object(&iterator)? {
        let [left, right] = super::ddm_object10::unpack_shape(c, &pair)?;
        values.push(binary(c, "+", &left, &right)?);
    }
    base::construct(
        c,
        &class,
        vec![domain, codomain, Value::List(values)],
        vec![],
    )
}

/// `_mul_scalar(self, c)`
pub static MATRIXHOMOMORPHISM_MUL_SCALAR: Op = Op::method(
    "MatrixHomomorphism._mul_scalar",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._mul_scalar",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_mul_scalar,
)
.borrow_objects();

fn matrixhomomorphism_mul_scalar(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let class = attr::get(c, &this, "__class__")?;
    let domain = attr::get(c, &this, "domain")?;
    let codomain = attr::get(c, &this, "codomain")?;
    let values = map(c, &attr::get(c, &this, "matrix")?, |item| {
        binary(c, "*", &a.value(1), &item)
    })?;
    base::construct(c, &class, vec![domain, codomain, values], vec![])
}

/// `_compose(self, oth)`
pub static MATRIXHOMOMORPHISM_COMPOSE: Op = Op::method(
    "MatrixHomomorphism._compose",
    "sympy.polys.agca.homomorphisms.MatrixHomomorphism._compose",
    "MatrixHomomorphism",
    &[pos("self", Ty::Any), pos("oth", Ty::Any)],
    Ty::Any,
    matrixhomomorphism_compose,
)
.borrow_objects();

fn matrixhomomorphism_compose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let class = attr::get(c, &this, "__class__")?;
    let domain = attr::get(c, &this, "domain")?;
    let codomain = attr::get(c, &other, "codomain")?;
    let values = map(c, &attr::get(c, &this, "matrix")?, |item| {
        c.host.call_object(&other, vec![item])
    })?;
    base::construct(c, &class, vec![domain, codomain, values], vec![])
}

/// `_apply(self, elem)`
pub static FREEMODULEHOMOMORPHISM_APPLY: Op = Op::method(
    "FreeModuleHomomorphism._apply",
    "sympy.polys.agca.homomorphisms.FreeModuleHomomorphism._apply",
    "FreeModuleHomomorphism",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    freemodulehomomorphism_apply,
)
.borrow_objects();

fn freemodulehomomorphism_apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    apply(c, &a.value(0), a.value(1), "QuotientModule")
}

/// `_image(self)`
pub static FREEMODULEHOMOMORPHISM_IMAGE: Op = Op::method(
    "FreeModuleHomomorphism._image",
    "sympy.polys.agca.homomorphisms.FreeModuleHomomorphism._image",
    "FreeModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    freemodulehomomorphism_image,
)
.borrow_objects();

fn freemodulehomomorphism_image(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::call_lazy(c, &attr::get(c, &this, "codomain")?, "submodule", || {
        iter::items(c, &attr::get(c, &this, "matrix")?)
    })
}

/// `_kernel(self)`
pub static FREEMODULEHOMOMORPHISM_KERNEL: Op = Op::method(
    "FreeModuleHomomorphism._kernel",
    "sympy.polys.agca.homomorphisms.FreeModuleHomomorphism._kernel",
    "FreeModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    freemodulehomomorphism_kernel,
)
.borrow_objects();

fn freemodulehomomorphism_kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let syz = attr::call(
        c,
        &attr::call(c, &this, "image", vec![])?,
        "syzygy_module",
        vec![],
    )?;
    attr::call_lazy(c, &attr::get(c, &this, "domain")?, "submodule", || {
        iter::items(c, &attr::get(c, &syz, "gens")?)
    })
}

/// `_apply(self, elem)`
pub static SUBMODULEHOMOMORPHISM_APPLY: Op = Op::method(
    "SubModuleHomomorphism._apply",
    "sympy.polys.agca.homomorphisms.SubModuleHomomorphism._apply",
    "SubModuleHomomorphism",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    submodulehomomorphism_apply,
)
.borrow_objects();

fn submodulehomomorphism_apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    apply(c, &a.value(0), a.value(1), "SubQuotientModule")
}

/// `_image(self)`
pub static SUBMODULEHOMOMORPHISM_IMAGE: Op = Op::method(
    "SubModuleHomomorphism._image",
    "sympy.polys.agca.homomorphisms.SubModuleHomomorphism._image",
    "SubModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodulehomomorphism_image,
)
.borrow_objects();

fn submodulehomomorphism_image(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::call_lazy(c, &attr::get(c, &this, "codomain")?, "submodule", || {
        let values = map(
            c,
            &attr::get(c, &attr::get(c, &this, "domain")?, "gens")?,
            |item| c.host.call_object(&this, vec![item]),
        )?;
        iter::items(c, &values)
    })
}

/// `_kernel(self)`
pub static SUBMODULEHOMOMORPHISM_KERNEL: Op = Op::method(
    "SubModuleHomomorphism._kernel",
    "sympy.polys.agca.homomorphisms.SubModuleHomomorphism._kernel",
    "SubModuleHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    submodulehomomorphism_kernel,
)
.borrow_objects();

fn submodulehomomorphism_kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let syz = attr::call(
        c,
        &attr::call(c, &this, "image", vec![])?,
        "syzygy_module",
        vec![],
    )?;
    attr::call_lazy(c, &attr::get(c, &this, "domain")?, "submodule", || {
        let values = map(c, &attr::get(c, &syz, "gens")?, |row| {
            dot(
                c,
                &row,
                &attr::get(c, &attr::get(c, &this, "domain")?, "gens")?,
            )
        })?;
        iter::items(c, &values)
    })
}

pub static BASE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.homomorphisms.ModuleHomomorphism",
    name: "ModuleHomomorphism",
    module: MODULE,
    properties: &[],
    methods: &[
        &MODULEHOMOMORPHISM_DUNDER_INIT,
        &MODULEHOMOMORPHISM_KERNEL,
        &MODULEHOMOMORPHISM_IMAGE,
        &MODULEHOMOMORPHISM_KERNEL_METHOD,
        &MODULEHOMOMORPHISM_IMAGE_METHOD,
        &MODULEHOMOMORPHISM_RESTRICT_DOMAIN,
        &MODULEHOMOMORPHISM_RESTRICT_CODOMAIN,
        &MODULEHOMOMORPHISM_QUOTIENT_DOMAIN,
        &MODULEHOMOMORPHISM_QUOTIENT_CODOMAIN,
        &MODULEHOMOMORPHISM_RESTRICT_DOMAIN_METHOD,
        &MODULEHOMOMORPHISM_RESTRICT_CODOMAIN_METHOD,
        &MODULEHOMOMORPHISM_QUOTIENT_DOMAIN_METHOD,
        &MODULEHOMOMORPHISM_QUOTIENT_CODOMAIN_METHOD,
        &MODULEHOMOMORPHISM_APPLY,
        &MODULEHOMOMORPHISM_DUNDER_CALL,
        &MODULEHOMOMORPHISM_COMPOSE,
        &MODULEHOMOMORPHISM_MUL_SCALAR,
        &MODULEHOMOMORPHISM_ADD,
        &MODULEHOMOMORPHISM_CHECK_HOM,
        &MODULEHOMOMORPHISM_DUNDER_MUL,
        &MODULEHOMOMORPHISM_DUNDER_RMUL,
        &MODULEHOMOMORPHISM_DUNDER_TRUEDIV,
        &MODULEHOMOMORPHISM_DUNDER_ADD,
        &MODULEHOMOMORPHISM_DUNDER_SUB,
        &MODULEHOMOMORPHISM_IS_INJECTIVE,
        &MODULEHOMOMORPHISM_IS_SURJECTIVE,
        &MODULEHOMOMORPHISM_IS_ISOMORPHISM,
        &MODULEHOMOMORPHISM_IS_ZERO,
        &MODULEHOMOMORPHISM_DUNDER_EQ,
        &MODULEHOMOMORPHISM_DUNDER_NE,
    ],
};
static BASE_CLASS_SHAPE: Shape = Shape {
    class: &BASE_CLASS,
    layout: Layout::Dict,
    mro: &[],
};

pub static MATRIX_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.homomorphisms.MatrixHomomorphism",
    name: "MatrixHomomorphism",
    module: MODULE,
    properties: &[],
    methods: &[
        &MATRIXHOMOMORPHISM_DUNDER_INIT,
        &MATRIXHOMOMORPHISM_SYMPY_MATRIX,
        &MATRIXHOMOMORPHISM_DUNDER_REPR,
        &MATRIXHOMOMORPHISM_RESTRICT_DOMAIN,
        &MATRIXHOMOMORPHISM_RESTRICT_CODOMAIN,
        &MATRIXHOMOMORPHISM_QUOTIENT_DOMAIN,
        &MATRIXHOMOMORPHISM_QUOTIENT_CODOMAIN,
        &MATRIXHOMOMORPHISM_ADD,
        &MATRIXHOMOMORPHISM_MUL_SCALAR,
        &MATRIXHOMOMORPHISM_COMPOSE,
    ],
};
static MATRIX_CLASS_SHAPE: Shape = Shape {
    class: &MATRIX_CLASS,
    layout: Layout::Dict,
    mro: &[&BASE_CLASS],
};

pub static FREE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.homomorphisms.FreeModuleHomomorphism",
    name: "FreeModuleHomomorphism",
    module: MODULE,
    properties: &[],
    methods: &[
        &FREEMODULEHOMOMORPHISM_APPLY,
        &FREEMODULEHOMOMORPHISM_IMAGE,
        &FREEMODULEHOMOMORPHISM_KERNEL,
    ],
};
static FREE_CLASS_SHAPE: Shape = Shape {
    class: &FREE_CLASS,
    layout: Layout::Dict,
    mro: &[&MATRIX_CLASS, &BASE_CLASS],
};

pub static SUB_CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.homomorphisms.SubModuleHomomorphism",
    name: "SubModuleHomomorphism",
    module: MODULE,
    properties: &[],
    methods: &[
        &SUBMODULEHOMOMORPHISM_APPLY,
        &SUBMODULEHOMOMORPHISM_IMAGE,
        &SUBMODULEHOMOMORPHISM_KERNEL,
    ],
};
static SUB_CLASS_SHAPE: Shape = Shape {
    class: &SUB_CLASS,
    layout: Layout::Dict,
    mro: &[&MATRIX_CLASS, &BASE_CLASS],
};
crate::register_classes! { BASE_CLASS, MATRIX_CLASS, FREE_CLASS, SUB_CLASS, }
crate::register_shapes! { BASE_CLASS_SHAPE, MATRIX_CLASS_SHAPE, FREE_CLASS_SHAPE, SUB_CLASS_SHAPE, }

fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    let value = match name {
        "ModuleHomomorphism" => Value::ClassIdentity(BASE_CLASS.identity()),
        "MatrixHomomorphism" => Value::ClassIdentity(MATRIX_CLASS.identity()),
        "FreeModuleHomomorphism" => Value::ClassIdentity(FREE_CLASS.identity()),
        "SubModuleHomomorphism" => Value::ClassIdentity(SUB_CLASS.identity()),
        _ => Value::Class(name.into()),
    };
    base::global_value(c, MODULE, name, value)
}
fn is_a(c: &Ctx<'_>, value: &Value, name: &'static str) -> Result<bool> {
    let predicate = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let class = global(c, name)?;
    if matches!(predicate, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        c.truthy(&base::construct(
            c,
            &predicate,
            vec![value.clone(), class],
            vec![],
        )?)
    }
}
fn cached(c: &Ctx<'_>, owner: &Value, field: &str, method: &str) -> Result<Value> {
    if c.host
        .same_object(&attr::get(c, owner, field)?, &Value::None)
    {
        let result = attr::call(c, owner, method, vec![])?;
        attr::set(c, owner, field, result)?;
    }
    attr::get(c, owner, field)
}
fn restrict(c: &Ctx<'_>, owner: &Value, other: &Value, method: &str) -> Result<Value> {
    let valid = match method {
        "restrict_domain" | "quotient_codomain" => {
            let field = if method == "restrict_domain" {
                "domain"
            } else {
                "codomain"
            };
            attr::call(
                c,
                &attr::get(c, owner, field)?,
                "is_submodule",
                vec![other.clone()],
            )?
        }
        "restrict_codomain" => attr::call_lazy(c, other, "is_submodule", || {
            Ok(vec![attr::call(c, owner, "image", vec![])?])
        })?,
        _ => attr::call(
            c,
            &attr::call(c, owner, "kernel", vec![])?,
            "is_submodule",
            vec![other.clone()],
        )?,
    };
    if !c.truthy(&valid)? {
        let (prefix, first) = match method {
            "restrict_domain" => ("sm must be a submodule of", attr::get(c, owner, "domain")?),
            "quotient_codomain" => (
                "sm must be a submodule of codomain",
                attr::get(c, owner, "codomain")?,
            ),
            "restrict_codomain" => ("the image", attr::call(c, owner, "image", vec![])?),
            _ => ("kernel", attr::call(c, owner, "kernel", vec![])?),
        };
        let first = c.host.to_str(&first)?;
        let other = c.host.to_str(other)?;
        let message = if method == "restrict_codomain" || method == "quotient_domain" {
            format!("{prefix} {first} must contain sm, got {other}")
        } else {
            format!("{prefix} {first}, got {other}")
        };
        return Err(Error::InvalidArgument(message).into());
    }
    let unchanged = if method.starts_with("restrict") {
        source_equal(
            c,
            other,
            &attr::get(
                c,
                owner,
                if method == "restrict_domain" {
                    "domain"
                } else {
                    "codomain"
                },
            )?,
        )?
    } else {
        attr::call(c, other, "is_zero", vec![])?
    };
    if c.truthy(&unchanged)? {
        return Ok(owner.clone());
    }
    attr::call(c, owner, &format!("_{method}"), vec![other.clone()])
}
fn map(c: &Ctx<'_>, values: &Value, action: impl Fn(Value) -> Result<Value>) -> Result<Value> {
    let iterator = iter::of(c, values)?;
    let mut output = vec![];
    while let Some(value) = c.host.next_object(&iterator)? {
        output.push(action(value)?);
    }
    Ok(Value::Shared(crate::object::list::new(output).object()))
}
fn binary(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<Value> {
    if !c.host.exports_containers() {
        if let Some(value) = slot::binary(c, op, left, right)? {
            return Ok(value);
        }
        if op == "/" && super::agca::module_of(c, left)?.is_some() {
            let other = if super::agca::module_of(c, right)?.is_some() {
                right.clone()
            } else {
                attr::call(c, left, "submodule", iter::items(c, right)?)?
            };
            return attr::call(c, left, "quotient_module", vec![other]);
        }
    }
    match op {
        "+" => crate::raw_ops::binary(c, crate::Arith::Add, left, right),
        "-" => crate::raw_ops::binary(c, crate::Arith::Sub, left, right),
        "*" => crate::raw_ops::binary(c, crate::Arith::Mul, left, right),
        "/" => super::nf_algebraic_support9::divide(c, left, right),
        _ => unreachable!(),
    }
}
fn general_element(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if let Some(element) = crate::models::transport::agca_element(&(&value)) {
        super::agca_element24::from_math(
            c,
            element.source.clone(),
            &element.module,
            element.data.clone(),
            element.kind,
        )
    } else {
        Ok(value)
    }
}
fn dot(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    let sum = base::global_value(c, MODULE, "sum", Value::Builtin("sum"))?;
    let zipped = source_zip(c, left, right)?;
    let iterator = iter::of(c, &zipped)?;
    let products = crate::object::generator::generator(
        vec![iterator, Value::None, Value::None],
        |c, locals| {
            let Some(pair) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let [x, e] = super::ddm_object10::unpack_shape(c, &pair)?;
            drop(pair);
            locals[1] = x;
            locals[2] = e;
            binary(c, "*", &locals[1], &locals[2]).map(Some)
        },
    );
    if !matches!(sum, Value::Builtin("sum")) {
        return base::construct(c, &sum, vec![products], vec![]);
    }
    let mut total = Value::int(0);
    while let Some(item) = c.host.next_object(&products)? {
        total = binary(c, "+", &total, &item)?;
    }
    Ok(total)
}
fn source_len(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let len = base::global_value(c, MODULE, "len", Value::Builtin("len"))?;
    if matches!(len, Value::Builtin("len")) {
        Ok(Value::int(slot::len(c, value)? as i64))
    } else {
        base::construct(c, &len, vec![value.clone()], vec![])
    }
}
fn is_any(c: &Ctx<'_>, value: &Value, names: &[&'static str]) -> Result<bool> {
    let predicate = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let classes = names
        .iter()
        .map(|name| global(c, name))
        .collect::<Result<Vec<_>>>()?;
    if matches!(predicate, Value::Builtin("isinstance")) {
        for class in classes {
            if c.host.instance_of(value, &class)? {
                return Ok(true);
            }
        }
        Ok(false)
    } else {
        c.truthy(&base::construct(
            c,
            &predicate,
            vec![value.clone(), Value::Tuple(classes)],
            vec![],
        )?)
    }
}
fn source_zip(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    let zip = base::global_value(c, MODULE, "zip", Value::Builtin("zip"))?;
    if !matches!(zip, Value::Builtin("zip")) {
        return base::construct(c, &zip, vec![left.clone(), right.clone()], vec![]);
    }
    let left = iter::of(c, left)?;
    let right = iter::of(c, right)?;
    Ok(crate::object::generator::generator(
        vec![left, right],
        |c, locals| {
            let Some(left) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let Some(right) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            Ok(Some(Value::Tuple(vec![left, right])))
        },
    ))
}

fn apply(c: &Ctx<'_>, owner: &Value, mut element: Value, quotient: &'static str) -> Result<Value> {
    if is_a(c, &attr::get(c, owner, "domain")?, quotient)? {
        element = attr::get(c, &element, "data")?;
    }
    let element = general_element(c, element)?;
    dot(c, &element, &attr::get(c, owner, "matrix")?)
}
fn sympy_matrix(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let class = base::global_value(
        c,
        "sympy.matrices",
        "Matrix",
        Value::Class("MutableDenseMatrix".into()),
    )?;
    let codomain = attr::get(c, owner, "codomain")?;
    let data = is_any(c, &codomain, &["QuotientModule", "SubQuotientModule"])?;
    let values = map(c, &attr::get(c, owner, "matrix")?, |row| {
        let row = if data {
            attr::get(c, &row, "data")?
        } else {
            row
        };
        map(c, &row, |value| {
            attr::call(c, &attr::get(c, owner, "ring")?, "to_sympy", vec![value])
        })
    })?;
    if !c.host.exports_containers()
        && matches!(&class, Value::Class(name) if &**name == "MutableDenseMatrix")
    {
        let rows = iter::items(c, &values)?;
        let mut data = vec![];
        let mut columns = None;
        for row in &rows {
            let items = iter::items(c, row)?;
            if columns.is_some_and(|n| n != items.len()) {
                return Err(Error::InvalidArgument("mismatched dimensions".into()).into());
            }
            columns = Some(items.len());
            data.extend(
                items
                    .iter()
                    .map(|v| c.strict_sympify(v))
                    .collect::<Result<Vec<_>>>()?,
            );
        }
        let matrix = bela_core::matrix_data::Matrix::new(rows.len(), columns.unwrap_or(0), data)
            .transpose();
        return crate::owner::query_host(
            c.core,
            c.host,
            "matrix.call.class_matrix",
            &class,
            &[crate::owner::snapshot("matrix.storage-read", matrix)],
        );
    }
    let matrix = base::construct(c, &class, vec![values], vec![])?;
    attr::get(c, &matrix, "T")
}
/// Reconstruct mathematical results as ordinary source fields, not retained Hom state.
pub fn from_math(
    c: &Ctx<'_>,
    h: &Arc<Hom>,
    domain: Option<Value>,
    codomain: Option<Value>,
) -> Result<Value> {
    let domain = domain.unwrap_or_else(|| Value::AgcaModule(h.domain.clone()));
    let codomain = codomain.unwrap_or_else(|| Value::AgcaModule(h.codomain.clone()));
    let target = bela_polys::agca::hom::target(&h.codomain);
    let parent = if h.codomain.sub().is_some() {
        attr::get(c, &codomain, "container")?
    } else {
        codomain.clone()
    };
    let kind = if target.is_quotient_like() {
        crate::ModuleElementKind::Quotient
    } else {
        crate::ModuleElementKind::Free
    };
    let matrix = h
        .matrix
        .iter()
        .map(|row| super::agca_element24::from_math(c, parent.clone(), &target, row.clone(), kind))
        .collect::<Result<Vec<_>>>()?;
    let class = global(
        c,
        match h.kind {
            HomKind::Free => "FreeModuleHomomorphism",
            HomKind::Sub => "SubModuleHomomorphism",
        },
    )?;
    let result = base::construct(
        c,
        &class,
        vec![domain, codomain, Value::List(matrix)],
        vec![],
    )?;
    let (kernel, image) = h.cached_results();
    if let Some(kernel) = kernel {
        attr::set(c, &result, "_ker", Value::AgcaModule(kernel))?;
    }
    if let Some(image) = image {
        attr::set(c, &result, "_img", Value::AgcaModule(image))?;
    }
    Ok(result)
}
static BASE_ATTRS: crate::object::class::ClassAttrs = crate::object::class::ClassAttrs {
    class: &BASE_CLASS,
    attrs: &[("__hash__", || Value::None)],
};
crate::register_class_attrs! { BASE_ATTRS, }

// Existing mathematical module values have a fallible equality kernel.
// Source-owned instances continue through their live general equality slots.
fn source_equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if let (Some(left), Some(right)) = (
        crate::models::transport::agca_module(&left),
        crate::models::transport::agca_module(&right),
    ) {
        return left
            .equals(right)
            .map(Value::Bool)
            .map_err(super::dense::perr);
    }
    compare::rich_equal(c, left, right)
}

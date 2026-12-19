//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_morphism_support9::{MODULE, get, matrix_class, method, method_kw, none, set};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::object::{attr, base, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `kernel(self, modulus=None)`
pub static MODULEHOMOMORPHISM_KERNEL: Op = Op::method(
    "NFModuleHomomorphism.kernel",
    "sympy.polys.numberfields.modules.ModuleHomomorphism.kernel",
    "NFModuleHomomorphism",
    &[pos("self", Ty::Any), opt("modulus", Ty::Any, Lit::None)],
    Ty::Any,
    modulehomomorphism_kernel,
)
.borrow_objects();

fn modulehomomorphism_kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let modulus = a.value(1);
    let mut matrix = method_kw(
        c,
        &this,
        "matrix",
        vec![],
        vec![("modulus".into(), modulus.clone())],
    )?;
    if none(c, &modulus) {
        let qq = base::global_value(c, MODULE, "QQ", Value::Domain(bela_polys::domain::Dom::QQ))?;
        matrix = method(c, &matrix, "convert_to", vec![qq])?;
    }
    let nullspace = method(c, &matrix, "nullspace", vec![])?;
    let zz = base::global_value(c, MODULE, "ZZ", Value::Domain(bela_polys::domain::Dom::ZZ))?;
    let converted = method(c, &nullspace, "convert_to", vec![zz])?;
    let kernel = method(c, &converted, "transpose", vec![])?;
    method(
        c,
        &get(c, &this, "domain")?,
        "submodule_from_matrix",
        vec![kernel],
    )
}

/// `matrix(self, modulus=None)`
pub static MODULEHOMOMORPHISM_MATRIX: Op = Op::method(
    "NFModuleHomomorphism.matrix",
    "sympy.polys.numberfields.modules.ModuleHomomorphism.matrix",
    "NFModuleHomomorphism",
    &[pos("self", Ty::Any), opt("modulus", Ty::Any, Lit::None)],
    Ty::Any,
    modulehomomorphism_matrix,
)
.borrow_objects();

fn modulehomomorphism_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let domain = get(c, &this, "domain")?;
    let basis = method(c, &domain, "basis_elements", vec![])?;
    let iterator = iter::of(c, &basis)?;
    let mut cols = vec![];
    while let Some(elt) = c.host.next_object(&iterator)? {
        // codomain.represent is selected before mapping(elt) is evaluated.
        let codomain = get(c, &this, "codomain")?;
        cols.push(attr::call_lazy(c, &codomain, "represent", || {
            let mapping = get(c, &this, "mapping")?;
            Ok(vec![c.host.call_object(&mapping, vec![elt])?])
        })?);
    }
    if cols.is_empty() {
        let rows = get(c, &get(c, &this, "codomain")?, "n")?;
        let zz = base::global_value(c, MODULE, "ZZ", Value::Domain(bela_polys::domain::Dom::ZZ))?;
        return method(
            c,
            &matrix_class(
                c,
                "zeros",
                vec![Value::Tuple(vec![rows, Value::int(0)]), zz],
            )?,
            "to_dense",
            vec![],
        );
    }
    let mut matrix = method(c, &cols[0], "hstack", cols[1..].to_vec())?;
    let modulus = a.value(1);
    if c.host.truthy(&modulus)? {
        let field = base::call_global(c, MODULE, "FF", vec![modulus], vec![], |c, args| {
            let modulus = &args[0];
            if c.host.compare("<=", modulus, &Value::int(0))? {
                return Err(Error::InvalidArgument(format!(
                    "modulus must be a positive integer, got {}",
                    c.host.format_object(modulus)?
                ))
                .into());
            }
            Ok(Value::Domain(bela_polys::domain::Dom::FF(
                std::sync::Arc::new(bela_polys::ff::FFDom::new(
                    c.host.int(modulus)?.to_big(),
                    true,
                )),
            )))
        })?;
        matrix = method(c, &matrix, "convert_to", vec![field])?;
    }
    Ok(matrix)
}

crate::register_ops! {
    MODULEHOMOMORPHISM_KERNEL,
    MODULEHOMOMORPHISM_MATRIX,
    MODULEHOMOMORPHISM_INIT,
}

/// `__init__(self, domain, codomain, mapping)`
pub static MODULEHOMOMORPHISM_INIT: Op = Op::method(
    "NFModuleHomomorphism.__init__",
    "sympy.polys.numberfields.modules.ModuleHomomorphism.__init__",
    "NFModuleHomomorphism",
    &[
        pos("self", Ty::Any),
        pos("domain", Ty::Any),
        pos("codomain", Ty::Any),
        pos("mapping", Ty::Any),
    ],
    Ty::Any,
    modulehomomorphism_init,
)
.borrow_objects();

fn modulehomomorphism_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    set(c, &this, "domain", a.value(1))?;
    set(c, &this, "codomain", a.value(2))?;
    set(c, &this, "mapping", a.value(3))?;
    Ok(Value::None)
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.ModuleHomomorphism",
    name: "ModuleHomomorphism",
    module: MODULE,
    properties: &[],
    methods: &[
        &MODULEHOMOMORPHISM_KERNEL,
        &MODULEHOMOMORPHISM_MATRIX,
        &MODULEHOMOMORPHISM_INIT,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}

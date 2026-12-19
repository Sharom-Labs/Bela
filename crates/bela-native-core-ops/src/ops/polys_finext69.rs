//! Finite-extension conversion and element views over ordinary source fields.
//! Scaffolded with just new-op --class for both extension classes.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

macro_rules! method {
    ($id:ident, $class:literal, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.agca.extensions.", $class, ".", $name),
            $class,
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(
    MONOGENICFINITEEXTENSION_TO_SYMPY,
    "MonogenicFiniteExtension",
    "to_sympy",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    to_sympy
);
method!(
    MONOGENICFINITEEXTENSION_FROM_SYMPY,
    "MonogenicFiniteExtension",
    "from_sympy",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    |c, a| attr::call(c, &a.value(0), "convert", vec![a.value(1)])
);
method!(
    EXTENSIONELEMENT_PARENT,
    "ExtensionElement",
    "parent",
    &[pos("f", Ty::Any)],
    |c, a| attr::get(c, &a.value(0), "ext")
);
method!(
    EXTENSIONELEMENT_TO_GROUND,
    "ExtensionElement",
    "to_ground",
    &[pos("f", Ty::Any)],
    to_ground
);

pub fn to_sympy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Attribute evaluation order is significant: ring/method before f.rep.
    let ring = attr::get(c, &a.value(0), "ring")?;
    let method = attr::get(c, &ring, "to_sympy")?;
    let rep = attr::get(c, &a.value(1), "rep")?;
    crate::object::base::construct(c, &method, vec![rep], vec![])
}
pub fn to_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rep = attr::get(c, &a.value(0), "rep")?;
    let values = attr::call(c, &rep, "to_list", vec![])?;
    if let Some(mut items) = c.host.exact_unpack_items(&values)? {
        if items.len() != 1 {
            return Err(Error::Unpack {
                expected: 1,
                got: items.len(),
            }
            .into());
        }
        return Ok(items.remove(0));
    }
    let iterator = c.host.unpack_iterator(&values)?;
    let value = c.host.next_object(&iterator)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 1, got 0)".into())
    })?;
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 1)".into()).into());
    }
    Ok(value)
}

// Immutable mathematical leaves expose existing data; arbitrary/runtime
// owners keep their own rep/ext fields and descriptor behaviour.
pub fn leaf(
    c: &Ctx<'_>,
    value: &Value,
    attribute: &str,
) -> Result<(
    std::sync::Arc<bela_polys::finext::FinExtDom>,
    Vec<bela_polys::domain::Coef>,
)> {
    match crate::elements::element_of(c, value)? {
        Some((bela_polys::domain::Dom::FinExt(ext), bela_polys::domain::Coef::FinExt(rep))) => {
            Ok((ext, rep.to_vec()))
        }
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute '{attribute}'",
            c.host.type_name(value)
        ))
        .into()),
    }
}
pub static FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "ExtensionElement",
    attrs: &[
        ("ext", |c, value| {
            Ok(Value::Domain(bela_polys::domain::Dom::FinExt(
                leaf(c, value, "ext")?.0,
            )))
        }),
        ("rep", |c, value| {
            let (ext, rep) = leaf(c, value, "rep")?;
            Ok(Value::DensePolynomial(std::sync::Arc::new(
                crate::dense_polynomial::DensePolynomialValue {
                    rep: bela_polys::densebasic::Dmp::L(rep),
                    lev: 0,
                    dom: ext.dom.clone(),
                    raw_rep: None,
                    source: None,
                },
            )))
        }),
    ],
};
crate::register_value_attrs! { FIELDS, }
crate::register_ops! { MONOGENICFINITEEXTENSION_TO_SYMPY, MONOGENICFINITEEXTENSION_FROM_SYMPY, EXTENSIONELEMENT_PARENT, EXTENSIONELEMENT_TO_GROUND, }

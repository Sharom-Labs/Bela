//! DomainMatrix's live representation mapping wrapper.
//! Scaffolded with just new-op --class DomainMatrix.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static APPLYFUNC: Op = Op::method(
    "DomainMatrix.applyfunc",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.applyfunc",
    "DomainMatrix",
    &[
        pos("self", Ty::Any),
        pos("func", Ty::Any),
        opt("domain", Ty::Any, Lit::None),
    ],
    Ty::Any,
    applyfunc,
)
.borrow_objects();
fn applyfunc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let domain = if a.value(2).is_none() {
        attr::get(c, &this, "domain")?
    } else {
        a.value(2)
    };
    // Python saves the outer callable before evaluating the inner call.
    let from_rep = attr::get(c, &this, "from_rep")?;
    let rep = attr::get(c, &this, "rep")?;
    let mapped = attr::call(c, &rep, "applyfunc", vec![a.value(1), domain])?;
    base::construct(c, &from_rep, vec![mapped], vec![])
}

use crate::object::class::{ClassSpec, Layout, Shape};
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.matrices.domainmatrix.DomainMatrix",
    name: "DomainMatrix",
    module: "sympy.polys.matrices.domainmatrix",
    properties: &[],
    methods: &[&APPLYFUNC, &REPR],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::Slots {
        names: &["domain", "rep", "shape"],
        dict: false,
    },
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }

fn instance(c: &Ctx<'_>, function: &Value, value: &Value, classes: Value) -> Result<bool> {
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &classes)
    } else {
        c.truthy(&base::construct(
            c,
            function,
            vec![value.clone(), classes],
            vec![],
        )?)
    }
}
pub fn from_rep(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    const MODULE: &str = "sympy.polys.matrices.domainmatrix";
    let rep = a.value(1);
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let ddm = base::global_value(c, MODULE, "DDM", Value::Class("DDM".into()))?;
    let sdm = base::global_value(c, MODULE, "SDM", Value::Class("SDM".into()))?;
    if !instance(c, &function, &rep, Value::Tuple(vec![ddm, sdm]))? {
        let dfm = base::global_value(c, MODULE, "DFM", Value::Class("DFM".into()))?;
        let accepted = !dfm.is_none() && {
            let function =
                base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
            let dfm = base::global_value(c, MODULE, "DFM", Value::Class("DFM".into()))?;
            instance(c, &function, &rep, dfm)?
        };
        if !accepted {
            let message = "rep should be of type DDM or SDM";
            return Err(crate::NativeError::Raised {
                module: MODULE,
                class: "TypeError",
                args: vec![Value::str(message)],
                message: message.into(),
            });
        }
    }
    let value = match a.value(0) {
        Value::Str(name) if !c.host.exports_containers() => Value::Class(name),
        value => value,
    };
    let cls = match value {
        Value::Class(name) if !c.host.exports_containers() => crate::object::class::all()
            .find(|spec| spec.name == &*name || spec.key == &*name)
            .map(|spec| Value::ClassIdentity(spec.identity()))
            .unwrap_or(Value::Class(name)),
        value => value,
    };
    let this = base::call_super(
        c,
        &cls,
        base::Base::Native(&CLASS),
        "__new__",
        vec![],
        vec![],
    )?;
    attr::set(c, &this, "rep", rep.clone())?;
    let shape = attr::get(c, &rep, "shape")?;
    attr::set(c, &this, "shape", shape)?;
    let domain = attr::get(c, &rep, "domain")?;
    attr::set(c, &this, "domain", domain)?;
    Ok(this)
}
pub static REPR: Op = Op::method(
    "DomainMatrix.__repr__",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.__repr__",
    "DomainMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let string = base::global_value(
            c,
            "sympy.polys.matrices.domainmatrix",
            "str",
            Value::Builtin("str"),
        )?;
        let rep = attr::get(c, &this, "rep")?;
        let rep = if matches!(string, Value::Builtin("str")) {
            Value::str(&c.host.to_str(&rep)?)
        } else {
            base::construct(c, &string, vec![rep], vec![])?
        };
        // CPython optimizes this literal %-format into sequential formatting:
        // shape.__repr__ runs before the following domain attribute lookup.
        let rep = c.host.to_str(&rep)?;
        let shape = c.host.repr(&attr::get(c, &this, "shape")?)?;
        let domain = c.host.repr(&attr::get(c, &this, "domain")?)?;
        Ok(Value::str(&format!(
            "DomainMatrix({rep}, {shape}, {domain})"
        )))
    },
)
.borrow_objects();
crate::register_ops! { APPLYFUNC, REPR, }

// Read-only data metadata of existing immutable mathematical leaves. General
// owners retain their slots/containers; projections never cache owner state.
fn leaf<'a>(v: &'a Value, field: &str) -> Result<&'a bela_polys::matrices::Rep> {
    match v {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN_MATRIX
                .borrow_data(&__n16_payload_0)
                .is_some() =>
        {
            let rep = crate::models::transport::DOMAIN_MATRIX
                .borrow_data(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(rep)
        }
        Value::Payload(__n16_payload_0)
            if crate::models::transport::MATRIX_REP
                .borrow_data(&__n16_payload_0)
                .is_some() =>
        {
            let rep = crate::models::transport::MATRIX_REP
                .borrow_data(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(rep)
        }
        _ => Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute '{field}'",
            crate::object::value::mro(v)
                .first()
                .copied()
                .unwrap_or("object")
        ))
        .into()),
    }
}
fn domain(_: &Ctx<'_>, v: &Value) -> Result<Value> {
    Ok(Value::Domain(leaf(v, "domain")?.dom().clone()))
}
fn shape(_: &Ctx<'_>, v: &Value) -> Result<Value> {
    let (r, c) = leaf(v, "shape")?.shape();
    Ok(Value::Tuple(vec![
        Value::int(r as i64),
        Value::int(c as i64),
    ]))
}
static DM_DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "DomainMatrix",
    attrs: &[
        ("domain", domain),
        ("shape", shape),
        ("rep", |_, v| match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let rep = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Value::MatrixRep(rep.clone()))
            }
            _ => Err(bela_core::Error::Attribute(
                "'DomainMatrix' object has no attribute 'rep'".into(),
            )
            .into()),
        }),
    ],
};
const REP_DATA: &[(&str, fn(&Ctx<'_>, &Value) -> Result<Value>)] = &[
    ("domain", domain),
    ("shape", shape),
    ("rows", |_, v| {
        Ok(Value::int(leaf(v, "shape")?.shape().0 as i64))
    }),
    ("cols", |_, v| {
        Ok(Value::int(leaf(v, "shape")?.shape().1 as i64))
    }),
    ("fmt", |_, v| {
        Ok(Value::str(if leaf(v, "fmt")?.is_dense() {
            "dense"
        } else {
            "sparse"
        }))
    }),
    ("is_DDM", |_, v| Ok(Value::Bool(leaf(v, "fmt")?.is_dense()))),
    ("is_SDM", |_, v| {
        Ok(Value::Bool(!leaf(v, "fmt")?.is_dense()))
    }),
    ("is_DFM", |_, _| Ok(Value::Bool(false))),
];
static DDM_DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "DDM",
    attrs: REP_DATA,
};
static SDM_DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "SDM",
    attrs: REP_DATA,
};
crate::register_value_attrs! { DM_DATA, DDM_DATA, SDM_DATA, }

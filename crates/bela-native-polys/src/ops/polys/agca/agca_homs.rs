//! Owned homomorphisms share the engine's image/kernel caches across adapters.
use super::{agca::module_of, agca_shapes::convert, dense::perr};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Args, Ctx, Op, Result, Ty, Value,
    op::{Param, pos},
    shared::{Shared, SharedObject},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::agca::{
    Input, Module,
    hom::{self, Hom, HomKind, target},
};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub fn value(c: &Ctx<'_>, h: Arc<Hom>) -> Result<Value> {
    super::agca_hom_object27::from_math(c, &h, None, None)
}
/// The engine-owned homomorphism, answering contract A1's protocols.
pub fn shared(h: Arc<Hom>) -> Shared<Arc<Hom>> {
    Shared::with_protocols("ModuleHomomorphism", &PROTOCOLS, h)
}
/// Contract A1 table: the same functions the legacy arms call.
pub static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols {
    name: "agca_hom",
    repr: Some(|object, _| match owned(object)? {
        Some(h) => repr(&h),
        None => Err(Error::Type("expected a module homomorphism".into()).into()),
    }),
    get_attr: Some(|object, _, name| Ok(owned(object)?.and_then(|h| attribute(&h, name)))),
    ..crate::protocols::Protocols::EMPTY
};
pub fn owned(o: &SharedObject) -> Result<Option<Arc<Hom>>> {
    let Some(state) = o.typed::<Arc<Hom>>() else {
        return Ok(None);
    };
    let h = state
        .lock()
        .map_err(|_| Error::Type("shared homomorphism state poisoned".into()))?
        .clone();
    Ok(Some(h))
}
fn receiver(c: &Ctx<'_>, v: &Value) -> Result<Arc<Hom>> {
    if let Some(o) = c.host.shared_object(v)? {
        if let Some(h) = owned(&o)? {
            return Ok(h);
        }
    }
    Err(Error::Type("expected a module homomorphism".into()).into())
}
fn module(c: &Ctx<'_>, v: &Value) -> Result<Arc<Module>> {
    module_of(c, v)?.ok_or_else(|| Error::Type("expected a module".into()).into())
}
fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(d) = module_of(c, &a.value(0))? else {
        c.host.get_attr(&a.value(0), "container")?;
        return Err(Error::Type("expected a module".into()).into());
    };
    let Some(t) = module_of(c, &a.value(1))? else {
        c.host.get_attr(&a.value(1), "container")?;
        return Err(Error::Type("expected a module".into()).into());
    };
    if d.ring != t.ring {
        return Err(Error::InvalidArgument(format!(
            "Source and codomain must be over same ring, got {} != {}",
            super::agca::module_repr(&d)?,
            super::agca::module_repr(&t)?
        ))
        .into());
    }
    let entries = super::gcd::iterable(c, &a.value(2))?.ok_or_else(|| {
        Error::Type(format!(
            "'{}' object is not iterable",
            c.host.type_name(&a.value(2))
        ))
    })?;
    let target = target(&t);
    let entries = entries
        .iter()
        .map(|e| convert(c, &target, e))
        .collect::<Result<Vec<_>>>()?;
    let h =
        hom::homomorphism(&d, &t, entries.into_iter().map(Input::Seq).collect()).map_err(perr)?;
    let domain = Arc::ptr_eq(&h.domain, &d).then(|| a.value(0));
    let codomain = Arc::ptr_eq(&h.codomain, &t).then(|| a.value(1));
    super::agca_hom_object27::from_math(c, &h, domain, codomain)
}
pub static HOMOMORPHISM: Op = Op::function(
    "homomorphism",
    "sympy.polys.agca.homomorphisms.homomorphism",
    &[
        pos("domain", Ty::Any),
        pos("codomain", Ty::Any),
        pos("matrix", Ty::Any),
    ],
    Ty::Any,
    construct,
)
.borrow_objects();
const SELF: Param = pos("self", Ty::Any);
// One shape for all read-only homomorphism methods, with their typed result.
macro_rules! query {
    ($stat:ident,$name:ident,$wrap:expr) => {
        pub static $stat: Op = Op::method(
            concat!("ModuleHomomorphism.", stringify!($name)),
            concat!(
                "sympy.polys.agca.homomorphisms.ModuleHomomorphism.",
                stringify!($name)
            ),
            "ModuleHomomorphism",
            &[SELF],
            Ty::Any,
            |c, a| {
                let h = receiver(c, &a.value(0))?;
                Ok(($wrap)(h.$name().map_err(perr)?))
            },
        )
        .borrow_objects();
    };
}
query!(INJECTIVE, is_injective, Value::Bool);
query!(SURJECTIVE, is_surjective, Value::Bool);
query!(ISOMORPHISM, is_isomorphism, Value::Bool);
query!(ZERO, is_zero, Value::Bool);
query!(IMAGE, image, Value::AgcaModule);
query!(KERNEL, kernel, Value::AgcaModule);
macro_rules! transform {
    ($stat:ident,$name:ident) => {
        pub static $stat: Op = Op::method(
            concat!("ModuleHomomorphism.", stringify!($name)),
            concat!(
                "sympy.polys.agca.homomorphisms.ModuleHomomorphism.",
                stringify!($name)
            ),
            "ModuleHomomorphism",
            &[SELF, pos("sm", Ty::Any)],
            Ty::Any,
            |c, a| {
                let h = receiver(c, &a.value(0))?;
                value(c, h.$name(&module(c, &a.value(1))?).map_err(perr)?)
            },
        )
        .borrow_objects();
    };
}
transform!(RESTRICT_DOMAIN, restrict_domain);
transform!(RESTRICT_CODOMAIN, restrict_codomain);
transform!(QUOTIENT_DOMAIN, quotient_domain);
transform!(QUOTIENT_CODOMAIN, quotient_codomain);
macro_rules! module_map {
    ($stat:ident,$owner:literal,$name:ident) => {
        pub static $stat: Op = Op::method(
            concat!($owner, ".", stringify!($name)),
            concat!("sympy.polys.agca.modules.", $owner, ".", stringify!($name)),
            $owner,
            &[SELF],
            Ty::Any,
            |c, a| {
                let source = a.value(0);
                let h = module(c, &source)?.$name().map_err(perr)?;
                let original = module(c, &source)?;
                let domain = Arc::ptr_eq(&h.domain, &original).then(|| source.clone());
                let codomain = Arc::ptr_eq(&h.codomain, &original).then(|| source.clone());
                super::agca_hom_object27::from_math(c, &h, domain, codomain)
            },
        )
        .borrow_objects();
    };
}
module_map!(FREE_IDENTITY, "FreeModule", identity_hom);
module_map!(SUB_IDENTITY, "SubModule", identity_hom);
module_map!(QUOT_IDENTITY, "QuotientModule", identity_hom);
module_map!(INCLUSION, "SubModule", inclusion_hom);
module_map!(QUOT_PROJECTION, "QuotientModule", quotient_hom);
module_map!(SUBQUOT_PROJECTION, "SubQuotientModule", quotient_hom);

pub fn repr(h: &Hom) -> Result<String> {
    let core = bela_core::Context::global();
    let (rows, cols) = if h.matrix.is_empty() {
        (0, 0)
    } else {
        (h.matrix[0].len(), h.matrix.len())
    };
    let entries = (0..rows)
        .flat_map(|i| {
            (0..cols).map(move |j| core.domain_to_sympy(&h.matrix[j][i], &h.codomain.ring))
        })
        .collect();
    let matrix = bela_core::matrix_data::Matrix::new(rows, cols, entries);
    let expr = bela_core::matrix_node::from_matrix(core, &matrix);
    let printed = bela_core::display::to_str_checked(&expr)?;
    let suffix = format!(
        " : {} -> {}",
        super::agca::module_repr(&h.domain)?,
        super::agca::module_repr(&h.codomain)?
    );
    let padding = " ".repeat(suffix.chars().count());
    let lines = printed.lines().collect::<Vec<_>>();
    Ok(lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            format!(
                "{line}{}",
                if i == lines.len() / 2 {
                    &suffix
                } else {
                    &padding
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}
pub fn attribute(h: &Hom, name: &str) -> Option<Value> {
    match name {
        "domain" => Some(Value::AgcaModule(h.domain.clone())),
        "codomain" => Some(Value::AgcaModule(h.codomain.clone())),
        "ring" => Some(Value::Domain(h.domain.ring.clone())),
        "__class__" => Some(Value::Class(
            match h.kind {
                HomKind::Free => "FreeModuleHomomorphism",
                HomKind::Sub => "SubModuleHomomorphism",
            }
            .into(),
        )),
        _ => None,
    }
}

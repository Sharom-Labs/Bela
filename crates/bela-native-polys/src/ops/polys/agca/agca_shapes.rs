//! Functional AGCA module and ideal shapes; adapters only transport owned data.
use super::{
    agca::{ideal_of, module_of},
    agca_elements::element_of,
    dense::perr,
};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Param, pos, varargs, varkw};
use crate::{Args, Ctx, IdealValue, ModuleElementKind, ModuleElementValue, Op, Result, Ty, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    agca::{Input, Module, Vector, submodule::Nf},
    domain::Dom,
    orderings::MonomialOrder,
};
const SELF: Param = pos("self", Ty::Any);
const UNARY: &[Param] = &[SELF];
const OTHER: &[Param] = &[SELF, pos("other", Ty::Any)];
macro_rules! method {
    ($stat:ident,$home:literal,$owner:literal,$name:literal,$params:expr,$kernel:expr) => {
        pub static $stat: Op = Op::method(
            concat!($owner, ".", $name),
            concat!("sympy.polys.agca.", $home, ".", $owner, ".", $name),
            $owner,
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
method!(
    FREE_SUBMODULE,
    "modules",
    "FreeModulePolyRing",
    "submodule",
    &[SELF, varargs("gens", Ty::Any), varkw("opts")],
    submodule
);
method!(
    QUOTRING_SUBMODULE,
    "modules",
    "FreeModuleQuotientRing",
    "submodule",
    &[SELF, varargs("gens", Ty::Any), varkw("opts")],
    submodule
);
method!(
    QUOT_SUBMODULE,
    "modules",
    "QuotientModule",
    "submodule",
    &[SELF, varargs("gens", Ty::Any), varkw("opts")],
    submodule
);
method!(
    SUB_SUBMODULE,
    "modules",
    "SubModule",
    "submodule",
    &[SELF, varargs("gens", Ty::Any)],
    submodule
);
method!(
    FREE_QUOTIENT,
    "modules",
    "FreeModule",
    "quotient_module",
    &[SELF, pos("submodule", Ty::Any)],
    quotient
);
method!(
    SUB_QUOTIENT,
    "modules",
    "SubModule",
    "quotient_module",
    &[SELF, pos("other", Ty::Any), varkw("opts")],
    quotient
);
method!(
    SUB_SYZYGY,
    "modules",
    "SubModule",
    "syzygy_module",
    &[SELF, varkw("opts")],
    |c, a| {
        let m = module(c, &a.value(0))?;
        Ok(Value::AgcaModule(
            m.syzygy_module(options(c, &a.varkw)?).map_err(perr)?,
        ))
    }
);
method!(
    SUB_INTERSECT,
    "modules",
    "SubModule",
    "intersect",
    &[SELF, pos("other", Ty::Any), varkw("options")],
    |c, a| {
        let m = module(c, &a.value(0))?;
        let n = sub_other(c, &m, &a.value(1))?;
        let rel = relations(c, &a.varkw, &m, "_intersect")?;
        let (out, r1, r2) = m.intersect(&n).map_err(perr)?;
        let out = Value::AgcaModule(out);
        Ok(if rel {
            Value::Tuple(vec![out, rows(&m.ring, r1, true), rows(&m.ring, r2, true)])
        } else {
            out
        })
    }
);
method!(
    SUB_MODULE_QUOTIENT,
    "modules",
    "SubModule",
    "module_quotient",
    &[SELF, pos("other", Ty::Any), varkw("options")],
    |c, a| {
        let m = module(c, &a.value(0))?;
        let n = sub_other(c, &m, &a.value(1))?;
        let rel = relations(c, &a.varkw, &m, "_module_quotient")?;
        module_quotient(&m, &n, rel)
    }
);
method!(
    SUB_GENERATORS,
    "modules",
    "SubModule",
    "in_terms_of_generators",
    &[SELF, pos("e", Ty::Any)],
    |c, a| {
        let m = module(c, &a.value(0))?;
        let e = a.value(1);
        let data = convert(c, &m, &e).map_err(|err| {
            if c.host.is_coercion_error(&err) {
                Error::InvalidArgument(format!(
                    "{} is not an element of {}",
                    c.host.repr(&e).unwrap_or_default(),
                    super::agca::module_repr(&m).unwrap_or_default()
                ))
                .into()
            } else {
                err
            }
        })?;
        Ok(vector(
            &m.ring,
            m.in_terms_of_generators(&data).map_err(perr)?,
            false,
        ))
    }
);
method!(
    FREE_BASIS,
    "modules",
    "FreeModule",
    "basis",
    UNARY,
    |c, a| {
        let parent = a.value(0);
        let m = module(c, &parent)?;
        Ok(Value::Tuple(
            m.basis()
                .into_iter()
                .map(|v| element(&parent, &m, v))
                .collect(),
        ))
    }
);
macro_rules! multiply {
    ($stat:ident,$owner:literal) => {
        method!($stat, "modules", $owner, "multiply_ideal", OTHER, |c, a| {
            let m = module(c, &a.value(0))?;
            let i = ideal(c, &a.value(1))?;
            Ok(Value::AgcaModule(m.multiply_ideal(&i.m).map_err(perr)?))
        });
    };
}
multiply!(FREE_MULTIPLY, "FreeModule");
multiply!(SUB_MULTIPLY, "SubModule");
method!(
    SUB_REDUCE,
    "modules",
    "SubModule",
    "reduce_element",
    &[SELF, pos("x", Ty::Any)],
    |_, a| Ok(a.value(1))
);
method!(
    SUBPOLY_REDUCE,
    "modules",
    "SubModulePolyRing",
    "reduce_element",
    &[
        SELF,
        pos("x", Ty::Any),
        crate::op::opt("NF", Ty::Any, crate::op::Lit::None)
    ],
    |c, a| {
        let m = module(c, &a.value(0))?;
        let parent = Value::AgcaModule(m.container());
        let container = m.container();
        let x = a.value(1);
        // Source requires actual domain elements, not coercible expression scalars.
        let data = if let Some(e) = element_of(c, &x)? {
            container
                .convert(Input::Elem(&e.module, &e.data))
                .map_err(perr)?
        } else {
            let mut data = Vec::new();
            for v in items(c, &x)? {
                if !crate::elements::of_type(c, &m.ring, &v)? {
                    return Err(Error::Attribute(format!(
                        "'{}' object has no attribute 'to_dict'",
                        c.host.type_name(&v)
                    ))
                    .into());
                }
                data.push(crate::elements::convert(c, &v, &m.ring)?);
            }
            container.convert(Input::Seq(data)).map_err(perr)?
        };
        Ok(element(
            &parent,
            &container,
            m.reduce_element(&data, normal_form(c, &a.value(2))?)
                .map_err(perr)?,
        ))
    }
);
method!(
    MODULE_SUBSET,
    "modules",
    "Module",
    "subset",
    OTHER,
    |c, a| {
        let parent = a.value(0);
        let iterator = c.host.iterator(&a.value(1))?;
        while let Some(value) = c.host.next_item(&iterator)? {
            let out = if c.host.overrides(&parent, "contains") {
                c.host
                    .call_method(&parent, "contains", vec![value], vec![])?
            } else {
                let args = crate::bind(
                    &super::agca_elements::MODULE_CONTAINS,
                    vec![parent.clone(), value],
                    Vec::<(&str, Value)>::new(),
                )?;
                super::agca_elements::MODULE_CONTAINS.run(c, &args)?
            };
            if !c.host.truthy(&out)? {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(true))
    }
);
method!(
    IDEAL_CONTAINS,
    "ideals",
    "Ideal",
    "contains",
    &[SELF, pos("elem", Ty::Any)],
    |c, a| {
        let i = ideal(c, &a.value(0))?;
        let e = crate::elements::convert(c, &a.value(1), &i.ring)?;
        Ok(Value::Bool(
            bela_polys::agca::ideal::contains(&i.m, e).map_err(perr)?,
        ))
    }
);
method!(IDEAL_SUBSET, "ideals", "Ideal", "subset", OTHER, |c, a| {
    let i = ideal(c, &a.value(0))?;
    let other = a.value(1);
    if let Some(j) = ideal_of(c, &other)? {
        return Ok(Value::Bool(i.m.is_submodule(&j.m).map_err(perr)?));
    }
    let iterator = c.host.iterator(&other)?;
    while let Some(v) = c.host.next_item(&iterator)? {
        let e = crate::elements::convert(c, &v, &i.ring)?;
        if !bela_polys::agca::ideal::contains(&i.m, e).map_err(perr)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
});
method!(
    IDEAL_QUOTIENT,
    "ideals",
    "Ideal",
    "quotient",
    &[SELF, pos("J", Ty::Any), varkw("opts")],
    |c, a| {
        let i = ideal(c, &a.value(0))?;
        let j = checked_ideal(c, &i, &a.value(1))?;
        module_quotient(
            &i.m,
            &j.m,
            relations(c, &a.varkw, &i.m, "_module_quotient")?,
        )
    }
);
method!(
    IDEAL_REDUCE,
    "ideals",
    "Ideal",
    "reduce_element",
    &[SELF, pos("x", Ty::Any)],
    |_, a| Ok(a.value(1))
);
method!(
    IDEAL_GENERATORS,
    "ideals",
    "ModuleImplementedIdeal",
    "in_terms_of_generators",
    &[SELF, pos("e", Ty::Any)],
    |c, a| {
        let i = ideal(c, &a.value(0))?;
        let x = crate::elements::convert(c, &a.value(1), &i.ring)?;
        Ok(vector(
            &i.ring,
            bela_polys::agca::ideal::in_terms_of_generators(&i.m, x).map_err(perr)?,
            false,
        ))
    }
);
method!(
    IDEAL_IMPL_REDUCE,
    "ideals",
    "ModuleImplementedIdeal",
    "reduce_element",
    &[SELF, pos("x", Ty::Any), varkw("options")],
    |c, a| {
        let i = ideal(c, &a.value(0))?;
        let x = crate::elements::convert(c, &a.value(1), &i.ring)?;
        let nf = a
            .varkw
            .iter()
            .find(|(n, _)| n == "NF")
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::None);
        let result = bela_polys::agca::ideal::reduce_element(&i.m, x, normal_form(c, &nf)?)
            .map_err(perr)?;
        Ok(Value::element(&i.ring, result))
    }
);

macro_rules! ideal_binary {
    ($stat:ident,$name:literal,$kernel:path) => {
        method!(
            $stat,
            "ideals",
            "Ideal",
            $name,
            &[SELF, pos("J", Ty::Any)],
            |c, a| {
                let i = ideal(c, &a.value(0))?;
                let j = checked_ideal(c, &i, &a.value(1))?;
                let m = $kernel(&i.m, &j.m).map_err(perr)?;
                Ok(Value::AgcaIdeal(Arc::new(IdealValue {
                    ring: i.ring.clone(),
                    m,
                })))
            }
        );
    };
}
ideal_binary!(IDEAL_UNION, "union", bela_polys::agca::ideal::union);
ideal_binary!(IDEAL_PRODUCT, "product", bela_polys::agca::ideal::product);
ideal_binary!(
    IDEAL_INTERSECT,
    "intersect",
    bela_polys::agca::ideal::intersect
);
macro_rules! module_predicate {
    ($stat:ident,$owner:literal) => {
        method!($stat, "modules", $owner, "is_submodule", OTHER, |c, a| {
            let m = module(c, &a.value(0))?;
            let Some(n) = module_of(c, &a.value(1))? else {
                return Ok(Value::Bool(false));
            };
            Ok(Value::Bool(m.is_submodule(&n).map_err(perr)?))
        });
    };
}
module_predicate!(FREE_IS_SUBMODULE, "FreeModule");
module_predicate!(SUB_IS_SUBMODULE, "SubModule");
module_predicate!(QUOT_IS_SUBMODULE, "QuotientModule");
macro_rules! module_query {
    ($stat:ident,$owner:literal,$name:literal,$kernel:ident) => {
        method!($stat, "modules", $owner, $name, UNARY, |c, a| {
            // UNARY has no receiver default: borrow the existing transport.
            Ok(Value::Bool(
                module(c, a.given(0).unwrap_or(&Value::None))?
                    .$kernel()
                    .map_err(perr)?,
            ))
        });
    };
}
module_query!(SUB_IS_FULL, "SubModule", "is_full_module", is_full_module);
module_query!(
    SUBQUOT_IS_FULL,
    "SubQuotientModule",
    "is_full_module",
    is_full_module
);
module_query!(FREE_IS_ZERO, "FreeModule", "is_zero", is_zero);
module_query!(SUB_IS_ZERO, "SubModule", "is_zero", is_zero);
module_query!(QUOT_IS_ZERO, "QuotientModule", "is_zero", is_zero);
method!(SUB_UNION, "modules", "SubModule", "union", OTHER, |c, a| {
    let m = module(c, &a.value(0))?;
    let n = sub_other(c, &m, &a.value(1))?;
    Ok(Value::AgcaModule(m.union(&n).map_err(perr)?))
});

fn module(c: &Ctx<'_>, v: &Value) -> Result<Arc<Module>> {
    module_of(c, v)?.ok_or_else(|| Error::Type("expected a module".into()).into())
}
fn ideal(c: &Ctx<'_>, v: &Value) -> Result<Arc<IdealValue>> {
    ideal_of(c, v)?.ok_or_else(|| Error::Type("expected an ideal".into()).into())
}
fn checked_ideal(c: &Ctx<'_>, i: &IdealValue, v: &Value) -> Result<Arc<IdealValue>> {
    if let Some(j) = ideal_of(c, v)? {
        if i.ring == j.ring {
            return Ok(j);
        }
    }
    Err(Error::InvalidArgument(format!(
        "J must be an ideal of {}, got {}",
        i.ring.name(),
        c.host.to_str(v)?
    ))
    .into())
}
fn sub_other(c: &Ctx<'_>, m: &Arc<Module>, v: &Value) -> Result<Arc<Module>> {
    let Some(n) = module_of(c, v)? else {
        return Err(Error::Type(format!("{} is not a SubModule", c.host.to_str(v)?)).into());
    };
    if n.sub().is_none() {
        return Err(Error::Type(format!(
            "{} is not a SubModule",
            super::agca::module_repr(&n)?
        ))
        .into());
    }
    if !m.container().equals(&n.container()).map_err(perr)? {
        return Err(Error::InvalidArgument(format!(
            "{} is contained in a different free module",
            super::agca::module_repr(&n)?
        ))
        .into());
    }
    Ok(n)
}
fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    super::gcd::iterable(c, v)?.ok_or_else(|| {
        Error::Type(format!("'{}' object is not iterable", c.host.type_name(v))).into()
    })
}
pub fn convert(c: &Ctx<'_>, m: &Arc<Module>, v: &Value) -> Result<Vector> {
    convert_vector(c, m, v, false)
}

fn convert_vector(c: &Ctx<'_>, m: &Arc<Module>, v: &Value, for_submodule: bool) -> Result<Vector> {
    if let Some(e) = element_of(c, v)? {
        return m.convert(Input::Elem(&e.module, &e.data)).map_err(perr);
    }
    if matches!(v,Value::Int(i) if i.is_zero()) {
        return m.convert(Input::Zero).map_err(perr);
    }
    let data = items(c, v)?
        .iter()
        .map(|v| {
            let result = crate::elements::convert(c, v, &m.ring);
            if for_submodule
                && let Err(error) = &result
                && c.host.is_coercion_error(error)
                && let Some(ring) = m.ring.agca().and_then(|ring| ring.old())
                && let Some(expression) = match v {
                    Value::Expr(expression) => Some(expression.clone()),
                    v => c.host.basic_expr(v)?,
                }
            {
                // Local module construction treats the numerator and
                // denominator as polynomials in the declared generators.
                let generators = ring
                    .ring
                    .symbols
                    .iter()
                    .map(bela_polytools::bridge::gen_expr)
                    .collect::<Vec<_>>();
                let (numerator, denominator) = c.core.as_numer_denom(&expression);
                if let Err(Error::Polynomial(message)) = bela_polytools::bridge::parallel_dict(
                    c.core,
                    &[numerator, denominator],
                    &generators,
                    &bela_polytools::bridge::CoeffMode::Greedy,
                    true,
                ) {
                    return Err(Error::Polynomial(message).into());
                }
            }
            result
        })
        .collect::<Result<_>>()?;
    m.convert(Input::Seq(data)).map_err(perr)
}
fn element(parent: &Value, m: &Arc<Module>, data: Vector) -> Value {
    Value::AgcaElement(Arc::new(ModuleElementValue {
        module: m.clone(),
        source: parent.clone(),
        data,
        kind: if m.is_quotient_like() {
            ModuleElementKind::Quotient
        } else {
            ModuleElementKind::Free
        },
    }))
}
fn vector(k: &Dom, v: Vector, tuple: bool) -> Value {
    let values = v.into_iter().map(|e| Value::element(k, e)).collect();
    if tuple {
        Value::Tuple(values)
    } else {
        Value::List(values)
    }
}
fn rows(k: &Dom, r: Vec<Vector>, tuple: bool) -> Value {
    Value::List(r.into_iter().map(|v| vector(k, v, tuple)).collect())
}
fn options(c: &Ctx<'_>, opts: &[(String, Value)]) -> Result<Option<(MonomialOrder, bool)>> {
    if opts.is_empty() {
        return Ok(None);
    }
    let mut order = MonomialOrder::Lex;
    let mut top = true;
    for (key, value) in opts {
        match key.as_str() {
            "order" => {
                if let Some(source_order) = super::order_object15::canonical(c, value)? {
                    order = source_order;
                    continue;
                }
                let name = c.host.to_str(value)?;
                order = MonomialOrder::from_name(&name).ok_or_else(|| {
                    Error::InvalidArgument(format!(
                        "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {}",
                        c.host.repr(value).unwrap_or_default()
                    ))
                })?;
            }
            "TOP" => top = c.host.truthy(value)?,
            other => {
                return Err(Error::Type(format!(
                    "submodule() got an unexpected keyword argument '{other}'"
                ))
                .into());
            }
        }
    }
    Ok(Some((order, top)))
}
fn submodule(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = module(c, &a.value(0))?;
    let target = m.container();
    let subset_error = || -> Result<crate::NativeError> {
        let arguments = c.host.repr(&Value::Tuple(a.varargs.clone()))?;
        Ok(Error::InvalidArgument(format!(
            "{arguments} not a subset of {}",
            super::agca::module_repr(&m)?
        ))
        .into())
    };
    let gens = a
        .varargs
        .iter()
        .map(|v| convert_vector(c, &target, v, true))
        .collect::<Result<_>>()
        .map_err(|error| {
            if m.sub().is_some() && c.host.is_coercion_error(&error) {
                subset_error().unwrap_or_else(|error| error)
            } else {
                error
            }
        })?;
    let opts = if m.sub().is_some() {
        None
    } else {
        options(c, &a.varkw)?
    };
    Ok(Value::AgcaModule(m.submodule(gens, opts).map_err(perr)?))
}
fn quotient(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = module(c, &a.value(0))?;
    let n = module(c, &a.value(1))?;
    Ok(Value::AgcaModule(m.quotient_module(&n).map_err(perr)?))
}
fn relations(c: &Ctx<'_>, opts: &[(String, Value)], m: &Module, method: &str) -> Result<bool> {
    let mut result = false;
    for (key, v) in opts {
        if key == "relations" {
            result = c.host.truthy(v)?;
        } else {
            return Err(Error::Type(format!(
                "{}.{method}() got an unexpected keyword argument '{key}'",
                super::agca::module_type(m).0
            ))
            .into());
        }
    }
    Ok(result)
}
fn module_quotient(m: &Arc<Module>, n: &Arc<Module>, relations: bool) -> Result<Value> {
    let (out, rel) = m.module_quotient(n, relations).map_err(|e| match e {
        bela_polys::domain::PolyError::NotImplemented(message)
            if message == "relations of a module quotient by several generators" =>
        {
            crate::NativeError::Core(Error::NotImplemented(String::new()))
        }
        e => perr(e),
    })?;
    let out = Value::AgcaIdeal(Arc::new(IdealValue {
        ring: m.ring.clone(),
        m: out,
    }));
    Ok(if relations {
        Value::Tuple(vec![out, rows(&m.ring, rel, false)])
    } else {
        out
    })
}
fn normal_form(c: &Ctx<'_>, v: &Value) -> Result<Option<Nf>> {
    if matches!(v, Value::None) {
        return Ok(None);
    }
    let name = c.host.get_attr(v, "__name__")?;
    let name = c.host.to_str(&name)?;
    Ok(Some(match name.as_str() {
        "sdm_nf_mora" => Nf::Mora,
        "sdm_nf_buchberger_reduced" => Nf::BuchbergerReduced,
        _ => return Err(Error::NotImplemented(format!("reduce_element with NF={name}")).into()),
    }))
}

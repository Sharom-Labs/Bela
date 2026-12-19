//! Shared-table operations of `sympy.categories.baseclasses` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::categories_context_tier2 as categories;
use super::categories_diagram_tier2::diagram_mapping;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, compare, iter};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::{Error, Node, Special};

fn constructor(
    c: &Ctx<'_>,
    name: &str,
    spec: &'static crate::object::class::ClassSpec,
    args: Vec<Value>,
) -> Result<Value> {
    let class = base::global_value(
        c,
        "sympy.categories.baseclasses",
        name,
        Value::ClassIdentity(spec.identity()),
    )?;
    base::construct(c, &class, args, vec![])
}
fn equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> {
    let value = if matches!(left, Value::Foreign(_)) || matches!(right, Value::Foreign(_)) {
        c.host.rich_compare("==", left, right)?
    } else {
        compare::rich_equal(c, left, right)?
    };
    c.host.truthy(&value)
}

/// `hom(self, A, B)`
pub static DIAGRAM_HOM: Op = Op::method(
    "Diagram.hom",
    "sympy.categories.baseclasses.Diagram.hom",
    "Diagram",
    &[pos("self", Ty::Any), pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    diagram_hom,
)
.borrow_objects();

fn diagram_hom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut output = Vec::new();
    for name in ["premises", "conclusions"] {
        let mapping = diagram_mapping(c, &a.value(0), name)?;
        let keys = attr::call(c, &mapping, "keys", vec![])?;
        let iterator = iter::of(c, &keys)?;
        let mut morphisms = Vec::new();
        while let Some(morphism) = c.host.next_object(&iterator)? {
            if equal(
                c,
                &categories::attribute(c, &morphism, "domain")?,
                &a.value(1),
            )? && equal(
                c,
                &categories::attribute(c, &morphism, "codomain")?,
                &a.value(2),
            )? {
                morphisms.push(c.sympify_expr(&morphism)?);
            }
        }
        output.push(Value::Expr(c.core.finite_set(morphisms, true)?));
    }
    Ok(Value::Tuple(output))
}

/// `subdiagram_from_objects(self, objects)`
pub static DIAGRAM_SUBDIAGRAM_FROM_OBJECTS: Op = Op::method(
    "Diagram.subdiagram_from_objects",
    "sympy.categories.baseclasses.Diagram.subdiagram_from_objects",
    "Diagram",
    &[pos("self", Ty::Any), pos("objects", Ty::Any)],
    Ty::Any,
    diagram_subdiagram_from_objects,
)
.borrow_objects();

fn diagram_subdiagram_from_objects(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let objects = a.value(1);
    let all = categories::attribute(c, &this, "objects")?;
    let subset = attr::call(c, &objects, "is_subset", vec![all])?;
    if !c.host.truthy(&subset)? {
        return Err(Error::InvalidArgument(
            "Supplied objects should all belong to the diagram.".into(),
        )
        .into());
    }
    let mut maps = Vec::new();
    for name in ["premises", "conclusions"] {
        let mapping = diagram_mapping(c, &this, name)?;
        let items = attr::call(c, &mapping, "items", vec![])?;
        let iterator = iter::of(c, &items)?;
        let mut selected = Vec::new();
        while let Some(pair) = c.host.next_object(&iterator)? {
            let pair = super::fact_kb9::unpack(c, &pair, 2)?;
            let mut included = true;
            for endpoint in ["domain", "codomain"] {
                let endpoint = categories::attribute(c, &pair[0], endpoint)?;
                let contains = attr::call(c, &objects, "contains", vec![endpoint])?;
                let contains = c.sympify_expr(&contains)?;
                if !matches!(contains.node(), Node::Special(Special::True)) {
                    included = false;
                    break;
                }
            }
            if included {
                selected.push((pair[0].clone(), pair[1].clone()));
            }
        }
        maps.push(Value::Dict(selected));
    }
    constructor(c, "Diagram", &categories::DIAGRAM, maps)
}

crate::register_ops! {
    DIAGRAM_HOM,
    DIAGRAM_SUBDIAGRAM_FROM_OBJECTS,
    COMPOSITEMORPHISM_FLATTEN,
    MORPHISM_COMPOSE,
}

/// `flatten(self, new_name)`
pub static COMPOSITEMORPHISM_FLATTEN: Op = Op::method(
    "CompositeMorphism.flatten",
    "sympy.categories.baseclasses.CompositeMorphism.flatten",
    "CompositeMorphism",
    &[pos("self", Ty::Any), pos("new_name", Ty::Any)],
    Ty::Any,
    compositemorphism_flatten,
)
.borrow_objects();

fn compositemorphism_flatten(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let domain = categories::attribute(c, &this, "domain")?;
    let codomain = categories::attribute(c, &this, "codomain")?;
    constructor(
        c,
        "NamedMorphism",
        &categories::NAMED,
        vec![domain, codomain, a.value(1)],
    )
}

/// `compose(self, other)`
pub static MORPHISM_COMPOSE: Op = Op::method(
    "Morphism.compose",
    "sympy.categories.baseclasses.Morphism.compose",
    "Morphism",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    morphism_compose,
)
.borrow_objects();

fn morphism_compose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    constructor(
        c,
        "CompositeMorphism",
        &categories::COMPOSITE,
        vec![a.value(1), a.value(0)],
    )
}

//! Diagram relations through the shared mapping and comparison protocols.
use crate::object::{attr, compare, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

/// `is_subdiagram(self, diagram)`
pub static DIAGRAM_IS_SUBDIAGRAM: Op = Op::method(
    "Diagram.is_subdiagram",
    "sympy.categories.baseclasses.Diagram.is_subdiagram",
    "Diagram",
    &[pos("self", Ty::Any), pos("diagram", Ty::Any)],
    Ty::Any,
    diagram_is_subdiagram,
)
.borrow_objects();

fn diagram_is_subdiagram(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let diagram = a.value(1);
    for name in ["premises", "conclusions"] {
        let mapping = diagram_mapping(c, &diagram, name)?;
        let iterator = iter::of(c, &mapping)?;
        while let Some(morphism) = c.host.next_object(&iterator)? {
            // Match the source's repeated live reads and short-circuit order.
            let own = diagram_mapping(c, &this, name)?;
            if !slot::contains(c, &own, &morphism)? {
                return Ok(Value::Bool(false));
            }
            let other = diagram_mapping(c, &diagram, name)?;
            let left = slot::get_item(c, &other, &morphism)?;
            let own = diagram_mapping(c, &this, name)?;
            let right = slot::get_item(c, &own, &morphism)?;
            let equal = if matches!(&left, Value::Foreign(_)) || matches!(&right, Value::Foreign(_))
            {
                // Direct Python == must call __eq__ even for identical objects.
                c.host.rich_compare("==", &left, &right)?
            } else {
                compare::rich_equal(c, &left, &right)?
            };
            if !c.host.truthy(&equal)? {
                return Ok(Value::Bool(false));
            }
        }
    }
    Ok(Value::Bool(true))
}

/// A native Diagram node retains its two immutable Dict arguments. Runtime
/// receivers keep their live properties instead; structural C records use
/// the same ordinary attribute path as other general object-model values.
pub fn diagram_mapping(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    let node = if !c.host.exports_containers() {
        // Basic-backed hosted handles retain the immutable node projection
        // even when their mutable runtime identity is represented separately.
        value.to_expr()
    } else {
        None
    };
    if let Some(node) = node
        && super::categories_context_tier2::with_cat(c.core, |cat| cat.role(&node))
            == Some(bela_categories::Role::Diagram)
    {
        let index = usize::from(name == "conclusions");
        let args = node.args();
        let dict = args
            .get(index)
            .ok_or_else(|| bela_core::Error::Index("tuple index out of range".into()))?;
        let items = dict
            .args()
            .iter()
            .map(|pair| {
                let args = pair.args();
                if args.len() != 2 {
                    return Err(bela_core::Error::Type(
                        "diagram dictionary item must be a pair".into(),
                    )
                    .into());
                }
                Ok((Value::Expr(args[0].clone()), Value::Expr(args[1].clone())))
            })
            .collect::<Result<Vec<_>>>()?;
        return crate::object::copy::adopt_snapshot(c, Value::Dict(items));
    }
    let mapping = attr::get(c, value, name)?;
    // A Hosted receiver can route back through a runtime host while its
    // property is already an immutable Dict projection. Decode that canonical
    // value in either host; retained foreign mappings keep their live slots.
    let symbolic = if let Some(state) = crate::object::instance::of(&mapping) {
        std::ptr::eq(
            crate::object::instance::spec(&state)?,
            &super::dict_accessors::CLASS,
        )
    } else if let Some(node) = mapping.to_expr() {
        matches!(node.node(), bela_core::Node::Opaque(class, _)
            if class.id() == crate::object::class::node_class(&super::dict_accessors::CLASS).id())
    } else {
        false
    };
    let mapping = if symbolic {
        super::dict_accessors::dictionary(c, &mapping)?
    } else {
        mapping
    };
    if c.host.exports_containers() {
        Ok(mapping)
    } else {
        crate::object::copy::adopt_snapshot(c, mapping)
    }
}

crate::register_ops! { DIAGRAM_IS_SUBDIAGRAM, }

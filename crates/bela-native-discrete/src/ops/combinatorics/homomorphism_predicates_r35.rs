//! Homomorphism predicates retain the receiver's live method protocols.
use crate::object::{attr, compare};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static IS_ISOMORPHISM: Op = Op::method(
    "GroupHomomorphism.is_isomorphism",
    "sympy.combinatorics.homomorphisms.GroupHomomorphism.is_isomorphism",
    "GroupHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    is_isomorphism,
)
.borrow_objects();
pub static IS_INJECTIVE: Op = Op::method(
    "GroupHomomorphism.is_injective",
    "sympy.combinatorics.homomorphisms.GroupHomomorphism.is_injective",
    "GroupHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| unit_order(c, a, "kernel"),
)
.borrow_objects();
pub static IS_TRIVIAL: Op = Op::method(
    "GroupHomomorphism.is_trivial",
    "sympy.combinatorics.homomorphisms.GroupHomomorphism.is_trivial",
    "GroupHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| unit_order(c, a, "image"),
)
.borrow_objects();
pub static IS_SURJECTIVE: Op = Op::method(
    "GroupHomomorphism.is_surjective",
    "sympy.combinatorics.homomorphisms.GroupHomomorphism.is_surjective",
    "GroupHomomorphism",
    &[pos("self", Ty::Any)],
    Ty::Any,
    is_surjective,
)
.borrow_objects();
crate::register_ops! { IS_ISOMORPHISM, IS_INJECTIVE, IS_TRIVIAL, IS_SURJECTIVE }

fn infinity(c: &Ctx<'_>) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(Value::Expr(c.core.special(bela_core::Special::Infinity)));
    }
    let registry =
        match c
            .host
            .module_namespace_value("sympy.combinatorics.homomorphisms", "S", Value::None)
        {
            Ok(registry) => registry,
            Err(error)
                if c.host
                    .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
            {
                c.host
                    .module_namespace_value("builtins", "S", Value::None)?
            }
            Err(error) => return Err(error),
        };
    attr::get(c, &registry, "Infinity")
}

fn is_surjective(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let image = attr::call(c, &receiver, "image", vec![])?;
    let image_order = attr::call(c, &image, "order", vec![])?;
    let codomain = attr::get(c, &receiver, "codomain")?;
    let codomain_order = attr::call(c, &codomain, "order", vec![])?;
    if c.host.same_object(&image_order, &infinity(c)?)
        && c.host.same_object(&codomain_order, &infinity(c)?)
    {
        return Ok(Value::None);
    }
    compare::rich_equal(c, &image_order, &codomain_order)
}

fn unit_order(c: &Ctx<'_>, a: &Args, method: &str) -> Result<Value> {
    let group = attr::call(c, &a.value(0), method, vec![])?;
    let order = attr::call(c, &group, "order", vec![])?;
    compare::rich_equal(c, &order, &Value::int(1))
}

fn is_isomorphism(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let injective = attr::call(c, &receiver, "is_injective", vec![])?;
    if !c.truthy(&injective)? {
        return Ok(injective);
    }
    attr::call(c, &receiver, "is_surjective", vec![])
}

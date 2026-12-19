//! Beam record initialization policy, independent of a frontend's value type.
//!
//! The adapter implements only attribute assignment, nominal type inspection
//! and builtin container allocation. In particular `set` must retain descriptor
//! dispatch and must not hold a record lock while invoking a runtime callback.

/// Values of the public Beam constructor, in its original argument order.
pub struct Initial<V> {
    pub length: V,
    pub elastic_modulus: V,
    pub second_moment: V,
    pub area: V,
    pub variable: V,
    pub base_char: V,
    pub ild_variable: V,
}

pub trait Initialization<V> {
    type Error;

    fn set(&mut self, name: &str, value: V) -> Result<(), Self::Error>;
    fn geometry_entity(&mut self, value: &V) -> Result<bool, Self::Error>;
    fn none(&mut self) -> V;
    fn zero(&mut self) -> V;
    fn false_value(&mut self) -> V;
    fn list(&mut self) -> V;
    fn dict(&mut self) -> V;
    fn boundary_conditions(&mut self) -> V;
}

/// Keep assignment and callback order, including partial state after an error.
/// No all-or-nothing constructor transaction is permitted here.
pub fn initialize<V, H: Initialization<V>>(
    host: &mut H,
    input: Initial<V>,
) -> Result<(), H::Error> {
    host.set("length", input.length)?;
    host.set("elastic_modulus", input.elastic_modulus)?;
    if host.geometry_entity(&input.second_moment)? {
        host.set("cross_section", input.second_moment)?;
    } else {
        let none = host.none();
        host.set("cross_section", none)?;
        host.set("second_moment", input.second_moment)?;
    }
    host.set("variable", input.variable)?;
    host.set("ild_variable", input.ild_variable)?;
    host.set("_base_char", input.base_char)?;
    let conditions = host.boundary_conditions();
    host.set("_boundary_conditions", conditions)?;
    let zero = host.zero();
    host.set("_load", zero)?;
    host.set("area", input.area)?;
    for name in LIST_FIELDS {
        let value = host.list();
        host.set(name, value)?;
    }
    for name in ["_reaction_loads", "_ild_reactions"] {
        let value = host.dict();
        host.set(name, value)?;
    }
    for name in ["_ild_shear", "_ild_moment", "_original_load"] {
        let value = host.zero();
        host.set(name, value)?;
    }
    let value = host.false_value();
    host.set("_joined_beam", value)
}

pub const BOUNDARY_KINDS: &[&str] = &["deflection", "slope", "bending_moment", "shear_force"];
pub const LIST_FIELDS: &[&str] = &[
    "_applied_supports",
    "_applied_rotation_hinges",
    "_applied_sliding_hinges",
    "_rotation_hinge_symbols",
    "_sliding_hinge_symbols",
    "_support_as_loads",
    "_applied_loads",
];

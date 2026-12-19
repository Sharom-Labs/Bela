//! Preserve hidden unit display slots before a generic cross-context import.
use crate::Result;
use bela_core::{Context, Expr, Node, Special};
use bela_physics::prelude::*;

pub fn unit(target: &Context, e: &Expr) -> Result<Expr> {
    Ok(match e.node() {
        Node::Compound(bela_physics::units::head::DIMENSION, a) => {
            let name = target.import(&a[0])?;
            let symbol = if matches!(a[1].node(), Node::Symbol(_)) {
                Some(target.import(&a[1])?)
            } else {
                None
            };
            target.unit_dimension(&name, symbol.as_ref())?
        }
        Node::Compound(
            k @ (bela_physics::units::head::QUANTITY
            | bela_physics::units::head::PHYSICAL_CONSTANT),
            a,
        ) => {
            let name = target.import(&a[0])?;
            let abbrev = target.import(&a[1])?;
            let display: [Option<String>; 4] = std::array::from_fn(|i| {
                if let Node::Symbol(s) = a[i + 2].node() {
                    Some(s.name().to_string())
                } else {
                    None
                }
            });
            target.unit_quantity(
                *k == bela_physics::units::head::PHYSICAL_CONSTANT,
                &name,
                &abbrev,
                display.each_ref().map(|s| s.as_deref()),
                matches!(a[6].node(), Node::Special(Special::True)),
            )?
        }
        _ => target.import(&e)?,
    })
}

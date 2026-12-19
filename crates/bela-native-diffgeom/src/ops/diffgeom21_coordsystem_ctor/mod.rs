//! Shared-table operations of `sympy.diffgeom.diffgeom` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, instance, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::value::Value;
use bela_core::Node;
use bela_diffgeom::Dg;
use bela_diffgeom::Role;
use bela_diffgeom::coordsys::SymbolArg;

/// `__new__(cls, name, patch, symbols=None, relations={}, **kwargs)`
pub static COORDSYSTEM_DUNDER_NEW: Op = Op::method(
    "CoordSystem.__new__",
    "sympy.diffgeom.diffgeom.CoordSystem.__new__",
    "CoordSystem",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("patch", Ty::Any),
        opt("symbols", Ty::Any, Lit::None),
        opt("relations", Ty::Any, Lit::EmptyDict),
        varkw("kwargs"),
    ],
    Ty::Any,
    coordsystem_dunder_new,
)
.staticmethod()
.borrow_objects();

fn coordsystem_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = model::name_argument(c, &a.value(1))?;
    let name_node = c.basic(&name)?;
    let patch = model::node(c, &a.value(2))?;
    let mut symbols = if c.host.same_object(&a.value(3), &Value::None) {
        None
    } else {
        let mut symbols = Vec::new();
        for item in crate::object::iter::items(c, &a.value(3))? {
            if let Some(text) = c.string_value(&item) {
                symbols.push(SymbolArg::Name(text));
            } else if let Some(node) = c.host.basic_expr(&item)? {
                symbols.push(SymbolArg::Symbol(c.core.import(&node)?));
            }
        }
        Some(symbols)
    };
    let names = if c.host.same_object(&a.value(3), &Value::None) {
        a.varkw
            .iter()
            .find(|(name, _)| name == "names")
            .map_or(Value::None, |(_, value)| value.clone())
    } else {
        Value::None
    };
    let names = if c.host.same_object(&names, &Value::None) {
        None
    } else {
        Some(
            crate::object::iter::items(c, &names)?
                .iter()
                .map(|name| c.string(name, "name"))
                .collect::<Result<Vec<_>>>()?,
        )
    };
    if symbols.is_none() && names.is_none() {
        let size = c.host.index_integer(&attr::get(c, &a.value(2), "dim")?)?;
        let Node::Str(name) = name_node.node() else {
            unreachable!("canonical Str");
        };
        let mut index = bela_core::Integer::from(0);
        let mut defaults = Vec::new();
        while index < size {
            c.host.check_runtime_signals()?;
            defaults.push(SymbolArg::Canonical(c.core.symbol_with(
                &format!("{name}_{index}"),
                &[(bela_core::assume::Fact::Real, true)],
            )?));
            index = index.add(&bela_core::Integer::from(1));
        }
        symbols = Some(defaults);
    }
    let classes = model::classes();
    let dg = Dg::new(c.core, &classes);
    // Emit symbol deprecations before inspecting relations, as in the source.
    let (prepared, warnings) = dg.coord_system(&name_node, &patch, symbols, names, vec![])?;
    for message in warnings {
        model::warn(c, &message)?;
    }
    let symbols = prepared.args()[2]
        .args()
        .iter()
        .cloned()
        .map(SymbolArg::Canonical)
        .collect();
    let relation_map = crate::object::copy::adopt_snapshot(c, a.value(4))?;
    let entries = attr::call(c, &relation_map, "items", vec![])?;
    let mut relations = Vec::new();
    let mut ordered = Vec::new();
    for item in crate::object::iter::items(c, &entries)? {
        let key = slot::get_item(c, &item, &Value::int(0))?;
        let value = slot::get_item(c, &item, &Value::int(1))?;
        let left = model::name_argument(c, &slot::get_item(c, &key, &Value::int(0))?)?;
        let right = model::name_argument(c, &slot::get_item(c, &key, &Value::int(1))?)?;
        let lambda = c
            .host
            .basic_expr(&value)?
            .is_some_and(|e| bela_core::lambda::is_lambda(&e));
        let (signature, expr) = if lambda {
            (
                attr::get(c, &value, "signature")?,
                attr::get(c, &value, "expr")?,
            )
        } else {
            (
                slot::get_item(c, &value, &Value::int(0))?,
                slot::get_item(c, &value, &Value::int(1))?,
            )
        };
        let signature = crate::object::iter::items(c, &signature)?
            .iter()
            .map(|v| Ok(c.core.import(&c.sympify_expr(v)?)?))
            .collect::<Result<Vec<_>>>()?;
        let expressions = crate::object::iter::items(c, &expr)?
            .iter()
            .map(|v| Ok(c.core.import(&c.sympify_expr(v)?)?))
            .collect::<Result<Vec<_>>>()?;
        let (left, right) = (c.basic(&left)?, c.basic(&right)?);
        let key = c.core.tuple(&[left.clone(), right.clone()])?;
        let value = c
            .core
            .tuple(&[c.core.tuple(&signature)?, c.core.tuple(&expressions)?])?;
        ordered.push((Value::Expr(key), Value::Expr(value)));
        relations.push(((left, right), (signature, expressions)));
    }
    let (node, _) = dg.coord_system(&name_node, &patch, Some(symbols), None, relations)?;
    let dict = Value::Shared(
        instance::new_basic(&model::DICT, model::DICT.identity(), node.args()[3].clone()).object(),
    );
    attr::set(c, &dict, "_items", Value::Dict(ordered))?;
    let owner = model::make(
        c,
        Role::CoordSystem,
        a.value(0),
        vec![name, a.value(2), Value::Expr(node.args()[2].clone()), dict],
    )?;
    attr::set(
        c,
        &owner,
        "transforms",
        model::deprecated(c, true, model::TRANSFORMS)?,
    )?;
    let mut names = Vec::new();
    for symbol in node.args()[2].args() {
        let Node::Symbol(symbol) = symbol.node() else {
            unreachable!("canonical coordinate Symbol");
        };
        names.push(Value::str(symbol.name()));
    }
    attr::set(c, &owner, "_names", Value::List(names))?;
    let actual_patch = attr::get(c, &owner, "patch")?;
    let systems = attr::get(c, &actual_patch, "coord_systems")?;
    model::append(c, systems, owner.clone())?;
    let mut dummies = Vec::new();
    for symbol in node.args()[2].args() {
        let Node::Symbol(symbol) = symbol.node() else {
            unreachable!("canonical coordinate Symbol");
        };
        dummies.push(Value::Expr(c.core.dummy(Some(symbol.name()), &[], None)?));
    }
    attr::set(c, &owner, "_dummies", Value::List(dummies))?;
    attr::set(
        c,
        &owner,
        "_dummy",
        Value::Expr(c.core.dummy(None, &[], None)?),
    )?;
    Ok(owner)
}

crate::register_ops! {
    COORDSYSTEM_DUNDER_NEW,
}

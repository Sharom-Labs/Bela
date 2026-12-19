//! Arch reaction/internal-force solves on the existing owned continuum state.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Expr;
use bela_physics::continuum::arch::ArchPoint;
use bela_physics::continuum::arch::ArchReactions;
use bela_physics::continuum::arch::ArchState;
const HOME: &str = "sympy.physics.continuum_mechanics.arch";
/// Read one support's two scalar coordinates through ordinary indexing.
fn pair(c: &Ctx<'_>, value: Value) -> Result<(Expr, Expr)> {
    Ok((
        c.sympify_expr(&slot::get_item(c, &value, &Value::int(0))?)?,
        c.sympify_expr(&slot::get_item(c, &value, &Value::int(1))?)?,
    ))
}
/// Read the current discontinuities and corresponding load/moment mappings.
fn points(c: &Ctx<'_>, this: &Value, axis: &str) -> Result<Vec<ArchPoint>> {
    let loads = attr::get(c, this, &format!("_load_{axis}"))?;
    let moments = attr::get(c, this, &format!("_moment_{axis}"))?;
    let points = attr::get(c, this, &format!("_points_disc_{axis}"))?;
    let it = iter::of(c, &points)?;
    let mut result = vec![];
    while let Some(point) = c.host.next_item(&it)? {
        result.push(ArchPoint {
            at: c.sympify_expr(&point)?,
            load: c.sympify_expr(&slot::get_item(c, &loads, &point)?)?,
            moment: c.sympify_expr(&slot::get_item(c, &moments, &point)?)?,
        });
    }
    Ok(result)
}
/// The live source Symbol constructor, with a native canonical default.
fn symbol(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let symbol = base::global_value(c, HOME, "Symbol", Value::Builtin("_arch_solve_symbol59"))?;
    if matches!(symbol, Value::Builtin("_arch_solve_symbol59")) {
        Ok(Value::Expr(c.core.symbol(name)))
    } else {
        base::construct(c, &symbol, vec![Value::str(name)], vec![])
    }
}
fn solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let supports = attr::get(c, &this, "_supports")?;
    let member = attr::get(c, &this, "_member")?;
    let state = ArchState {
        left: pair(c, attr::get(c, &this, "_left_support")?)?,
        right: pair(c, attr::get(c, &this, "_right_support")?)?,
        crown: (
            c.sympify_expr(&attr::get(c, &this, "_crown_x")?)?,
            c.sympify_expr(&attr::get(c, &this, "_crown_y")?)?,
        ),
        points_x: points(c, &this, "x")?,
        points_y: points(c, &this, "y")?,
        left_roller: c
            .host
            .format_object(&slot::get_item(c, &supports, &Value::str("left"))?)?
            == "roller",
        right_roller: c
            .host
            .format_object(&slot::get_item(c, &supports, &Value::str("right"))?)?
            == "roller",
        member: if c.host.truthy(&member)? {
            Some(c.sympify_expr(&slot::get_item(c, &member, &Value::int(2))?)?)
        } else {
            None
        },
    };
    let solved = c.core.arch_solve(&state)?;
    for (name, value) in [
        "_moment_x_func",
        "_moment_y_func",
        "_load_x_func",
        "_load_y_func",
    ]
    .into_iter()
    .zip(solved.funcs.iter())
    {
        attr::set(c, &this, name, Value::Expr(value.clone()))?;
    }
    let Some(reactions) = solved.reactions else {
        let message = "member must be added if any of the supports is roller";
        let print = base::global_value(c, HOME, "print", Value::Builtin("print"))?;
        if matches!(print, Value::Builtin("print")) {
            c.host.print_line(message)?;
        } else {
            base::construct(c, &print, vec![Value::str(message)], vec![])?;
        }
        return Ok(Value::None);
    };
    let solution = match reactions? {
        ArchReactions::Dict(entries) => c.host.dictionary(
            entries
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        )?,
        ArchReactions::List => Value::List(vec![]),
        ArchReactions::Tuple => Value::Tuple(vec![]),
    };
    let stored = attr::get(c, &this, "_reaction_force")?;
    let it = iter::of(c, &stored)?;
    let mut keys = vec![];
    while let Some(key) = c.host.next_item(&it)? {
        keys.push(key);
    }
    for key in keys {
        let value = slot::get_item(c, &solution, &key)?;
        slot::set_item(c, &stored, key, value)?;
    }
    let rax = c.sympify_expr(&slot::get_item(c, &solution, &symbol(c, "R_A_x")?)?)?;
    let ray = c.sympify_expr(&slot::get_item(c, &solution, &symbol(c, "R_A_y")?)?)?;
    let shape = c.sympify_expr(&attr::get(c, &this, "_shape_eqn")?)?;
    let forces = c
        .core
        .arch_forces(&solved.funcs, &shape, &state.left, &rax, &ray)?;
    for (name, value) in [
        ("_bending_moment", forces.bending_moment),
        ("_axial_force", forces.axial_force),
        ("_shear_force", forces.shear_force),
    ] {
        attr::set(c, &this, name, Value::Expr(value))?;
    }
    Ok(Value::None)
}
pub static SOLVE: Op = Op::method(
    "Arch.solve",
    "sympy.physics.continuum_mechanics.arch.Arch.solve",
    "Arch",
    &[pos("self", Ty::Any)],
    Ty::Any,
    solve,
)
.borrow_objects();
crate::register_ops! {SOLVE}

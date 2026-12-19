//! Spectral density composition, with unit eigenvectors for true projectors.
use crate::object::{attr, base, iter, list, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::quantum::QRole;
const HOME: &str = "sympy.physics.quantum.qubit";
fn invoke(c: &Ctx<'_>, op: &'static Op, values: Vec<Value>) -> Result<Value> {
    op.run(
        c,
        &crate::bind::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}
fn matrix_to_density(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Import/capture Density precedes the eigenvector callback.
    let density = base::global_value(
        c,
        "sympy.physics.quantum.density",
        "Density",
        Value::Builtin("_density_ctor94"),
    )?;
    let matrix = a.value(0);
    let eigen = if !c.host.exports_containers() && c.host.matrix(&matrix).is_ok() {
        invoke(
            c,
            crate::find("MatrixBase.eigenvects").expect("registered N17 operation"),
            vec![matrix],
        )?
    } else {
        attr::call(c, &matrix, "eigenvects", vec![])?
    };
    let args = list::new(vec![]);
    let iterator = iter::of(c, &eigen)?;
    while let Some(item) = c.host.next_object(&iterator)? {
        let vectors = slot::get_item(c, &item, &Value::int(2))?;
        let vectors = iter::of(c, &vectors)?;
        let mut basis = Vec::new();
        while let Some(vector) = c.host.next_object(&vectors)? {
            let eigenvalue = slot::get_item(c, &item, &Value::int(0))?;
            if !c.truthy(&c.host.rich_compare("!=", &eigenvalue, &Value::int(0))?)? {
                continue;
            }
            let convert = base::global_value(
                c,
                HOME,
                "matrix_to_qubit",
                Value::Builtin("_density_qubit94"),
            )?;
            let constructor =
                base::global_value(c, HOME, "Matrix", Value::Builtin("_density_matrix94"))?;
            let matrix = if matches!(constructor, Value::Builtin("_density_matrix94")) {
                Value::Expr(bela_core::matrix_node::from_matrix(
                    c.core,
                    &c.host.matrix(&vector)?,
                ))
            } else {
                base::construct(c, &constructor, vec![Value::List(vec![vector])], vec![])?
            };
            // A degenerate eigenspace may have a nonorthogonal nullspace
            // basis. Orthonormalize the prefix, retaining source callback order
            // while constructing each physically meaningful projector.
            basis.push(matrix);
            let units = invoke(
                c,
                crate::find("GramSchmidt").expect("registered N17 operation"),
                vec![Value::List(basis.clone()), Value::Bool(true)],
            )?;
            let unit = slot::get_item(c, &units, &Value::int(-1))?;
            let qubit = if matches!(convert, Value::Builtin("_density_qubit94")) {
                Value::Expr(
                    c.core
                        .matrix_to_qubit(&bela_core::matrix_node::from_matrix(
                            c.core,
                            &c.host.matrix(&unit)?,
                        ))?,
                )
            } else {
                base::construct(c, &convert, vec![unit], vec![])?
            };
            let value = slot::get_item(c, &item, &Value::int(0))?;
            list::append(&args, Value::List(vec![qubit, value]))?;
        }
    }
    let len = base::global_value(c, HOME, "len", Value::Builtin("_density_len94"))?;
    let empty = if matches!(len, Value::Builtin("_density_len94")) {
        list::items(&args)?.is_empty()
    } else {
        let size = base::construct(c, &len, vec![Value::Shared(args.object())], vec![])?;
        c.truthy(&c.host.rich_compare("==", &size, &Value::int(0))?)?
    };
    if empty {
        let registry = base::global_value(c, HOME, "S", Value::Builtin("_density_S94"))?;
        return if matches!(registry, Value::Builtin("_density_S94")) {
            Ok(Value::Expr(c.core.zero()))
        } else {
            attr::get(c, &registry, "Zero")
        };
    }
    let args = list::items(&args)?;
    if !matches!(density, Value::Builtin("_density_ctor94")) {
        return base::construct(c, &density, args, vec![]);
    }
    let pairs = args
        .iter()
        .map(|pair| {
            let qubit = slot::get_item(c, pair, &Value::int(0))?;
            let weight = slot::get_item(c, pair, &Value::int(1))?;
            Ok(c.core
                .tuple(&[c.sympify_expr(&qubit)?, c.sympify_expr(&weight)?])?)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.q_role_new(QRole::Density, pairs)?))
}
pub static MATRIX_TO_DENSITY: Op = Op::function(
    "matrix_to_density",
    "sympy.physics.quantum.qubit.matrix_to_density",
    &[pos("mat", Ty::Any)],
    Ty::Any,
    matrix_to_density,
)
.borrow_objects();
crate::register_ops! { MATRIX_TO_DENSITY }

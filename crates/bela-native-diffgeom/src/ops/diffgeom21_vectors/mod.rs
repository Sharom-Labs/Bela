//! Basis-vector substitution, preserving live source method and Matrix lookups.
use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, Result, Value};
use bela_core::Error;
use bela_matrix::RootContext;
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_vector::prelude::*;

pub static VECTORS_IN_BASIS: Op = Op::function(
    "vectors_in_basis",
    "sympy.diffgeom.diffgeom.vectors_in_basis",
    &[pos("expr", Ty::Any), pos("to_sys", Ty::Any)],
    Ty::Any,
    vectors_in_basis,
)
.borrow_objects();

fn vectors_in_basis(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expression = a.value(0);
    if !c.host.exports_containers()
        && c.host.basic_expr(&expression)?.is_none()
        && crate::object::instance::basic(&expression).is_none()
    {
        // Source does not sympify expr before asking for its atoms method.
        let _ = attr::get(c, &expression, "atoms")?;
    }
    let atoms = if c.host.exports_containers() {
        Some(attr::get(c, &expression, "atoms")?)
    } else {
        None
    };
    let field_type = model::resolve(c, "BaseVectorField")?;
    let found = if let Some(atoms) = atoms {
        c.host.call_object(&atoms, vec![field_type])?
    } else {
        c.host.call_operation(
            c,
            &super::basic::ATOMS,
            vec![expression.clone(), field_type],
        )?
    };
    let vectors = iter::items(c, &found)?;
    let mut substitutions = Vec::new();
    for original in vectors {
        c.host.check_runtime_signals()?;
        let vector = if let Value::Expr(node) = &original {
            model::value(node)?.unwrap_or_else(|| original.clone())
        } else {
            original.clone()
        };
        let system = attr::get(c, &vector, "_coord_sys")?;
        // Python resolves cs.jacobian before evaluating cs.coord_functions().
        let jacobian_method = attr::get(c, &system, "jacobian")?;
        let functions = attr::call(c, &system, "coord_functions", vec![])?;
        let jacobian = c
            .host
            .call_object(&jacobian_method, vec![a.value(1), functions])?;
        let transpose = if c.host.exports_containers() {
            attr::get(c, &jacobian, "T")?
        } else {
            let matrix = model::matrix_input(c, &jacobian)?;
            Value::Expr(c.core.matrix_arg(&matrix.transpose()))
        };
        let constructor = if c.host.exports_containers() {
            Some(c.host.module_value(model::MODULE, "Matrix", Value::None)?)
        } else {
            None
        };
        let basis = attr::call(c, &a.value(1), "base_vectors", vec![])?;
        let matrix = if let Some(constructor) = constructor {
            c.host.call_object(&constructor, vec![basis])?
        } else {
            crate::owner::native_construct(
                "matrix.result",
                crate::owner::snapshot("matrix.storage-read", model::matrix_input(c, &basis)?),
                &[Value::str("MutableDense")],
            )
        };
        let product = if c.host.exports_containers() {
            crate::raw_ops::binary(c, Arith::Mul, &transpose, &matrix)?
        } else {
            let left = model::matrix_input(c, &transpose)?;
            let right = model::matrix_input(c, &matrix)?;
            if left.cols != right.rows {
                return Err(crate::error::transport(
                    bela_core::matrix_data::MatrixError::Shape(format!(
                        "Matrix size mismatch: ({}, {}) * ({}, {}).",
                        left.rows, left.cols, right.rows, right.cols
                    )),
                ));
            }
            crate::owner::native_construct(
                "matrix.result",
                crate::owner::snapshot(
                    "matrix.storage-read",
                    c.core.matrix_multiply(&left, &right, None),
                ),
                &[Value::str("ImmutableDense")],
            )
        };
        let index = attr::get(c, &vector, "_index")?;
        let new = if c.host.exports_containers() {
            slot::get_item(c, &product, &index)?
        } else {
            let matrix = model::matrix_input(c, &product)?;
            let mut index = c.host.index_integer(&index)?;
            let len = bela_core::Integer::from(matrix.data.len() as i64);
            if index.is_negative() {
                index = index.add(&len);
            }
            let index = index
                .to_i64()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|&i| i < matrix.data.len())
                .ok_or_else(|| Error::Index("index out of range".into()))?;
            Value::Expr(matrix.data[index].clone())
        };
        substitutions.push(Value::Tuple(vec![original, new]));
    }
    if c.host.exports_containers() {
        attr::call(c, &expression, "subs", vec![Value::List(substitutions)])
    } else {
        c.host.call_operation(
            c,
            &super::basic::SUBS,
            vec![expression, Value::List(substitutions)],
        )
    }
}
crate::register_ops! { VECTORS_IN_BASIS }

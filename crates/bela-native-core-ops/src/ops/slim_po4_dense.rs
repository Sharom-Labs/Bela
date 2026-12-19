//! In-place dense row reduction and LU through the polys kernels. Source
//! domain inference, iteration, and final slice assignment stay in this owner.
use crate::object::{attr, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::polys::domainmatrix::dm_err;
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::dense;

pub static IRREF: Op = Op::function(
    "ddm_irref",
    "sympy.polys.matrices.dense.ddm_irref",
    &[
        pos("a", Ty::Any),
        opt("_partial_pivot", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    irref,
)
.borrow_objects();
pub static ILU: Op = Op::function(
    "ddm_ilu",
    "sympy.polys.matrices.dense.ddm_ilu",
    &[pos("a", Ty::Any)],
    Ty::Any,
    ilu,
)
.borrow_objects();

pub fn infer(c: &Ctx<'_>, matrices: &[Value]) -> Result<Dom> {
    for matrix in matrices {
        if let Ok(domain) = attr::get(c, matrix, "domain") {
            return c
                .domain(&domain)?
                .ok_or_else(|| Error::Type("expected a domain".into()).into());
        }
    }
    let mut domain: Option<Dom> = None;
    for matrix in matrices {
        let rows = iter::of(c, matrix)?;
        while let Some(row) = c.host.next_object(&rows)? {
            let elements = iter::of(c, &row)?;
            while let Some(element) = c.host.next_object(&elements)? {
                let parent = crate::elements::element_of(c, &element)
                    .ok()
                    .flatten()
                    .map(|(domain, _)| domain)
                    .unwrap_or(Dom::ZZ);
                domain = Some(match domain {
                    None => parent,
                    Some(previous) => previous
                        .unify(&parent, None)
                        .map_err(crate::ops::polys::domains::perr)?,
                });
            }
        }
    }
    Ok(domain.unwrap_or(Dom::ZZ))
}
pub fn read(c: &Ctx<'_>, matrix: &Value, domain: &Dom) -> Result<Vec<Vec<Coef>>> {
    let mut result = Vec::new();
    let rows = iter::of(c, matrix)?;
    while let Some(row) = c.host.next_object(&rows)? {
        let mut values = Vec::new();
        let elements = iter::of(c, &row)?;
        while let Some(element) = c.host.next_object(&elements)? {
            let value = crate::elements::from_value(c, &element, domain)?.ok_or_else(|| {
                crate::elements::coercion_failed(format!(
                    "{} is not an element of {}",
                    c.host.to_str(&element).unwrap_or_else(|_| "?".into()),
                    domain.name()
                ))
            })?;
            values.push(value);
        }
        result.push(values);
    }
    Ok(result)
}
pub fn write(c: &Ctx<'_>, matrix: &Value, rows: &[Vec<Coef>], domain: &Dom) -> Result<()> {
    if !super::slim_po4_source_types::builtin(c, matrix, "list")? {
        return Err(super::slim_po4_source_types::cast_error(c, matrix, "list"));
    }
    let rows = Value::List(
        rows.iter()
            .map(|row| {
                Value::List(
                    row.iter()
                        .map(|value| Value::element(domain, value.clone()))
                        .collect(),
                )
            })
            .collect(),
    );
    let list_class = super::slim_po4_source_types::view_class(c, "list")?;
    let rows = super::slim_po4_source_types::construct(c, &list_class, vec![rows], vec![])?;
    let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::None,
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    if c.host.exports_containers() {
        attr::call(c, matrix, "__setitem__", vec![slice, rows])?;
    } else {
        let target = crate::object::instance::base(matrix)?.unwrap_or_else(|| matrix.clone());
        // Immutable wire lists are transient inputs; existing mutable C handles
        // are adopted by identity, so their aliases observe this publication.
        let target = crate::object::copy::adopt_snapshot(c, target)?;
        let state = crate::object::list::of(&target)
            .ok_or_else(|| Error::Type("expected native list".into()))?;
        let rows = iter::items(c, &rows)?;
        crate::object::list::clear(&state)?;
        for row in rows {
            crate::object::list::append(&state, row)?;
        }
    }
    Ok(())
}
fn irref(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let partial = super::slim_po4_source_types::boolean(c, &a.value(1), "_partial_pivot")?;
    let matrix = a.value(0);
    let domain = infer(c, &[matrix.clone()])?;
    let mut rows = read(c, &matrix, &domain)?;
    let pivots = dense::irref(&mut rows, &domain, partial).map_err(dm_err)?;
    write(c, &matrix, &rows, &domain)?;
    Ok(Value::List(
        pivots
            .into_iter()
            .map(|n| Value::int_u64(n as u64))
            .collect(),
    ))
}
fn ilu(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = a.value(0);
    let domain = infer(c, &[matrix.clone()])?;
    let mut rows = read(c, &matrix, &domain)?;
    let swaps = dense::ilu(&mut rows, &domain).map_err(dm_err)?;
    write(c, &matrix, &rows, &domain)?;
    Ok(Value::List(
        swaps
            .into_iter()
            .map(|(i, j)| Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]))
            .collect(),
    ))
}

/// Stable runtime builtin handles, projected once by the language adapter.
/// The multiplication/iteration algorithm itself remains in this owner.
pub static MATMUL_BUILTINS: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.po4.matmul_builtins",
    native: |c, _, _| {
        Ok(if c.host.exports_containers() {
            crate::payload::Attempt::Declined
        } else {
            crate::payload::Attempt::Handled(Value::None)
        })
    },
};

fn imatmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = a.value(0);
    let left = a.value(1);
    let right = a.value(2);
    let handles = c.host.capability(
        c.core,
        &Value::None,
        crate::payload::CapabilityRequest {
            spec: &MATMUL_BUILTINS,
            arguments: &[],
        },
    )?;
    if let crate::payload::Attempt::Handled(Value::Tuple(ops)) = handles {
        use super::slim_po4_source_types::construct;
        let tuple = construct(c, &ops[4], vec![right], vec![])?;
        let zip = construct(c, &ops[0], iter::items(c, &tuple)?, vec![])?;
        let columns = iter::items(c, &zip)?;
        let rows = construct(c, &ops[0], vec![left, matrix], vec![])?;
        let rows = iter::of(c, &rows)?;
        while let Some(pair) = c.host.next_object(&rows)? {
            let bi = attr::call(c, &pair, "__getitem__", vec![Value::int_u64(0)])?;
            let ai = attr::call(c, &pair, "__getitem__", vec![Value::int_u64(1)])?;
            for (j, column) in columns.iter().enumerate() {
                // Keep products lazy: map creates iterators before ai[j],
                // whereas multiplication occurs only inside builtin sum.
                let products = construct(
                    c,
                    &ops[1],
                    vec![ops[3].clone(), bi.clone(), column.clone()],
                    vec![],
                )?;
                let index = Value::int_u64(j as u64);
                let initial = attr::call(c, &ai, "__getitem__", vec![index.clone()])?;
                let value = construct(c, &ops[2], vec![products, initial], vec![])?;
                crate::object::slot::set_item(c, &ai, index, value)?;
            }
        }
    } else {
        // Closed coefficient families use the existing polys kernel.
        let domain = infer(c, &[matrix.clone(), left.clone(), right.clone()])?;
        let mut rows = read(c, &matrix, &domain)?;
        dense::imatmul(
            &mut rows,
            &read(c, &left, &domain)?,
            &read(c, &right, &domain)?,
            &domain,
        );
        for (target, row) in iter::items(c, &matrix)?.iter().zip(&rows) {
            for (j, value) in row.iter().enumerate() {
                crate::object::slot::set_item(
                    c,
                    target,
                    Value::int_u64(j as u64),
                    Value::element(&domain, value.clone()),
                )?;
            }
        }
    }
    Ok(Value::None)
}

fn ilu_solve(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = a.value(0);
    let lower = a.value(1);
    let upper = a.value(2);
    let rhs = a.value(4);
    let domain = infer(c, &[lower.clone(), upper.clone(), rhs.clone()])?;
    let rows = iter::of(c, &matrix)?;
    let columns = match c.host.next_object(&rows)? {
        Some(row) => crate::object::slot::len(c, &row)?,
        None => 0,
    };
    let swaps = iter::items(c, &a.value(3))?
        .iter()
        .map(|pair| super::slim_po4_source_types::shape(c, pair))
        .collect::<Result<Vec<_>>>()?;
    let result = dense::ilu_solve(
        &read(c, &lower, &domain)?,
        &read(c, &upper, &domain)?,
        &swaps,
        &read(c, &rhs, &domain)?,
        columns,
        &domain,
    )
    .map_err(dm_err)?;
    if !result.is_empty() {
        write(c, &matrix, &result, &domain)?;
    }
    Ok(Value::None)
}

pub static IMATMUL: Op = Op::function(
    "ddm_imatmul",
    "sympy.polys.matrices.dense.ddm_imatmul",
    &[pos("a", Ty::Any), pos("b", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    imatmul,
)
.borrow_objects();
pub static ILU_SOLVE: Op = Op::function(
    "ddm_ilu_solve",
    "sympy.polys.matrices.dense.ddm_ilu_solve",
    &[
        pos("x", Ty::Any),
        pos("L", Ty::Any),
        pos("U", Ty::Any),
        pos("swaps", Ty::Any),
        pos("b", Ty::Any),
    ],
    Ty::Any,
    ilu_solve,
)
.borrow_objects();

crate::register_ops! { IRREF, ILU, IMATMUL, ILU_SOLVE, }

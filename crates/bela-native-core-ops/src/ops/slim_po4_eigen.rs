//! DomainMatrix eigenvector publication, shared by both native adapters.
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos, varkw};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
use bela_polytools::eigen::{AlgebraicEigen, RationalEigen};
use bela_polytools::prelude::*;

pub static TO_SYMPY: Op = Op::function(
    "dom_eigenvects_to_sympy",
    "sympy_bela.polys.matrices.eigen.dom_eigenvects_to_sympy",
    &[
        pos("rational_eigenvects", Ty::Any),
        pos("algebraic_eigenvects", Ty::Any),
        pos("Matrix", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    to_sympy,
)
.borrow_objects();

use super::slim_po4_matrix_input::{dimension as multiplicity, domain, domain_matrix as matrix};

fn to_sympy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !a.varkw.is_empty() {
        return Err(crate::NativeError::raised(
            c,
            "builtins",
            "NotImplementedError",
            vec![Value::str("dom_eigenvects_to_sympy with options for roots")],
        ));
    }
    let mut rational = Vec::new();
    let input = iter::of(c, &a.value(0))?;
    while let Some(t) = c.host.next_object(&input)? {
        let field = domain(c, &slot::get_item(c, &t, &Value::int(0))?)?;
        rational.push(RationalEigen {
            value: crate::elements::convert(c, &slot::get_item(c, &t, &Value::int(1))?, &field)?,
            mult: multiplicity(c, &slot::get_item(c, &t, &Value::int(2))?)?,
            basis: matrix(c, &slot::get_item(c, &t, &Value::int(3))?)?,
            field,
        });
    }
    let mut algebraic = Vec::new();
    let input = iter::of(c, &a.value(1))?;
    while let Some(t) = c.host.next_object(&input)? {
        let Dom::FinExt(field) = domain(c, &slot::get_item(c, &t, &Value::int(0))?)? else {
            return Err(Error::Type("expected a finite extension".into()).into());
        };
        let polynomial = slot::get_item(c, &t, &Value::int(1))?;
        let minpoly = if c.host.exports_containers() {
            let representation = attr::get(c, &polynomial, "_rep")?;
            std::sync::Arc::unwrap_or_clone(super::slim_po4_poly_input::snapshot(
                c,
                &representation,
            )?)
        } else {
            c.poly_of(&polynomial)?
                .ok_or_else(|| Error::Type("expected Poly".into()))?
                .0
        };
        algebraic.push(AlgebraicEigen {
            field,
            minpoly,
            mult: multiplicity(c, &slot::get_item(c, &t, &Value::int(2))?)?,
            basis: matrix(c, &slot::get_item(c, &t, &Value::int(3))?)?,
        });
    }
    let result = c.detached(|| c.core.dom_eigenvects_to_sympy(&rational, &algebraic))?;
    let constructor = a.value(2);
    let mut out = Vec::new();
    for (value, mult, vectors) in result {
        let mut published = Vec::new();
        for vector in vectors {
            let column = Value::List(vector.into_iter().map(Value::Expr).collect());
            published.push(super::slim_po4_source_types::construct(
                c,
                &constructor,
                vec![column],
                vec![],
            )?);
        }
        out.push(Value::Tuple(vec![
            Value::Expr(value),
            Value::int_u64(mult as u64),
            Value::List(published),
        ]));
    }
    Ok(Value::List(out))
}

crate::register_ops! { TO_SYMPY, }

#![allow(clippy::unnecessary_wraps)]
//! Shared-table operations of `sympy.liealgebras.weyl_group` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use matrix_owner::MatrixClass;
use std::sync::Arc;
use bela_core::{Error, Integer};
use bela_liealgebras as lie;
use bela_liealgebras::CartanType;
use bela_liealgebras::Series;
use bela_liealgebras::weyl_matrix;

/// `matrix_form(self, weylelt)`
pub static WEYLGROUP_MATRIX_FORM: Op = Op::method(
    "WeylGroup.matrix_form",
    "sympy.liealgebras.weyl_group.WeylGroup.matrix_form",
    "WeylGroup",
    &[pos("self", Ty::Any), pos("weylelt", Ty::Any)],
    Ty::Any,
    weylgroup_matrix_form,
)
.borrow_objects();

fn weylgroup_matrix_form(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // list(weylelt) is consumed before rank or series is read.
    let iterator = c.host.iterator(&a.value(1))?;
    let mut letters = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        letters.push(value);
    }
    let child = attr::get(c, &a.value(0), "cartan_type")?;
    let rank = attr::call(c, &child, "rank", vec![])?;
    // Every source condition performs its own live Cartan-child lookup.
    let mut selected = None;
    for name in ["A", "D", "G", "F", "E", "B"] {
        let child = attr::get(c, &a.value(0), "cartan_type")?;
        let current = attr::get(c, &child, "series")?;
        if c.host.eq(&current, &Value::str(name))?
            || (name == "B" && c.host.eq(&current, &Value::str("C"))?)
        {
            selected = Series::from_letter(name);
            break;
        }
    }
    let Some(series) = selected else {
        return Ok(Value::None);
    };
    let n = if matches!(series, Series::E | Series::F | Series::G) {
        0 // These source branches do not use the rank value.
    } else {
        c.index(&rank, "rank")?
    };
    if (series == Series::A && n < -1)
        || (n < 0 && matches!(series, Series::B | Series::C | Series::D))
    {
        return Err(Error::InvalidArgument(
            "Cannot create a matrix with a negative dimension".into(),
        )
        .into());
    }
    // Do not revalidate a mutated child through the Cartan constructor.
    let ct = CartanType { series, n };
    let mut reflections = Vec::new();
    for value in letters.iter().skip(1).step_by(3) {
        let integer = c.host.int(value)?;
        let small = integer.to_i64().filter(|index| *index >= i64::MIN + 3);
        let index = if let Some(index) = small {
            index
        } else if matches!(series, Series::F | Series::G)
            || (series == Series::D && integer > Integer::from(0))
        {
            9 // The source's final branch ignores the actual large index.
        } else {
            let offset = match series {
                Series::A | Series::D => 1,
                Series::B | Series::C => 2,
                Series::E => 3,
                _ => unreachable!(),
            };
            let mut index = integer.sub(&Integer::from(offset));
            if index < Integer::from(0) {
                let dimension = match series {
                    Series::A => n + 1,
                    Series::E => 8,
                    _ => n,
                };
                index = index.add(&Integer::from(dimension));
            }
            return Err(Error::Index(format!("Index out of range: a[{index}]")).into());
        };
        // Preserve the index error before converting the next reflection.
        weyl_matrix::matrix_form(&ct, &[index]).map_err(lie_error)?;
        reflections.push(index);
    }
    let form = weyl_matrix::matrix_form(&ct, &reflections).map_err(lie_error)?;
    let entries = form
        .data
        .into_iter()
        .map(|q| {
            let (p, q) = q.into_raw();
            c.core.rational(Integer::from(p), Integer::from(q))
        })
        .collect::<bela_core::Result<Vec<_>>>()?;
    Ok(matrix_owner::values::from_arc(Arc::new((
        bela_core::matrix_data::Matrix::new(form.n, form.n, entries),
        MatrixClass::MutableDense,
    ))))
}

fn lie_error(error: lie::Error) -> crate::NativeError {
    match error {
        lie::Error::Value(message) => Error::InvalidArgument(message),
        lie::Error::Index(message) => Error::Index(message),
    }
    .into()
}

crate::register_ops! {
    WEYLGROUP_MATRIX_FORM,
}

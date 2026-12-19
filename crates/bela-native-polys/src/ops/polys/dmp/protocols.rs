//! Term projection and equality policies over owned DMP values.
use super::super::dense::basic;
use super::{apply, polynomial};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Op, Value};

macro_rules! terms {
    ($id:ident, $name:literal, $projection:expr) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), opt("order", Ty::Any, Lit::None)],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                let result = apply(
                    ctx,
                    &basic::DMP_LIST_TERMS,
                    vec![
                        f.representation(),
                        Value::int_u64(f.lev as u64),
                        Value::Domain(f.dom.clone()),
                        a.value(1),
                    ],
                )?;
                let Some(projection) = $projection else {
                    return Ok(result);
                };
                let Value::List(terms) = result else {
                    unreachable!("dense terms return a list")
                };
                Ok(Value::List(
                    terms
                        .into_iter()
                        .map(|term| {
                            let Value::Tuple(mut pair) = term else {
                                unreachable!("a dense term is a pair")
                            };
                            pair.remove(projection)
                        })
                        .collect(),
                ))
            },
        );
    };
}
terms!(TERMS, "terms", None::<usize>);
terms!(MONOMS, "monoms", Some(0));
terms!(COEFFS, "coeffs", Some(1));

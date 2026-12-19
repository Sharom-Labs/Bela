//! CB1 integer-partition construction and conjugation for the Python view.
use crate::{Result, Value};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::combinatorics::support::{self as s, cerr};
use super::slim_cb1_support as t;
use bela_combinatorics::partitions as pt;
use bela_core::Error;

pub static PARTITIONS: Op = Op::function(
    "comb_partitions", "sympy_bela.ext._slim_cb1.comb_partitions",
    &[pos("op", Ty::Str), pos("a", Ty::Any), opt("b", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "op")?;
        let input = a.value(1);
        match name.as_str() {
            "integer_partition" => {
                let spec = s::items(c, &input)?;
                if spec.len() != 2 { return Err(s::type_error("expected a pair")); }
                let pairs = if matches!(spec[0], Value::None) { None } else {
                    Some(s::items(c, &spec[0])?.iter().map(|p| {
                        let p = s::items(c, p)?;
                        if p.len() != 2 { return Err(s::type_error("expected a pair")); }
                        Ok((t::i64_(c, &p[0])?, t::i64_(c, &p[1])?))
                    }).collect::<Result<Vec<_>>>()?)
                };
                let parts = if matches!(spec[1], Value::None) { Vec::new() } else {
                    s::items(c, &spec[1])?.iter().map(|v| t::i64_(c, v)).collect::<Result<Vec<_>>>()?
                };
                let integer = a.value(2);
                let integer = if matches!(integer, Value::None) { None } else { Some(t::bigint(c, &integer)?) };
                let (n, p) = pt::integer_partition(pairs, parts, integer).map_err(cerr)?;
                Ok(Value::Tuple(vec![s::big(n), Value::List(p.into_iter().map(Value::int).collect())]))
            }
            "conjugate" => {
                let parts = s::items(c, &input)?.iter().map(|v| t::i64_(c, v)).collect::<Result<Vec<_>>>()?;
                Ok(Value::List(pt::conjugate(&parts).into_iter().map(Value::int).collect()))
            }
            _ => Err(Error::NotImplemented(format!("partitions.{name}")).into()),
        }
    },
);
crate::register_ops! { PARTITIONS, }

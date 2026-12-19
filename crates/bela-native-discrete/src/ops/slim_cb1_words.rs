//! CB1 free-word operations; the algorithms are in bela-combinatorics.
use crate::{Ctx, Result, Value};
use crate::op::{Op, Ty, pos, varargs};
use crate::ops::combinatorics::support::{self as s, cerr};
use super::slim_cb1_support::{self as t, out, outs, word};
use bela_core::Error;

fn run(c: &Ctx<'_>, name: &str, value: &Value, args: &[Value]) -> Result<Value> {
    let w = word(c, value)?;
    let a = |i| t::arg(args, i);
    let wa = |i| word(c, a(i)?);
    let int = |i| t::i64_(c, a(i)?);
    Ok(match name {
        "mul" => out(&w.mul(&wa(0)?)),
        "inverse" => out(&w.inverse()),
        "pow" => out(&w.pow(int(0)?)),
        "len" => s::int(w.len()),
        "letters" => Value::List(w.letters().into_iter().map(|n| Value::int(i64::from(n))).collect()),
        "getitem" => out(&w.letter_word(int(0)?).ok_or_else(|| Error::Index("tuple index out of range".into()))?),
        "lt" => Value::Bool(w.lt(&wa(0)?)),
        "exponent_sum" => Value::int(w.exponent_sum(&wa(0)?).map_err(cerr)?),
        "generator_count" => Value::int(w.generator_count(&wa(0)?).map_err(cerr)?),
        "contains_generators" => Value::List(w.contains_generators().into_iter().map(|n| Value::int(i64::from(n))).collect()),
        "subword" => out(&w.subword(int(0)?, int(1)?, t::bool_(c, a(2)?)?).map_err(cerr)?),
        "subword_index" => s::int(w.subword_index(&wa(0)?, int(1)?.max(0) as usize).ok_or_else(|| s::value_error("The given word is not a subword of self"))?),
        "is_dependent" => Value::Bool(w.is_dependent(&wa(0)?)),
        "index" => s::int(w.index_of(&wa(0)?).map_err(cerr)?),
        "eliminate_word" => {
            let by = if matches!(a(1)?, Value::None) { None } else { Some(word(c, a(1)?)?) };
            out(&w.eliminate_word(&wa(0)?, by.as_ref(), t::bool_(c, a(2)?)?, t::bool_(c, a(3)?)?).map_err(cerr)?)
        }
        "eliminate_words" => {
            let pairs = s::items(c, a(0)?)?.iter().map(|p| {
                let p = s::items(c, p)?;
                if p.len() != 2 { return Err(s::type_error("expected a pair")); }
                Ok((word(c, &p[0])?, if matches!(p[1], Value::None) { None } else { Some(word(c, &p[1])?) }))
            }).collect::<Result<Vec<_>>>()?;
            out(&w.eliminate_words(&pairs, t::bool_(c, a(1)?)?, t::bool_(c, a(2)?)?).map_err(cerr)?)
        }
        "sub_syllables" => out(&w.sub_syllables(int(0)?, int(1)?)),
        "substituted_word" => out(&w.substituted_word(int(0)?, int(1)?, &wa(2)?).map_err(cerr)?),
        "cyclic_subword" => out(&w.cyclic_subword(int(0)?, int(1)?).map_err(crate::rewriting::error)?),
        // SymPy enumerates letter positions: the identity has no such positions.
        "cyclic_conjugates" if w.is_identity() => outs(&[]),
        "cyclic_conjugates" => outs(&w.cyclic_conjugates()),
        "is_cyclic_conjugate" => Value::Bool(w.is_cyclic_conjugate(&wa(0)?)),
        "is_cyclically_reduced" => Value::Bool(w.is_cyclically_reduced()),
        "identity_cyclic_reduction" => out(&w.identity_cyclic_reduction()),
        "cyclic_reduction" => { let (r, g) = w.cyclic_reduction(); Value::Tuple(vec![out(&r), out(&g)]) },
        "power_of" => Value::Bool(w.power_of(&wa(0)?)),
        _ => return Err(Error::NotImplemented(format!("FreeGroupElement.{name}")).into()),
    })
}

pub static FG_WORD: Op = Op::function(
    "fg_word", "sympy_bela.ext._slim_cb1.fg_word",
    &[pos("op", Ty::Str), pos("w", Ty::Any), varargs("args", Ty::Any)], Ty::Any,
    |c, a| run(c, &c.string(&a.value(0), "op")?, &a.value(1), &a.varargs),
);
crate::register_ops! { FG_WORD, }

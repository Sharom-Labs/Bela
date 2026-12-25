//! `sympy.combinatorics.permutations.Permutation` methods and
//! `Cycle.list`/`Cycle.copy`.
//!
//! The algorithms are `bela_combinatorics::perm`; a kernel reads the
//! receiver's array form from its node, and a permutation result keeps the
//! receiver's class.

use num_bigint::BigInt;
use bela_combinatorics::perm::{self, cycle::Cycle, forms, rank, stats};
use bela_core::matrix_data::Matrix;
use bela_matrices::expressions::permutation as node;

use super::support::*;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;

macro_rules! method {
    ($id:ident, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::method(
            concat!("Permutation.", $name),
            concat!("sympy.combinatorics.permutations.Permutation.", $name),
            "Permutation",
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            $k,
        );
    };
}

macro_rules! classmethod {
    ($id:ident, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::method(
            concat!("Permutation.", $name),
            concat!("sympy.combinatorics.permutations.Permutation.", $name),
            "Permutation",
            &[$($p),*],
            Ty::Any,
            $k,
        )
        .classmethod();
    };
}

/// A method from the array form to a plain value.
macro_rules! query {
    ($id:ident, $name:literal, |$af:ident| $body:expr) => {
        method!($id, $name, [], |ctx, a| {
            let $af = recv(ctx, a)?;
            Ok($body)
        });
    };
}

/// A method from the array form to the next permutation or `None`.
macro_rules! successor {
    ($id:ident, $name:literal, $f:path) => {
        method!($id, $name, [], |ctx, a| {
            let af = recv(ctx, a)?;
            opt_perm_like(ctx, &a.value(0), $f(&af))
        });
    };
}

/// A method of two permutations to a plain value.
macro_rules! pair {
    ($id:ident, $name:literal, $other:literal, |$x:ident, $y:ident| $body:expr) => {
        method!($id, $name, [pos($other, Ty::Any)], |ctx, a| {
            let $x = recv(ctx, a)?;
            let $y = af(ctx, &a.value(1))?;
            Ok($body)
        });
    };
}

method!(COPY, "copy", [], |ctx, a| {
    let af = recv(ctx, a)?;
    perm_like(ctx, &a.value(0), &af)
});

method!(LIST, "list", [opt("size", Ty::Any, Lit::None)], |ctx, a| {
    let af = recv(ctx, a)?;
    let size = match a.value(1) {
        Value::None => None,
        v => Some(py_i64(ctx, &v)?),
    };
    if af.is_empty() && size.is_none() {
        return Ok(Value::List(vec![]));
    }
    Ok(ints(&forms::list(&af, size).map_err(cerr)?))
});

query!(SUPPORT, "support", |af| ints(&forms::support(&af)));

classmethod!(
    RMUL_WITH_AF,
    "rmul_with_af",
    [pos("cls", Ty::Any), varargs("args", Ty::Any)],
    |ctx, a| {
        let afs: Vec<Vec<usize>> = a
            .varargs
            .iter()
            .map(|p| af(ctx, p))
            .collect::<Result<_>>()?;
        if afs.is_empty() {
            return Err(value_error("String must not be empty"));
        }
        let refs: Vec<&[usize]> = afs.iter().map(Vec::as_slice).collect();
        let out = perm::try_rmuln(&refs).ok_or_else(index_error)?;
        perm_of_class(ctx, &a.value(0), &out)
    }
);

method!(MUL_INV, "mul_inv", [pos("other", Ty::Any)], |ctx, a| {
    let x = recv(ctx, a)?;
    let y = af(ctx, &a.value(1))?;
    let (x, y) = perm::same_degree(&x, &y);
    perm_like(ctx, &a.value(0), &perm::mul_inv(&x, &y))
});

pair!(COMMUTES_WITH, "commutes_with", "other", |x, y| {
    let (x, y) = perm::same_degree(&x, &y);
    Value::Bool(perm::commutes_with(&x, &y))
});

query!(TRANSPOSITIONS, "transpositions", |af| Value::List(
    stats::transpositions(&af)
        .into_iter()
        .map(|(i, j)| Value::Tuple(vec![int(i), int(j)]))
        .collect()
));

classmethod!(
    FROM_SEQUENCE,
    "from_sequence",
    [
        pos("self", Ty::Any),
        pos("i", Ty::Any),
        opt("key", Ty::Any, Lit::None)
    ],
    from_sequence
);

/// `~cls(sorted(range(len(i)), key=...))`: the sort is stable and uses
/// only `<`, as Python's.
fn from_sequence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let seq = match a.value(1) {
        Value::Str(s) => s
            .chars()
            .map(|c| Value::str(&c.to_string()))
            .collect::<Vec<_>>(),
        v => match ctx.host.iter_items(&v, true)? {
            Some(x) => x,
            None => items(ctx, &v)?,
        },
    };
    let key = a.value(2);
    let keys = if key.is_none() {
        seq
    } else {
        seq.into_iter()
            .map(|x| ctx.call_value(&key, vec![x]))
            .collect::<Result<Vec<_>>>()?
    };
    let less = |x: &Value, y: &Value| -> Result<bool> {
        match (x, y) {
            (Value::Int(p), Value::Int(q)) => Ok(p.to_big() < q.to_big()),
            (Value::Str(p), Value::Str(q)) => {
                Ok(p.chars().map(|c| c as u32).lt(q.chars().map(|c| c as u32)))
            }
            _ => ctx.host.compare("<", x, y),
        }
    };
    // Binary insertion: stable, comparisons by `<` only.
    let mut order: Vec<usize> = Vec::with_capacity(keys.len());
    for j in 0..keys.len() {
        let (mut lo, mut hi) = (0, order.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if less(&keys[j], &keys[order[mid]])? {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        order.insert(lo, j);
    }
    perm_of_class(ctx, &a.value(0), &perm::invert(&order))
}

method!(ATOMS, "atoms", [], |ctx, a| {
    let af = recv(ctx, a)?;
    Ok(Value::Set(af.iter().map(|&x| int(x)).collect()))
});

method!(APPLY, "apply", [pos("i", Ty::Any)], |ctx, a| {
    let p = a.value(0);
    recv(ctx, a)?;
    let i = ctx.strict_sympify(&a.value(1))?;
    let Some(p) = expr_of(&p) else {
        return Err(type_error("not a Permutation"));
    };
    Ok(Value::Expr(node::apply(p, &i)?))
});

method!(NEXT_LEX, "next_lex", [], |ctx, a| {
    let af = recv(ctx, a)?;
    if af.is_empty() {
        return Err(index_error());
    }
    opt_perm_like(ctx, &a.value(0), rank::next_lex(&af))
});

classmethod!(
    UNRANK_NONLEX,
    "unrank_nonlex",
    [pos("self", Ty::Any), pos("n", Ty::Any), pos("r", Ty::Any)],
    |ctx, a| {
        // `id_perm = list(range(n))`: a negative size is empty.
        let n = py_size(ctx, &a.value(1))?;
        let r = py_int(ctx, &a.value(2))?;
        perm_of_class(ctx, &a.value(0), &rank::unrank_nonlex(n, &r))
    }
);

method!(
    RANK_NONLEX,
    "rank_nonlex",
    [opt("inv_perm", Ty::Any, Lit::None)],
    |ctx, a| {
        let af = recv(ctx, a)?;
        let inv = match a.value(1) {
            Value::None => None,
            v => Some(usize_list(ctx, &v)?),
        };
        if inv.as_ref().is_some_and(|inv: &Vec<usize>| {
            inv.len() != af.len() || inv.iter().any(|&i| i >= af.len())
        }) {
            return Err(value_error("The permutations must be of equal size."));
        }
        Ok(big(rank::rank_nonlex(&af, inv.as_deref())))
    }
);

successor!(NEXT_NONLEX, "next_nonlex", rank::next_nonlex);
query!(RANK, "rank", |af| big(rank::rank_lex(&af)));
query!(PARITY, "parity", |af| int(perm::parity(&af)));
query!(ASCENTS, "ascents", |af| ints(&stats::ascents(&af)));
query!(DESCENTS, "descents", |af| ints(&stats::descents(&af)));
query!(MAX, "max", |af| int(stats::max(&af).map_err(cerr)?));
query!(MIN, "min", |af| int(stats::min(&af).map_err(cerr)?));
query!(INVERSIONS, "inversions", |af| int(rank::inversions(&af)));

method!(COMMUTATOR, "commutator", [pos("x", Ty::Any)], |ctx, a| {
    let x = recv(ctx, a)?;
    let y = af(ctx, &a.value(1))?;
    if x.len() != y.len() {
        return Err(value_error("The permutations must be of equal size."));
    }
    perm_like(ctx, &a.value(0), &perm::commutator(&x, &y))
});

query!(SIGNATURE, "signature", |af| Value::int(
    if perm::parity(&af) % 2 == 0 { 1 } else { -1 }
));

method!(ORDER, "order", [], |ctx, a| {
    let af = recv(ctx, a)?;
    if perm::is_identity(&af) {
        return Ok(Value::int(1));
    }
    Ok(integer(ctx, stats::order(&af)))
});

query!(LENGTH, "length", |af| int(forms::support(&af).len()));
query!(INDEX, "index", |af| int(stats::index(&af)));
query!(RUNS, "runs", |af| int_lists(&stats::runs(&af)));
query!(INVERSION_VECTOR, "inversion_vector", |af| ints(
    &rank::inversion_vector(&af)
));
query!(RANK_TROTTERJOHNSON, "rank_trotterjohnson", |af| big(
    rank::rank_trotterjohnson(&af)
));

classmethod!(
    UNRANK_TROTTERJOHNSON,
    "unrank_trotterjohnson",
    [
        pos("cls", Ty::Any),
        pos("size", Ty::Any),
        pos("rank", Ty::Any)
    ],
    |ctx, a| {
        // `perm = [0]*size`: a negative size is empty.
        let n = py_size(ctx, &a.value(1))?;
        let r = py_int(ctx, &a.value(2))?;
        let af = rank::unrank_trotterjohnson_checked(n, &r)
            .ok_or_else(|| bela_core::Error::Index("list index out of range".into()))?;
        perm_of_class(ctx, &a.value(0), &af)
    }
);

successor!(
    NEXT_TROTTERJOHNSON,
    "next_trotterjohnson",
    rank::next_trotterjohnson
);

/// `Matrix(rows)` of 0/1 entries (`Matrix([])` for the empty permutation).
fn bit_matrix(ctx: &Ctx<'_>, rows: Vec<Vec<u8>>) -> Value {
    let n = rows.len();
    let data = rows
        .into_iter()
        .flatten()
        .map(|b| ctx.core.integer(b as i64))
        .collect();
    crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot("matrix.storage-read", Matrix::new(n, n, data)),
        &[Value::str("MutableDense")],
    )
}

method!(
    GET_PRECEDENCE_MATRIX,
    "get_precedence_matrix",
    [],
    |ctx, a| {
        let af = recv(ctx, a)?;
        Ok(bit_matrix(ctx, stats::precedence_matrix(&af)))
    }
);

pair!(
    GET_PRECEDENCE_DISTANCE,
    "get_precedence_distance",
    "other",
    |x, y| Value::int(stats::precedence_distance(&x, &y).map_err(cerr)?)
);

method!(
    GET_ADJACENCY_MATRIX,
    "get_adjacency_matrix",
    [],
    |ctx, a| {
        let af = recv(ctx, a)?;
        Ok(bit_matrix(ctx, stats::adjacency_matrix(&af)))
    }
);

pair!(
    GET_ADJACENCY_DISTANCE,
    "get_adjacency_distance",
    "other",
    |x, y| Value::int(stats::adjacency_distance(&x, &y).map_err(cerr)?)
);

pair!(
    GET_POSITIONAL_DISTANCE,
    "get_positional_distance",
    "other",
    |x, y| int(stats::positional_distance(&x, &y).map_err(cerr)?)
);

classmethod!(
    JOSEPHUS,
    "josephus",
    [
        pos("cls", Ty::Any),
        pos("m", Ty::Any),
        pos("n", Ty::Any),
        opt("s", Ty::Any, Lit::Int(1))
    ],
    |ctx, a| {
        let m = py_i64(ctx, &a.value(1))?;
        let n = py_usize(ctx, &a.value(2))?;
        let s = py_i64(ctx, &a.value(3))?;
        let order: Vec<i64> = stats::josephus(m, n, s).iter().map(|&x| x as i64).collect();
        // `cls(perm)`: through the constructor's checks.
        let af = forms::from_array(&order, None).map_err(cerr)?;
        perm_of_class(ctx, &a.value(0), &af)
    }
);

classmethod!(
    FROM_INVERSION_VECTOR,
    "from_inversion_vector",
    [pos("cls", Ty::Any), pos("inversion", Ty::Any)],
    |ctx, a| {
        let inv = i64_list(ctx, &a.value(1))?;
        let af = rank::from_inversion_vector(&inv).map_err(cerr)?;
        perm_of_class(ctx, &a.value(0), &af)
    }
);

classmethod!(
    UNRANK_LEX,
    "unrank_lex",
    [
        pos("cls", Ty::Any),
        pos("size", Ty::Any),
        pos("rank", Ty::Any)
    ],
    |ctx, a| {
        let n = py_usize(ctx, &a.value(1))?;
        let r: BigInt = py_int(ctx, &a.value(2))?;
        perm_of_class(ctx, &a.value(0), &rank::unrank_lex(n, &r))
    }
);

method!(RESIZE, "resize", [pos("n", Ty::Any)], |ctx, a| {
    let af = recv(ctx, a)?;
    let k = py_i64(ctx, &a.value(1))?;
    if k < 0 {
        return Err(value_error("negative size"));
    }
    match forms::resize(&af, k as usize).map_err(cerr)? {
        Some(out) => perm(ctx, &out),
        None => Ok(a.value(0)),
    }
});

/// The entries of a `Cycle` (a mapping from points to images).
pub fn cycle_of(ctx: &Ctx<'_>, v: &Value) -> Result<Cycle> {
    let pairs = match v {
        Value::Dict(p) => p.clone(),
        _ => match ctx.items(v)? {
            Some(Items::Mapping(p)) => p,
            _ => return Err(type_error("expected a Cycle")),
        },
    };
    let mut out = Cycle::default();
    for (k, v) in pairs {
        out.entries.push((py_usize(ctx, &k)?, py_usize(ctx, &v)?));
    }
    Ok(out)
}

pub static CYCLE_LIST: Op = Op::method(
    "Cycle.list",
    "sympy.combinatorics.permutations.Cycle.list",
    "Cycle",
    &[pos("self", Ty::Any), opt("size", Ty::Any, Lit::None)],
    Ty::Any,
    |ctx, a| {
        let c = cycle_of(ctx, &a.value(0))?;
        let size = match a.value(1) {
            Value::None => None,
            v => Some(py_i64(ctx, &v)?),
        };
        Ok(ints(&c.list(size).map_err(cerr)?))
    },
);

pub static CYCLE_COPY: Op = Op::method(
    "Cycle.copy",
    "sympy.combinatorics.permutations.Cycle.copy",
    "Cycle",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let this = a.value(0);
        match &this {
            Value::Dict(_) => Ok(this),
            _ => ctx
                .host
                .call(&ctx.host.class_of(&this)?, vec![this.clone()]),
        }
    },
);

classmethod!(
    RANDOM,
    "random",
    [pos("cls", Ty::Any), pos("n", Ty::Any)],
    |ctx, a| {
        use num_traits::ToPrimitive;
        let n = ctx.host.index_integer(&a.value(1))?.to_big();
        let n = if n <= BigInt::from(0) {
            0
        } else {
            n.to_usize()
                .filter(|n| *n <= isize::MAX as usize)
                .ok_or_else(|| {
                    bela_core::Error::Overflow(
                        "Python int too large to convert to C ssize_t".into(),
                    )
                })?
        };
        let mut af = Vec::new();
        af.try_reserve_exact(n)
            .map_err(|_| crate::NativeError::Memory)?;
        af.extend(0..n);
        bela_native_ntheory_support::primitive_source::typed(
            ctx.host.random_source(&Value::Builtin("_stdlib_random"))?,
        )
        .shuffle_indices(&mut af)?;
        let cls = a.value(0);
        if matches!(&cls,Value::Str(name)|Value::Class(name) if matches!(name.as_ref(),"Permutation"|"sympy.combinatorics.permutations.Permutation"))
            || ctx.host.same_object(
                &cls,
                &Value::Class("sympy.combinatorics.permutations.Permutation".into()),
            )
        {
            perm(ctx, &af)
        } else {
            let make = ctx.host.get_attr(&cls, "_af_new")?;
            ctx.host.call(&make, vec![ints(&af)])
        }
    }
);

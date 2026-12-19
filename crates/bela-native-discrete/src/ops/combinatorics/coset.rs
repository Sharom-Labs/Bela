//! Coset-table methods that need no presentation/group reconstruction codec.
use crate::coset::{self, State};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_combinatorics::coset_table::CosetTable;
use bela_core::Error;
fn state(ctx: &Ctx<'_>, value: &Value) -> Result<State> {
    ctx.host
        .shared_object(value)?
        .and_then(|o| o.typed::<CosetTable>())
        .ok_or_else(|| Error::Type("expected a coset table".into()).into())
}
fn run(ctx: &Ctx<'_>, a: &Args, op: &str) -> Result<Value> {
    let s = state(ctx, &a.value(0))?;
    let mut args = Vec::new();
    for i in 1..a.op.params.len() {
        args.push(if op == "rep" && i == 2 {
            Value::Bool(ctx.truthy(&a.value(i))?)
        } else {
            Value::Int(ctx.host.index_integer(&a.value(i))?)
        });
    }
    // Public scalar indices must not turn an invalid C argument into a panic.
    let size = s
        .lock()
        .map_err(|_| Error::Type("shared coset state poisoned".into()))?
        .p
        .len();
    for (i, v) in args.iter().enumerate() {
        if op == "rep" && i == 1 {
            continue;
        }
        let Value::Int(n) = v else { unreachable!() };
        let Some(n) = n.to_i64() else {
            return Err(Error::Overflow("int too big to convert".into()).into());
        };
        if n < 0 {
            return Err(Error::Overflow("can't convert negative int to unsigned".into()).into());
        }
        if n as u64 >= size as u64 {
            return Err(Error::Index("list index out of range".into()).into());
        }
    }
    coset::legacy(&s, op, &args)
}
macro_rules! method {
    ($id:ident,$name:literal,$params:expr) => {
        pub static $id: Op = Op::method(
            concat!("CosetTable.", $name),
            concat!("sympy.combinatorics.coset_table.CosetTable.", $name),
            "CosetTable",
            $params,
            Ty::Any,
            |ctx, a| run(ctx, a, $name),
        );
    };
}
method!(COSET_COMPLETE, "is_complete", &[pos("self", Ty::Any)]);
method!(COSET_COMPRESS, "compress", &[pos("self", Ty::Any)]);
method!(COSET_STANDARDIZE, "standardize", &[pos("self", Ty::Any)]);
method!(COSET_LOOK_AHEAD, "look_ahead", &[pos("self", Ty::Any)]);
method!(
    COSET_REP,
    "rep",
    &[
        pos("self", Ty::Any),
        pos("k", Ty::Any),
        opt("modified", Ty::Any, Lit::Bool(false))
    ]
);
method!(
    COSET_SWITCH,
    "switch",
    &[
        pos("self", Ty::Any),
        pos("beta", Ty::Any),
        pos("gamma", Ty::Any)
    ]
);
method!(
    COSET_COINCIDENCE_C,
    "coincidence_c",
    &[
        pos("self", Ty::Any),
        pos("alpha", Ty::Any),
        pos("beta", Ty::Any)
    ]
);

pub static COSET_STATE: Op = Op::function(
    "_coset_state",
    "sympy_bela._runtime.coset_state",
    &[
        pos("ngens", Ty::Any),
        pos("relators", Ty::Any),
        pos("subgroup", Ty::Any),
        pos("limit", Ty::Any),
        pos("table", Ty::Any),
        pos("parents", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let nonnegative = |i| -> Result<usize> {
            usize::try_from(a.int(ctx, i)?).map_err(|_| {
                Error::Overflow("can't convert negative int to unsigned".into()).into()
            })
        };
        let s = coset::new(nonnegative(0)?, &a.value(1), &a.value(2), nonnegative(3)?)?;
        if !a.value(4).is_none() {
            coset::legacy(&s, "set_table", &[a.value(4)])?;
        }
        if !a.value(5).is_none() {
            coset::legacy(&s, "set_p", &[a.value(5)])?;
        }
        {
            let c = s
                .lock()
                .map_err(|_| Error::Type("shared coset state poisoned".into()))?;
            let n = c.p.len();
            if c.table.len() != n
                || c.table
                    .iter()
                    .any(|r| r.len() != 2 * c.ngens || r.iter().flatten().any(|&i| i >= n))
                || c.p.iter().any(|&p| p >= n)
            {
                return Err(
                    Error::InvalidArgument("invalid coset table shape or labels".into()).into(),
                );
            }
            for i in 0..n {
                let mut j = i;
                let mut count = 0;
                while c.p[j] != j {
                    j = c.p[j];
                    count += 1;
                    if count > n {
                        return Err(Error::InvalidArgument("cyclic coset parents".into()).into());
                    }
                }
            }
        }
        Ok(Value::Shared(s.object()))
    },
);

pub static COSET_TABLE: Op = Op::function(
    "_coset_table",
    "sympy_bela._runtime.coset_table",
    &[pos("object", Ty::Any)],
    Ty::Any,
    |ctx, a| coset::legacy(&state(ctx, &a.value(0))?, "table", &[]),
);
pub static COSET_PARENTS: Op = Op::function(
    "_coset_parents",
    "sympy_bela._runtime.coset_parents",
    &[pos("object", Ty::Any)],
    Ty::Any,
    |ctx, a| coset::legacy(&state(ctx, &a.value(0))?, "p", &[]),
);

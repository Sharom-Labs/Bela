//! Random dense matrices: shared construction/draw order, no Python algorithm.
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{ToPrimitive, Zero};
use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};

pub static RAND_MATRIX: Op = Op::function(
    "randMatrix",
    "sympy.matrices.dense.randMatrix",
    &[
        pos("r", Ty::Any),
        opt("c", Ty::Any, Lit::None),
        opt("min", Ty::Any, Lit::Int(0)),
        opt("max", Ty::Any, Lit::Int(99)),
        opt("seed", Ty::Any, Lit::None),
        opt("symmetric", Ty::Any, Lit::Bool(false)),
        opt("percent", Ty::Any, Lit::Int(100)),
        opt("prng", Ty::Any, Lit::None),
    ],
    Ty::Matrix,
    rand_matrix,
)
.borrow_objects();
fn invalid(message: impl Into<String>) -> NativeError {
    Error::InvalidArgument(message.into()).into()
}
pub use crate::context::legacy_scalar::{binary, integer};
fn index(ctx: &Ctx<'_>, v: &Value, n: usize) -> Result<usize> {
    let mut i = ctx.host.index_integer(v)?.to_big();
    if i < BigInt::zero() {
        i += n;
    }
    i.to_usize()
        .filter(|i| *i < n)
        .ok_or_else(|| Error::Index("list assignment index out of range".into()).into())
}
/// CPython 3.11 falls back from __index__ to int and rich inequality.
fn range_bound(ctx: &Ctx<'_>, value: &Value, noninteger: &str) -> Result<BigInt> {
    match ctx.host.index_integer(value) {
        Ok(bound) => Ok(bound.to_big()),
        Err(error)
            if ctx.host.cpython_minor() == 11
                && ctx
                    .host
                    .exception_matches(&error, &Value::Class("builtins.TypeError".into()))? =>
        {
            let bound = ctx.host.int(value)?;
            let unequal =
                crate::object::compare::rich_not_equal(ctx, &Value::Int(bound.clone()), value)?;
            if ctx.truthy(&unequal)? {
                ctx.host.warning(
                    "builtins",
                    "DeprecationWarning",
                    "randrange() will raise TypeError in the future",
                    1,
                )?;
                return Err(invalid(noninteger));
            }
            ctx.host.warning("builtins", "DeprecationWarning", "non-integer arguments to randrange() have been deprecated since Python 3.10 and will be removed in a subsequent version", 1)?;
            Ok(bound.to_big())
        }
        Err(error) => Err(error),
    }
}
fn rand_matrix(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut prng = a.value(7);
    if !ctx.truthy(&prng)? {
        prng = ctx.host.random_new(&a.value(4))?;
    }
    let r = a.value(0);
    let mut c = a.value(1);
    if c.is_none() || ctx.host.same_object(&c, &Value::None) {
        c = r.clone();
    }
    let symmetric = ctx.truthy(&a.value(5))?;
    if symmetric && !ctx.host.eq(&r, &c)? {
        return Err(invalid(format!(
            "For symmetric matrices, r must equal c, but {} != {}",
            ctx.host.to_str(&r)?,
            ctx.host.to_str(&c)?
        )));
    }
    let product = binary(ctx, "*", &r, &c)?;
    let total = ctx.host.index_integer(&product)?.to_big();
    let n = if total < BigInt::zero() {
        0
    } else {
        total
            .to_usize()
            .filter(|n| *n <= isize::MAX as usize)
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?
    };
    let indices = if !ctx.host.eq(&a.value(6), &Value::int(100))? {
        let scaled = binary(ctx, "*", &Value::Int(BigInt::from(n).into()), &a.value(6))?;
        let count = Value::Int(
            ctx.host
                .int(&binary(ctx, "//", &scaled, &Value::int(100))?)?,
        );
        if let Some(indices) = ctx.host.random_sample_override(&prng, n, &count)? {
            indices
        } else {
            let k = integer(&count)
                .and_then(|n| n.to_usize())
                .filter(|k| *k <= n)
                .ok_or_else(|| invalid("Sample larger than population or is negative"))?;
            let mut source = bela_native_ntheory_support::primitive_source::typed(
                ctx.host.random_source(&prng)?,
            );
            let mut indices = source.sample_indices(n, k)?.into_iter();
            Value::iter(move || Ok(indices.next().map(|i| Value::Int(BigInt::from(i).into()))))
        }
    } else {
        let mut indices = 0..n;
        Value::iter(move || Ok(indices.next().map(|i| Value::Int(BigInt::from(i).into()))))
    };
    let mut flat: Vec<Expr> = Vec::new();
    flat.try_reserve_exact(n).map_err(|_| NativeError::Memory)?;
    flat.resize(n, ctx.core.zero());
    let iterator = ctx.host.iterator(&indices)?;
    while let Some(ijk) = ctx.host.next_item(&iterator)? {
        let ijk_number = ctx.host.index_integer(&ijk)?.to_big();
        let columns = ctx.host.index_integer(&c)?.to_big();
        if columns.is_zero() {
            return Err(Error::ZeroDivision("integer division or modulo by zero".into()).into());
        }
        let (i, j) = ijk_number.div_mod_floor(&columns);
        if !symmetric || i <= j {
            let value = if let Some(v) =
                ctx.host
                    .random_override(&prng, "randint", vec![a.value(2), a.value(3)])?
            {
                ctx.sympify_expr(&v)?
            } else {
                let stop = binary(ctx, "+", &a.value(3), &Value::int(1))?;
                let start = range_bound(ctx, &a.value(2), "non-integer arg 1 for randrange()")?;
                let stop = range_bound(ctx, &stop, "non-integer stop for randrange()")?;
                let length = bela_ntheory::rng::range_length(&start, &stop, &BigInt::from(1))
                    .map_err(|_| {
                        invalid(
                            bela_native_ntheory_support::random_defaults::empty_randint(
                                ctx.host.cpython_minor(),
                                &start,
                                &(&stop - 1),
                            ),
                        )
                    })?;
                let mut source = bela_native_ntheory_support::primitive_source::typed(
                    ctx.host.random_source(&prng)?,
                );
                ctx.core.integer(start + source.below(&length)?)
            };
            let k = index(ctx, &ijk, n)?;
            flat[k] = value.clone();
            if symmetric {
                let k = index(ctx, &Value::Int((j * columns + i).into()), n)?;
                flat[k] = value;
            }
        }
    }
    for dimension in [&r, &c] {
        if ctx.host.type_name(dimension) == "bool" {
            return Err(invalid(format!(
                "{} is not an integer",
                ctx.host.to_str(dimension)?
            )));
        }
    }
    let rows = ctx.host.index_integer(&r)?.to_big();
    let cols = ctx.host.index_integer(&c)?.to_big();
    if rows < BigInt::zero() || cols < BigInt::zero() {
        return Err(invalid(format!(
            "Cannot create a {rows} x {cols} matrix. Both dimensions must be positive"
        )));
    }
    let rows = rows
        .to_usize()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?;
    let cols = cols
        .to_usize()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C ssize_t".into()))?;
    Ok(crate::owner::native_construct(
        "matrix.result",
        crate::owner::snapshot("matrix.storage-read", Matrix::new(rows, cols, flat)),
        &[Value::str("MutableDense")],
    ))
}

//! The module-level functions of `sympy.combinatorics` that need no group
//! object: `generators`, `group_numbers`, `partitions` (the restricted
//! growth strings), `graycode` and `schur_number`.

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use bela_combinatorics::group::named;
use bela_combinatorics::perm::rank;
use bela_combinatorics::{graycode as gc, group_numbers as gn, partitions as pt, schur};
use bela_core::matrix_data::Matrix;
use bela_matrices::expressions::permutation as node;

use super::support::*;
use crate::context::Ctx;
use crate::error::Result;
use crate::integer_input::as_int;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

macro_rules! func {
    ($id:ident, $module:literal, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.combinatorics.", $module, ".", $name),
            &[$($p),*],
            Ty::Any,
            $k,
        );
    };
}

// ---- group_numbers ----

macro_rules! number_fact {
    ($id:ident, $name:literal, $f:path) => {
        func!(
            $id,
            "group_numbers",
            $name,
            [pos("n", Ty::Any)],
            |ctx, a| {
                let n = as_int(ctx, &a.value(0))?;
                Ok(Value::Bool($f(&n).map_err(cerr)?))
            }
        );
    };
}

number_fact!(
    IS_NILPOTENT_NUMBER,
    "is_nilpotent_number",
    gn::is_nilpotent_number
);
number_fact!(
    IS_ABELIAN_NUMBER,
    "is_abelian_number",
    gn::is_abelian_number
);
number_fact!(IS_CYCLIC_NUMBER, "is_cyclic_number", gn::is_cyclic_number);

func!(
    GROUPS_COUNT,
    "group_numbers",
    "groups_count",
    [pos("n", Ty::Any)],
    |ctx, a| {
        let n = as_int(ctx, &a.value(0))?;
        Ok(big(gn::groups_count(&n).map_err(cerr)?))
    }
);

// ---- generators ----

/// `range(n)`'s length for an argument used as `range(n)`.
fn range_len(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    Ok(py_i64(ctx, v)?.max(0) as usize)
}

fn iter_of(items: Vec<Value>) -> Value {
    let mut it = items.into_iter();
    Value::iter(move || Ok(it.next()))
}

/// The permutations of degree `n` in lexicographic order, lazily, keeping
/// those `keep` accepts.
fn lex_iter(ctx: &Ctx<'_>, n: usize, keep: fn(&[usize]) -> bool) -> Result<Value> {
    let first: Vec<usize> = (0..n).collect();
    let proto = node::permutation_node(ctx.core, &first)?;
    let mut next = Some(first);
    Ok(Value::iter(move || {
        while let Some(af) = next.take() {
            next = if af.is_empty() {
                None
            } else {
                rank::next_lex(&af)
            };
            if keep(&af) {
                return Ok(Some(Value::Expr(node::permutation_like(&proto, &af)?)));
            }
        }
        Ok(None)
    }))
}

func!(
    SYMMETRIC,
    "generators",
    "symmetric",
    [pos("n", Ty::Any)],
    |ctx, a| lex_iter(ctx, range_len(ctx, &a.value(0))?, |_| true)
);

func!(
    ALTERNATING,
    "generators",
    "alternating",
    [pos("n", Ty::Any)],
    |ctx, a| {
        lex_iter(ctx, range_len(ctx, &a.value(0))?, |af| {
            bela_combinatorics::perm::parity(af) == 0
        })
    }
);

func!(
    CYCLIC,
    "generators",
    "cyclic",
    [pos("n", Ty::Any)],
    |ctx, a| {
        let n = range_len(ctx, &a.value(0))?;
        let Value::List(items) = perms(ctx, &named::cyclic_elements(n))? else {
            unreachable!()
        };
        Ok(iter_of(items))
    }
);

func!(
    DIHEDRAL,
    "generators",
    "dihedral",
    [pos("n", Ty::Any)],
    |ctx, a| {
        let n = range_len(ctx, &a.value(0))?;
        let Value::List(items) = perms(ctx, &named::dihedral_elements(n))? else {
            unreachable!()
        };
        Ok(iter_of(items))
    }
);

func!(
    RUBIK_CUBE_GENERATORS,
    "generators",
    "rubik_cube_generators",
    [],
    |ctx, _| perms(ctx, &named::rubik_cube_generators())
);

func!(
    RUBIK,
    "generators",
    "rubik",
    [pos("n", Ty::Any)],
    |ctx, a| {
        let n = py_i64(ctx, &a.value(0))?;
        if n < 2 {
            return Err(value_error("dimension of cube must be > 1"));
        }
        perms(ctx, &named::rubik(n as usize))
    }
);

// ---- partitions: restricted growth strings ----

func!(
    RGS_GENERALIZED,
    "partitions",
    "RGS_generalized",
    [pos("m", Ty::Any)],
    |ctx, a| {
        let m = as_int(ctx, &a.value(0))?;
        if m == BigInt::from(-1) {
            // `zeros(m + 1)` is the empty matrix, no loop runs.
            return Ok(crate::owner::native_construct(
                "matrix.result",
                crate::owner::snapshot("matrix.storage-read", Matrix::new(0, 0, vec![])),
                &[Value::str("MutableDense")],
            ));
        }
        let m = m.to_usize().ok_or_else(|| {
            let n = &m + 1;
            value_error(format!(
                "Cannot create a {n} x {n} matrix. Both dimensions must be positive"
            ))
        })?;
        let rows = pt::rgs_generalized(m);
        let data = rows
            .into_iter()
            .flatten()
            .map(|v| ctx.core.integer(v))
            .collect();
        let mat = Matrix::new(m + 1, m + 1, data);
        Ok(crate::owner::native_construct(
            "matrix.result",
            crate::owner::snapshot("matrix.storage-read", mat),
            &[Value::str("MutableDense")],
        ))
    }
);

func!(
    RGS_ENUM,
    "partitions",
    "RGS_enum",
    [pos("m", Ty::Any)],
    |ctx, a| {
        let m = py_i64(ctx, &a.value(0))?;
        Ok(if m <= 1 {
            Value::int(m.clamp(0, 1))
        } else {
            integer(ctx, pt::rgs_enum(m))
        })
    }
);

func!(
    RGS_UNRANK,
    "partitions",
    "RGS_unrank",
    [pos("rank", Ty::Any), pos("m", Ty::Any)],
    |ctx, a| {
        let rank = py_int(ctx, &a.value(0))?;
        let m = py_i64(ctx, &a.value(1))?;
        Ok(ints(&pt::rgs_unrank(&rank, m).map_err(cerr)?))
    }
);

func!(
    RGS_RANK,
    "partitions",
    "RGS_rank",
    [pos("rgs", Ty::Any)],
    |ctx, a| {
        let rgs = usize_list(ctx, &a.value(0))?;
        let r = pt::rgs_rank(&rgs);
        Ok(if rgs.len() > 1 {
            integer(ctx, r)
        } else {
            big(r)
        })
    }
);

// ---- graycode ----

/// A bit string given as a `str` or as an iterable of digits.
fn bits_str(ctx: &Ctx<'_>, v: &Value) -> Result<String> {
    if let Value::Str(s) = v {
        return Ok(s.to_string());
    }
    items(ctx, v)?
        .iter()
        .map(|c| match c {
            Value::Str(s) => Ok(s.to_string()),
            _ => ctx.host.to_str(c),
        })
        .collect()
}

func!(
    GRAY_TO_BIN,
    "graycode",
    "gray_to_bin",
    [pos("bin_list", Ty::Any)],
    |ctx, a| {
        let s = bits_str(ctx, &a.value(0))?;
        Ok(Value::str(&gc::gray_to_bin(&s).map_err(cerr)?))
    }
);

func!(
    BIN_TO_GRAY,
    "graycode",
    "bin_to_gray",
    [pos("bin_list", Ty::Any)],
    |ctx, a| {
        let s = bits_str(ctx, &a.value(0))?;
        Ok(Value::str(&gc::bin_to_gray(&s).map_err(cerr)?))
    }
);

/// Which positions of a bit string hold `'1'`.
pub fn ones(ctx: &Ctx<'_>, bits: &Value) -> Result<Vec<bool>> {
    if let Value::Str(s) = bits {
        return Ok(s.chars().map(|c| c == '1').collect());
    }
    let one = Value::str("1");
    items(ctx, bits)?
        .iter()
        .map(|b| match b {
            Value::Str(s) => Ok(&**s == "1"),
            _ => ctx.host.eq(b, &one),
        })
        .collect()
}

func!(
    GET_SUBSET_FROM_BITSTRING,
    "graycode",
    "get_subset_from_bitstring",
    [pos("super_set", Ty::Any), pos("bitstring", Ty::Any)],
    |ctx, a| {
        let set = items(ctx, &a.value(0))?;
        let bits = ones(ctx, &a.value(1))?;
        if set.len() != bits.len() {
            return Err(value_error("The sizes of the lists are not equal"));
        }
        Ok(Value::List(
            set.into_iter()
                .zip(bits)
                .filter_map(|(x, b)| b.then_some(x))
                .collect(),
        ))
    }
);

func!(
    GRAYCODE_SUBSETS,
    "graycode",
    "graycode_subsets",
    [pos("gray_code_set", Ty::Any)],
    |ctx, a| {
        let set = items(ctx, &a.value(0))?;
        let n = set.len();
        let mut rank = BigInt::from(0);
        let end = BigInt::from(1) << n;
        Ok(Value::iter(move || {
            if n == 0 {
                return Err(value_error(
                    "Gray code dimension must be a positive integer, not 0",
                ));
            }
            if rank >= end {
                return Ok(None);
            }
            let code = gc::unrank(n, &rank);
            rank += 1;
            Ok(Some(Value::List(
                set.iter()
                    .zip(code.chars())
                    .filter(|&(_x, c)| c == '1')
                    .map(|(x, _c)| x.clone())
                    .collect(),
            )))
        }))
    }
);

// ---- schur_number ----

func!(
    SCHUR_PARTITION,
    "schur_number",
    "schur_partition",
    [pos("n", Ty::Any)],
    |ctx, a| {
        let v = a.value(0);
        if let Value::Expr(e) = &v
            && e.as_number().is_none()
        {
            return Err(value_error(if ctx.host.to_str(&v)? == "oo" {
                "Input must be finite"
            } else {
                "Input value must be a number"
            }));
        }
        let n = py_i64(ctx, &v)?;
        if n <= 0 {
            return Err(value_error("n must be a non-zero positive integer."));
        }
        let parts = schur::schur_partition(n as u64).map_err(cerr)?;
        Ok(Value::List(
            parts
                .into_iter()
                .map(|p| Value::List(p.into_iter().map(|x| Value::int(x as i64)).collect()))
                .collect(),
        ))
    }
);

pub static RANDOM_INTEGER_PARTITION: Op = Op::function(
    "random_integer_partition",
    "sympy.combinatorics.partitions.random_integer_partition",
    &[
        pos("n", Ty::Any),
        crate::op::opt("seed", Ty::Any, crate::Lit::None),
    ],
    Ty::Any,
    random_integer_partition,
);

enum PartitionSource<'a> {
    Stream(bela_native_ntheory_support::primitive_source::TypedSource<'a>),
    Sequence(std::vec::IntoIter<Value>),
}
struct PartitionDraw<'a, 'c> {
    ctx: &'a Ctx<'c>,
    source: PartitionSource<'a>,
    multiplicity: bool,
    remaining: i64,
    part: i64,
}
impl PartitionDraw<'_, '_> {
    fn draw(&mut self, a: i64, b: i64) -> Result<(i64, Value)> {
        let value = match &mut self.source {
            PartitionSource::Stream(source) => {
                Value::Int((BigInt::from(a) + source.below(&(BigInt::from(b) - a + 1))?).into())
            }
            PartitionSource::Sequence(values) => loop {
                let value = values
                    .next()
                    .ok_or_else(|| value_error("_randint sequence was too short"))?;
                let lower = if matches!(value, Value::Expr(_)) {
                    self.ctx.host.compare(">=", &value, &Value::int(a))?
                } else {
                    self.ctx.host.compare("<=", &Value::int(a), &value)?
                };
                if lower && self.ctx.host.compare("<=", &value, &Value::int(b))? {
                    break value;
                }
            },
        };
        if let Value::Float(k) = value {
            if self.multiplicity {
                let remaining = self.remaining as f64 - self.part as f64 * k;
                return Err(if remaining > 0.0 {
                    value_error(format!(
                        "{} is not an integer",
                        self.ctx.host.to_str(&Value::Float(remaining))?
                    ))
                } else {
                    type_error("can't multiply sequence by non-int of type 'float'")
                });
            }
            let q = crate::context::legacy_scalar::binary(
                self.ctx,
                "//",
                &Value::int(b),
                &Value::Float(k),
            )?;
            return Err(value_error(format!(
                "{} is not an integer",
                self.ctx.host.to_str(&q)?
            )));
        }
        let n = self
            .ctx
            .host
            .index_integer(&value)?
            .to_i64()
            .ok_or_else(|| bela_core::Error::Overflow("int too big to convert".into()))?;
        if !self.multiplicity {
            self.remaining = b;
            self.part = n;
        }
        self.multiplicity = !self.multiplicity;
        Ok((n, value))
    }
}
fn random_integer_partition(ctx: &Ctx<'_>, a: &crate::Args) -> Result<Value> {
    let n = as_int(ctx, &a.value(0))?
        .to_i64()
        .ok_or_else(|| bela_core::Error::Overflow("int too big to convert".into()))?;
    if n < 1 {
        return Err(value_error("n must be a positive integer"));
    }
    let seed = a.value(1);
    let source = if seed.is_none() {
        PartitionSource::Stream(bela_native_ntheory_support::primitive_source::typed(
            ctx.host.random_source(&Value::Builtin("_sympy_random"))?,
        ))
    } else if matches!(seed, Value::Int(_) | Value::Bool(_))
        || ctx.host.instance_of(&seed, &Value::Class("int".into()))?
    {
        let Value::Random(fresh) = ctx.host.random_new(&seed)? else {
            unreachable!("random_new returns a stream")
        };
        let state = fresh.lock().unwrap_or_else(|e| e.into_inner()).clone();
        ctx.host
            .random_set_state(&Value::Builtin("_sympy_random"), &state)?;
        PartitionSource::Stream(bela_native_ntheory_support::primitive_source::typed(
            ctx.host.random_source(&Value::Builtin("_sympy_random"))?,
        ))
    } else if ctx.host.is_sequence(&seed)? {
        PartitionSource::Sequence(items(ctx, &seed)?.into_iter())
    } else {
        return Err(value_error("_randint got an unexpected seed"));
    };
    let mut draws = PartitionDraw {
        ctx,
        source,
        multiplicity: false,
        remaining: 0,
        part: 0,
    };
    let result =
        pt::random_integer_partition_by(n, |a, b| draws.draw(a, b)).map_err(|e| match e {
            pt::RandomPartitionError::Input(e) => cerr(e),
            pt::RandomPartitionError::Draw(e) => e,
        })?;
    Ok(Value::List(result))
}

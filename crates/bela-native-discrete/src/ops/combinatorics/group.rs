//! `sympy.combinatorics.perm_groups.PermutationGroup` methods and
//! `Coset.as_list`.
//!
//! The algorithms are `bela_combinatorics::group`; a kernel reaches the
//! receiver's state from its node (see [`super::group_state`]).

use std::cell::RefCell;

use bela_combinatorics::group::search::Test;
use bela_combinatorics::group::{PermGroup, generate, orbits, series};
use bela_combinatorics::perm::Af;
use bela_core::Node;
use bela_matrices::expressions::permutation as node;

use super::group_state::{self as gs, GroupRef};
use super::support::*;
use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

macro_rules! method {
    ($id:ident, $name:literal, [$($p:expr),* $(,)?], $k:expr) => {
        pub static $id: Op = Op::method(
            concat!("PermutationGroup.", $name),
            concat!("sympy.combinatorics.perm_groups.PermutationGroup.", $name),
            "PermutationGroup",
            &[pos("self", Ty::Any), $($p),*],
            Ty::Any,
            $k,
        );
    };
}

pub mod actions;
pub mod comparisons;
pub mod enumeration;
pub mod randomized;
pub mod subgroups;

pub use actions::*;
pub use comparisons::*;
pub use enumeration::*;
pub use randomized::*;
pub use subgroups::*;

// ---- values ----

/// The state of a group value, `None` when it is not a group.
pub fn try_group(v: &Value) -> Option<GroupRef> {
    match v {
        Value::Expr(e) => gs::state(e),
        _ => None,
    }
}

/// The state of a group argument.
pub fn group_ref(ctx: &Ctx<'_>, v: &Value) -> Result<GroupRef> {
    try_group(v).ok_or_else(|| {
        type_error(format!(
            "expected a PermutationGroup, not {}",
            ctx.host.type_name(v)
        ))
    })
}

fn this(ctx: &Ctx<'_>, a: &Args) -> Result<GroupRef> {
    group_ref(ctx, &a.value(0))
}

/// The group value holding the computed group `g`.
pub fn group_value(ctx: &Ctx<'_>, g: PermGroup) -> Result<Value> {
    Ok(Value::Expr(gs::group_expr(ctx.core, g)?))
}

/// `PermutationGroup(gens)` for generators of one degree.
fn new_group(ctx: &Ctx<'_>, gens: Vec<Af>) -> Result<Value> {
    group_value(ctx, series::group(gens))
}

/// `PermutationGroup(gens)` as the constructor normalizes them.
pub fn constructed(ctx: &Ctx<'_>, gens: Vec<Af>) -> Result<Value> {
    let gens = PermGroup::normalize_gens(gens, true, None);
    let e = gs::group_node(ctx.core, None, &gens)?;
    gs::attach_new(&e, PermGroup::from_gens(gens));
    Ok(Value::Expr(e))
}

fn flag(ctx: &Ctx<'_>, a: &Args, i: usize) -> Result<bool> {
    ctx.truthy(&a.value(i))
}

fn sets(v: Vec<Vec<usize>>) -> Value {
    Value::List(
        v.into_iter()
            .map(|o| Value::Set(o.into_iter().map(int).collect()))
            .collect(),
    )
}

fn groups(ctx: &Ctx<'_>, first: Value, rest: Vec<PermGroup>) -> Result<Value> {
    let mut out = vec![first];
    for g in rest {
        out.push(group_value(ctx, g)?);
    }
    Ok(Value::List(out))
}

fn opt_list(v: Option<Vec<usize>>) -> Value {
    match v {
        Some(b) => ints(&b),
        None => Value::Bool(false),
    }
}

/// A group argument as SymPy's methods accept it: a group, a list of
/// permutations or one permutation.
fn as_group(ctx: &Ctx<'_>, v: &Value) -> Result<Option<(Value, GroupRef)>> {
    if let Some(st) = try_group(v) {
        return Ok(Some((v.clone(), st)));
    }
    let gens = if let Some(p) = try_af(ctx, v)? {
        vec![p]
    } else if matches!(v, Value::List(_) | Value::Tuple(_)) {
        afs(ctx, v)?
    } else {
        return Ok(None);
    };
    let g = constructed(ctx, gens)?;
    let st = group_ref(ctx, &g)?;
    Ok(Some((g, st)))
}

/// A permutation as `coset_factor` accepts it: a `Permutation`, a `Cycle`
/// or an array form.
fn perm_arg(ctx: &Ctx<'_>, v: &Value) -> Result<Af> {
    if let Some(p) = try_af(ctx, v)? {
        return Ok(p);
    }
    match v {
        Value::List(_) | Value::Tuple(_) => usize_list(ctx, v),
        _ => match ctx.items(v)? {
            Some(Items::Mapping(_)) => super::permutation::cycle_of(ctx, v)?
                .list(None)
                .map_err(cerr),
            _ => usize_list(ctx, v),
        },
    }
}

/// The entry of a dict argument under `key`.
fn dict_get(ctx: &Ctx<'_>, d: &Value, key: &Value) -> Result<Value> {
    let pairs = match d {
        Value::Dict(p) => p.clone(),
        _ => match ctx.items(d)? {
            Some(Items::Mapping(p)) => p,
            _ => return Err(type_error("expected a dict")),
        },
    };
    for (k, v) in pairs {
        if ctx.host.eq(&k, key)? {
            return Ok(v);
        }
    }
    Err(NativeError::Core(bela_core::Error::Key(
        ctx.host.to_str(key)?,
    )))
}

fn opt_i64s(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Option<i64>>> {
    items(ctx, v)?
        .iter()
        .map(|x| match x {
            Value::None => Ok(None),
            _ => py_i64(ctx, x).map(Some),
        })
        .collect()
}

fn opt_i64s_value(v: &[Option<i64>]) -> Value {
    Value::List(
        v.iter()
            .map(|x| x.map_or(Value::None, Value::int))
            .collect(),
    )
}

fn pr_step(ctx: &Ctx<'_>, p: &Value) -> Result<(usize, usize, i64, i64)> {
    let get = |k: &str| dict_get(ctx, p, &Value::str(k));
    Ok((
        py_usize(ctx, &get("s")?)?,
        py_usize(ctx, &get("t")?)?,
        py_i64(ctx, &get("x")?)?,
        py_i64(ctx, &get("e")?)?,
    ))
}

/// A group order: SymPy's `factorial(n)` is an `Integer`, other orders
/// Python ints.
fn order_value(ctx: &Ctx<'_>, st: &GroupRef) -> Value {
    let (o, symbolic) = {
        let mut cell = st.borrow_mut();
        (cell.g.order(), cell.g.order_is_integer)
    };
    if symbolic {
        integer(ctx, o)
    } else {
        big(o)
    }
}

// ---- orbits, blocks and stabilizers ----

fn degree_gens(st: &GroupRef) -> (usize, Vec<Af>) {
    let s = st.borrow();
    (s.g.degree, s.g.gens.clone())
}

// SymPy's _randrange seed protocol, separate from Random-object streams.
struct SelectionRand<'a, 'c> {
    ctx: &'a Ctx<'c>,
    sequence: Option<std::vec::IntoIter<Value>>,
    error: Option<NativeError>,
}
impl SelectionRand<'_, '_> {
    fn draw(&mut self, n: &num_bigint::BigInt) -> Result<num_bigint::BigInt> {
        use num_traits::Zero;
        let index = if let Some(values) = &mut self.sequence {
            let value = loop {
                let value = values
                    .next()
                    .ok_or_else(|| value_error("_randrange sequence was too short"))?;
                if self.ctx.host.compare("<=", &Value::int(0), &value)?
                    && self
                        .ctx
                        .host
                        .compare("<", &value, &Value::Int(n.clone().into()))?
                {
                    break value;
                }
            };
            if !self.ctx.host.supports_index(&value)? {
                return Err(type_error(format!(
                    "list indices must be integers or slices, not {}",
                    self.ctx.host.type_name(&value)
                )));
            }
            self.ctx.host.index_integer(&value)?.to_big()
        } else {
            self.ctx.host.randrange(n)?
        };
        let index = if index < num_bigint::BigInt::zero() {
            index + n
        } else {
            index
        };
        if index < num_bigint::BigInt::zero() || index >= *n {
            return Err(bela_core::Error::Index("list index out of range".into()).into());
        }
        Ok(index)
    }
}
impl bela_combinatorics::Rand for SelectionRand<'_, '_> {
    fn randrange(
        &mut self,
        n: &num_bigint::BigInt,
    ) -> bela_combinatorics::Result<num_bigint::BigInt> {
        self.draw(n).map_err(|e| {
            self.error = Some(e);
            bela_combinatorics::Error::value("generator selection failed")
        })
    }
}

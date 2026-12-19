//! The functions that build permutation groups: `named_groups`,
//! `group_constructs.DirectProduct` and the transitive subgroups of
//! `galois`.

use bela_combinatorics::galois;
use bela_combinatorics::group::{PermGroup, named};

use super::group::{group_ref, group_value};
use super::support::*;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos, varargs};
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

// ---- named_groups ----

macro_rules! named_group {
    ($id:ident, $name:literal, $f:path) => {
        named_group!($id, $name, $f, py_usize);
    };
    ($id:ident, $name:literal, $f:path, $size:ident) => {
        func!($id, "named_groups", $name, [pos("n", Ty::Any)], |ctx, a| {
            group_value(ctx, $f($size(ctx, &a.value(0))?))
        });
    };
}

named_group!(SYMMETRIC_GROUP, "SymmetricGroup", named::symmetric_group);
// `list(range(1, n)) + [0]`: a negative order is the trivial group.
named_group!(CYCLIC_GROUP, "CyclicGroup", named::cyclic_group, py_size);
named_group!(
    DIHEDRAL_GROUP,
    "DihedralGroup",
    named::dihedral_group,
    py_size
);
// `a = list(range(n)); a[0], a[1], a[2] = a[1], a[2], a[0]` past the
// small cases 1 and 2: an IndexError for any other n below 3.
named_group!(
    ALTERNATING_GROUP,
    "AlternatingGroup",
    named::alternating_group,
    alternating_size
);

fn alternating_size(ctx: &Ctx<'_>, v: &Value) -> Result<usize> {
    let n = py_int(ctx, v)?;
    if n < num_bigint::BigInt::from(3) && n != 1.into() && n != 2.into() {
        return Err(bela_core::Error::Index("list index out of range".into()).into());
    }
    py_usize(ctx, v)
}

func!(
    ABELIAN_GROUP,
    "named_groups",
    "AbelianGroup",
    [varargs("cyclic_orders", Ty::Any)],
    |ctx, a| {
        let orders = a
            .varargs
            .iter()
            .map(|n| py_usize(ctx, n))
            .collect::<Result<Vec<_>>>()?;
        group_value(ctx, named::abelian_group(&orders))
    }
);

func!(
    RUBIK_GROUP,
    "named_groups",
    "RubikGroup",
    [pos("n", Ty::Any)],
    |ctx, a| {
        let n = py_i64(ctx, &a.value(0))?;
        if n <= 1 {
            return Err(value_error("Invalid cube. n has to be greater than 1"));
        }
        let gens = PermGroup::normalize_gens(named::rubik(n as usize), true, None);
        group_value(ctx, PermGroup::from_gens(gens))
    }
);

fn set_properties(ctx: &Ctx<'_>, a: &Args, set: fn(&mut PermGroup, usize, usize)) -> Result<Value> {
    let st = group_ref(ctx, &a.value(0))?;
    let n = py_usize(ctx, &a.value(1))?;
    let degree = py_usize(ctx, &a.value(2))?;
    set(&mut st.borrow_mut().g, n, degree);
    Ok(Value::None)
}

func!(
    SET_SYMMETRIC_GROUP_PROPERTIES,
    "named_groups",
    "set_symmetric_group_properties",
    [pos("G", Ty::Any), pos("n", Ty::Any), pos("degree", Ty::Any)],
    |ctx, a| set_properties(ctx, a, named::set_symmetric_properties)
);

func!(
    SET_ALTERNATING_GROUP_PROPERTIES,
    "named_groups",
    "set_alternating_group_properties",
    [pos("G", Ty::Any), pos("n", Ty::Any), pos("degree", Ty::Any)],
    |ctx, a| set_properties(ctx, a, named::set_alternating_properties)
);

// ---- group_constructs ----

func!(
    DIRECT_PRODUCT,
    "group_constructs",
    "DirectProduct",
    [varargs("groups", Ty::Any)],
    |ctx, a| {
        let groups = a
            .varargs
            .iter()
            .map(|g| group_ref(ctx, g).map(|st| st.snapshot()))
            .collect::<Result<Vec<_>>>()?;
        let refs: Vec<&PermGroup> = groups.iter().collect();
        group_value(ctx, named::direct_product(&refs))
    }
);

// ---- galois ----

fn transitive(ctx: &Ctx<'_>, n: usize, name: &str) -> Result<Value> {
    match galois::transitive_subgroup(n, name) {
        Some(g) => group_value(ctx, g),
        None => Err(value_error(name)),
    }
}

macro_rules! galois_group {
    ($id:ident, $name:literal, $n:literal, $key:literal) => {
        func!($id, "galois", $name, [], |ctx, _| transitive(ctx, $n, $key));
    };
}

galois_group!(FOUR_GROUP, "four_group", 4, "V");
galois_group!(M20, "M20", 5, "M20");
galois_group!(S3_IN_S6, "S3_in_S6", 6, "S3");
galois_group!(A4_IN_S6, "A4_in_S6", 6, "A4");
galois_group!(S4M, "S4m", 6, "S4-");
galois_group!(S4P, "S4p", 6, "S4+");
galois_group!(A4XC2, "A4xC2", 6, "A4 x C2");
galois_group!(S4XC2, "S4xC2", 6, "S4 x C2");
galois_group!(G18, "G18", 6, "G18");
galois_group!(G36M, "G36m", 6, "G36-");
galois_group!(G36P, "G36p", 6, "G36+");
galois_group!(G72, "G72", 6, "G72");
galois_group!(PSL2F5, "PSL2F5", 6, "PSL2(F5)");
galois_group!(PGL2F5, "PGL2F5", 6, "PGL2(F5)");

macro_rules! get_perm_group {
    ($id:ident, $class:literal, $n:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".get_perm_group"),
            concat!("sympy.combinatorics.galois.", $class, ".get_perm_group"),
            $class,
            &[pos("self", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let name = ctx.host.get_attr(&a.value(0), "value")?;
                let Some(name) = text(ctx, &name) else {
                    return Err(type_error("expected a transitive subgroup name"));
                };
                transitive(ctx, $n, &name)
            },
        );
    };
}

get_perm_group!(S1_GET_PERM_GROUP, "S1TransitiveSubgroups", 1);
get_perm_group!(S2_GET_PERM_GROUP, "S2TransitiveSubgroups", 2);
get_perm_group!(S3_GET_PERM_GROUP, "S3TransitiveSubgroups", 3);
get_perm_group!(S4_GET_PERM_GROUP, "S4TransitiveSubgroups", 4);
get_perm_group!(S5_GET_PERM_GROUP, "S5TransitiveSubgroups", 5);
get_perm_group!(S6_GET_PERM_GROUP, "S6TransitiveSubgroups", 6);

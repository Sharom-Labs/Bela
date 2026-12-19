//! Source coordinates used by the offline schema audit and registry unit test.
use super::Op;
use bela_operation_schema::Shard;

pub(super) struct Source {
    pub key: &'static str,
    pub owner: Option<Shard>,
    pub ops: &'static [&'static Op],
}
include!(concat!(env!("OUT_DIR"), "/schema_shadow_sources.rs"));

pub(super) fn sources() -> &'static [Source] {
    SOURCES
}

const fn prefix(s: &str, p: &str) -> bool {
    let (s, p) = (s.as_bytes(), p.as_bytes());
    if s.len() < p.len() {
        return false;
    }
    let mut i = 0;
    while i < p.len() {
        if s[i] != p[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && prefix(a, b)
}

const fn matches_series_method(qualified: &str) -> bool {
    same(qualified, "sympy.core.expr.Expr.series")
        || same(qualified, "sympy.core.expr.Expr.limit")
        || same(qualified, "sympy.core.expr.Expr.lseries")
        || same(qualified, "sympy.core.expr.Expr.nseries")
        || same(qualified, "sympy.core.expr.Expr.aseries")
        || same(qualified, "sympy.core.expr.Expr.taylor_term")
        || same(qualified, "sympy.core.power.Pow.taylor_term")
}

/// Return the immediate namespace only if followed by a dot, as in the
/// old `sympy.package.` prefix rules. No scan of the rest of the name.
const fn namespace(rest: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < rest.len() {
        if rest[n] == b'.' {
            return rest.split_at(n).0;
        }
        n += 1;
    }
    b""
}

const fn named_shard(qualified: &str) -> Shard {
    match qualified.as_bytes() {
        [b's', b'y', b'm', b'p', b'y', b'.', rest @ ..] => match namespace(rest) {
            b"polys" => Shard::Polynomials,
            b"integrals" => Shard::Integrals,
            b"simplify" => Shard::Simplify,
            b"solvers" => Shard::Solvers,
            b"series" => Shard::Series,
            b"matrices" => Shard::Matrices,
            b"core" if matches_series_method(qualified) => Shard::Series,
            b"core" => Shard::Core,
            b"functions" => Shard::Functions,
            b"physics" | b"quantum" => Shard::Physics,
            b"sets" => Shard::Sets,
            b"combinatorics" => Shard::Combinatorics,
            b"printing" => Shard::Printing,
            b"assumptions" => Shard::Assumptions,
            b"geometry" | b"diffgeom" => Shard::Geometry,
            b"tensor" | b"vector" => Shard::TensorVector,
            b"concrete" | b"discrete" | b"logic" | b"ntheory" => Shard::Discrete,
            b"codegen" | b"utilities" | b"strategies" | b"multipledispatch" | b"unify"
            | b"categories" => Shard::Infrastructure,
            b"stats" => Shard::Statistics,
            _ => Shard::Other,
        },
        [
            b's',
            b'y',
            b'm',
            b'p',
            b'y',
            b'_',
            b'b',
            b'e',
            b'l',
            b'a',
            b'.',
            rest @ ..,
        ] => match namespace(rest) {
            b"_runtime" => Shard::Runtime,
            b"assumptions" => Shard::Assumptions,
            b"polys" => Shard::PolyInternals,
            _ => Shard::Other,
        },
        _ => Shard::Other,
    }
}

/// The first six shards accept either a source owner or a matching name.
/// Preserve their order of precedence for mixed source groups.
pub(super) const fn classify(source: &Source, op: &Op) -> Option<Shard> {
    // Test fixtures are part of Rust unit-test builds only, not production inventory.
    if prefix(source.key, "crate::") {
        return None;
    }
    if matches!(source.owner, Some(Shard::Polynomials)) {
        return Some(Shard::Polynomials);
    }
    let named = named_shard(op.sympy);
    match source.owner {
        Some(
            owner @ (Shard::Integrals
            | Shard::Simplify
            | Shard::Solvers
            | Shard::Series
            | Shard::Matrices),
        ) if (owner as usize) < named as usize => Some(owner),
        _ => Some(named),
    }
}

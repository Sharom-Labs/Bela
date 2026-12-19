//! Typed portions of PO3 source record assembly.
//! Generator batches are callback-free; the header retains live hash/setter
//! boundaries. Host packets stay private to this owner. Mathematical element
//! hashes are computed here; adapters validate and publish the records.
use crate::payload::{Attempt, CapabilitySpec};

pub static RING_PREFIX: CapabilitySpec = CapabilitySpec {
    key: "polys.po3.assemble_ring_prefix",
    native: |_, _, _| Ok(Attempt::Declined),
};

/// Arguments and source insertion order for the non-hashing header fields.
/// These names also define the portable source-program continuation.
pub const HEADER_FIELDS: &[(&str, usize)] =
    &[("symbols", 2), ("ngens", 3), ("domain", 4), ("order", 5)];

pub static ALIASES: CapabilitySpec = CapabilitySpec {
    key: "polys.po3.publish_aliases",
    native: |_, _, _| Ok(Attempt::Declined),
};

/// Source fields used for generator-name publication. This is structural
/// adapter materialization, not a second symbol or polynomial algorithm.
pub const ALIAS_FIELDS: (&str, &str, &str) = ("symbols", "gens", "name");
pub const ALIAS_CLASS: &str = "Symbol";

pub static GENERATORS: CapabilitySpec = CapabilitySpec {
    key: "polys.po3.assemble_generators",
    native: |_, _, _| Ok(Attempt::Declined),
};

/// Build the source monomial keys and cached element hashes. Duplicate hashes
/// would permit equality callbacks during set construction, so decline them.
pub fn generator_plan(
    n: usize,
    coefficient_hash: i64,
    parent_hash: i64,
) -> Option<(Vec<Option<Vec<i64>>>, Vec<i64>)> {
    let mut keys = Vec::new();
    keys.try_reserve_exact(n).ok()?;
    let mut hashes = Vec::new();
    hashes.try_reserve_exact(n).ok()?;
    let mut unique = std::collections::HashSet::new();
    for i in 0..n {
        let mut key = Vec::new();
        key.try_reserve_exact(n).ok()?;
        key.resize(n, 0i64);
        key[i] = 1;
        let monomial_hash = bela_core::python_hash::tuple_hash_values(key.iter().copied());
        let term_hash =
            bela_core::python_hash::tuple_hash_values([monomial_hash, coefficient_hash]);
        let hash = bela_core::python_hash::tuple_hash_values([
            parent_hash,
            singleton_frozenset_hash(term_hash),
        ]);
        if !unique.insert(hash) {
            return None;
        }
        hashes.push(hash);
        keys.push(Some(key));
    }
    Some((keys, hashes))
}

/// Plan for the definition-only integer-domain getset. Its coefficient is
/// mathematical one; keep that coefficient/hash policy in the polys owner.
pub fn integer_generator_plan(
    n: usize,
    parent_hash: i64,
) -> Option<(std::borrow::Cow<'static, [Option<Vec<i64>>]>, Vec<i64>)> {
    use std::{borrow::Cow, sync::OnceLock};
    // Fixed mathematical basis tables, not cached parents, symbols, runtime
    // containers or source field snapshots. Only the coefficient-one term
    // hashes are fixed: each call still uses the current source parent hash.
    struct Basis {
        keys: Vec<Option<Vec<i64>>>,
        terms: Vec<i64>,
    }
    static BASIS: [OnceLock<Basis>; 16] = [const { OnceLock::new() }; 16];
    if n == 0 {
        return Some((Cow::Borrowed(&[]), vec![]));
    }
    let Some(cell) = BASIS.get(n - 1) else {
        return generator_plan(n, 1, parent_hash).map(|(keys, hashes)| (Cow::Owned(keys), hashes));
    };
    if cell.get().is_none() {
        let mut basis = Basis { keys: Vec::new(), terms: Vec::new() };
        basis.keys.try_reserve_exact(n).ok()?;
        basis.terms.try_reserve_exact(n).ok()?;
        for i in 0..n {
            let mut key = Vec::new();
            key.try_reserve_exact(n).ok()?;
            key.resize(n, 0);
            key[i] = 1;
            let monomial = bela_core::python_hash::tuple_hash_values(key.iter().copied());
            let term = bela_core::python_hash::tuple_hash_values([monomial, 1]);
            basis.terms.push(singleton_frozenset_hash(term));
            basis.keys.push(Some(key));
        }
        // A competing initializer can only build the same immutable table.
        let _ = cell.set(basis);
    }
    let basis = cell.get()?;
    let mut hashes = Vec::new();
    hashes.try_reserve_exact(n).ok()?;
    for &term in &basis.terms {
        let hash = bela_core::python_hash::tuple_hash_values([parent_hash, term]);
        if hashes.contains(&hash) { return None }
        hashes.push(hash);
    }
    Some((Cow::Borrowed(&basis.keys), hashes))
}

/// Optional publication of an already computed sparse integer polynomial.
/// Choosing and validating its source parent remains the owner's policy.
pub static SPARSE_INTEGER: CapabilitySpec = CapabilitySpec {
    key: "polys.po3.publish_sparse_integer",
    native: |_, _, _| Ok(Attempt::Declined),
};

pub static SPARSE_PARENT_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &crate::ops::polys::ring_general14::CLASS,
        ordinary_fields: &["dtype"],
        none_members: &[],
        forbidden_members: &[],
        instance_required: &["dtype"],
        instance_excludes: &[],
        methods: &[],
        getters: &[],
        builtin_members: &[],
        super_init: None,
    };

/// Full sequential source materialization; a partially completed generator
/// phase returns its already-read first coefficient to the portable owner.
pub static RING: CapabilitySpec = CapabilitySpec {
    key: "polys.po3.assemble_ring",
    native: |_, _, _| Ok(Attempt::Declined),
};

pub fn assembly_arity(value: &crate::Value) -> usize {
    use num_traits::ToPrimitive;
    let crate::Value::Int(n) = value else {
        unreachable!("native assembly arity")
    };
    n.to_big()
        .to_usize()
        .expect("native assembly arity fits usize")
}

/// CPython's frozenset hash for one already-hashed term. No table or Value
/// payload is needed: a generator has exactly one (monomial, coefficient) pair.
fn singleton_frozenset_hash(term: i64) -> i64 {
    let h = term as u64;
    let mut hash = ((h ^ 89869747) ^ (h << 16)).wrapping_mul(3644798167);
    hash ^= 2u64.wrapping_mul(1927868237);
    hash ^= (hash >> 11) ^ (hash >> 25);
    hash = hash.wrapping_mul(69069).wrapping_add(907133923);
    if hash == u64::MAX { 590923713 } else { hash as i64 }
}

/// Hash lanes of the exact source header tuple, in its source order. Runtime
/// adapters must still execute each potentially user-defined member hash.
pub fn header_hash(hashes: [i64; 5]) -> i64 {
    bela_core::python_hash::tuple_hash_values(hashes)
}

pub static LEX_ORDER_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &crate::ops::polys::order_object15::LEX_CLASS,
        ordinary_fields: &[],
        none_members: &[],
        forbidden_members: &[],
        instance_required: &[],
        instance_excludes: &[],
        methods: &[("__hash__", &crate::ops::polys::order_object15::MONOMIALORDER_DUNDER_HASH),
            ("__call__", &crate::ops::polys::order_object15::LEXORDER_DUNDER_CALL)],
        getters: &[],
        builtin_members: &[("__class__", "object")],
        super_init: None,
    };

/// Whole fresh integer constructor prefix through leading_expv. Aliases stay
/// outside: arbitrary symbol-name getters and collisions remain live boundaries.
pub static INTEGER_PREFIX_PROTOCOL: crate::object::record_protocol::Protocol =
    crate::object::record_protocol::Protocol {
        class: &crate::ops::polys::ring_general14::CLASS,
        ordinary_fields: &["_hash_tuple", "_hash", "symbols", "ngens", "domain", "order", "dtype", "zero_monom", "gens", "_gens_set", "_one", "monomial_mul", "monomial_pow", "monomial_mulpow", "monomial_ldiv", "monomial_div", "monomial_lcm", "monomial_gcd", "leading_expv"],
        none_members: &[], forbidden_members: &["__del__"], instance_required: &[],
        instance_excludes: &[],
        methods: &[("_gens", &crate::ops::polys::ring_general14::POLYRING_GENS), ("monomial_basis", &crate::ops::polys::ring_general14::POLYRING_MONOMIAL_BASIS), ("__hash__", &crate::ops::polys::ring_general14::POLYRING_DUNDER_HASH)],
        getters: &[("zero", &crate::ops::slim_po3_properties::ZERO)],
        builtin_members: &[], super_init: None,
    };

/// Hash implementation of the native domain view. A source adapter supplies
/// the stable wire-kind spelling, not a mutable class name or binding.
pub fn declared_domain_hash(kind: &str, domain: &bela_polys::domain::Dom) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    kind.hash(&mut hash);
    domain.hash(&mut hash);
    hash.finish() >> 2
}

/// Immutable mathematical ZZ hash, used only after the adapter proves the
/// declared native hash slot and the exact, unadopted integer definition.
pub fn integer_domain_hash() -> i64 {
    static HASH: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *HASH.get_or_init(|| declared_domain_hash("ZZ", &bela_polys::domain::Dom::ZZ)) as i64
}

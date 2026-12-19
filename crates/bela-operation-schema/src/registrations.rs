//! Shared compatibility registrations never authorize native rewrites.
//! Historical rows remain unclassified; contributions declare their conditions.

use crate::Evidence;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationConditions {
    Unclassified,
    Pending,
    Classified(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Registration {
    pub contribution: Option<&'static str>,
    pub side_conditions: RegistrationConditions,
    /// `None` is unverified; it is not part of the pilot result enum.
    pub evidence: Option<Evidence>,
    pub group: &'static str,
    pub slot: usize,
    pub name: &'static str,
    pub qualified: &'static str,
    pub receiver: Option<&'static str>,
}

// Declaration order is free, except that legacy groups install in the order
// of their first rows: `installation_order` derives the loader's order from
// the coordinates, so parallel row additions merge as a union (see
// .gitattributes). The group and slot are typed-adapter coordinates, not a
// fallback lookup by public name.
macro_rules! conditions {
    (Pending) => {
        $crate::RegistrationConditions::Pending
    };
    (Classified($description:literal)) => {
        $crate::RegistrationConditions::Classified($description)
    };
}

macro_rules! registration_evidence {
    (Unverified) => {
        None
    };
    ($level:ident) => {
        Some($crate::Evidence::$level)
    };
}

macro_rules! contribution {
    () => { (None, $crate::RegistrationConditions::Unclassified, Some($crate::Evidence::Unsupported)) };
    (Classified($description:literal), Unverified) => {
        (None, conditions!(Classified($description)), None)
    };
    ($id:literal, $condition:ident $(($description:literal))?, $level:ident) => {
        (Some($id), conditions!($condition $(($description))?), registration_evidence!($level))
    };
}

macro_rules! collect {
    ($(($group:literal, $slot:literal, $name:literal, $qualified:literal $(, $receiver:literal)? $(; $($id:literal,)? $condition:ident $(($description:literal))?, $level:ident)?)),* $(,)?) => {
        pub const ROWS: &[Registration] = &[$({
            let (contribution, side_conditions, evidence) =
                contribution!($($($id,)? $condition $(($description))?, $level)?);
            Registration {
                contribution, side_conditions, evidence,
                group: $group, slot: $slot, name: $name, qualified: $qualified,
                receiver: [$(Some($receiver),)? None][0],
            }
        }),*];
    };
}
mod polys {
    use super::Registration;
    include!("polynomial_rows.rs");
}
mod integrals {
    use super::Registration;
    include!("integral_rows.rs");
}
mod simplify {
    use super::Registration;
    include!("simplify_rows.rs");
}
pub use integrals::ROWS as INTEGRAL_REGISTRATIONS;
pub use polys::ROWS as POLYNOMIAL_REGISTRATIONS;
pub use simplify::ROWS as SIMPLIFY_REGISTRATIONS;

mod solvers {
    use super::Registration;
    include!("solver_rows.rs");
}
mod series {
    use super::Registration;
    include!("series_rows.rs");
}
mod matrices {
    use super::Registration;
    include!("matrix_rows.rs");
}

mod core {
    use super::Registration;
    include!("core_rows.rs");
}
mod functions {
    use super::Registration;
    include!("functions_rows.rs");
}
mod physics {
    use super::Registration;
    include!("physics_rows.rs");
}
mod sets {
    use super::Registration;
    include!("sets_rows.rs");
}
mod combinatorics {
    use super::Registration;
    include!("combinatorics_rows.rs");
}
mod printing {
    use super::Registration;
    include!("printing_rows.rs");
}
mod assumptions {
    use super::Registration;
    include!("assumptions_rows.rs");
}
mod geometry {
    use super::Registration;
    include!("geometry_rows.rs");
}
mod tensor_vector {
    use super::Registration;
    include!("tensor_vector_rows.rs");
}
mod discrete {
    use super::Registration;
    include!("discrete_rows.rs");
}
mod infrastructure {
    use super::Registration;
    include!("infrastructure_rows.rs");
}
mod runtime {
    use super::Registration;
    include!("runtime_rows.rs");
}
mod statistics {
    use super::Registration;
    include!("statistics_rows.rs");
}
mod poly_internals {
    use super::Registration;
    include!("poly_internals_rows.rs");
}
mod other {
    use super::Registration;
    include!("other_rows.rs");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Shard {
    Polynomials,
    Integrals,
    Simplify,
    Solvers,
    Series,
    Matrices,
    Core,
    Functions,
    Physics,
    Sets,
    Combinatorics,
    Printing,
    Assumptions,
    Geometry,
    TensorVector,
    Discrete,
    Infrastructure,
    Runtime,
    Statistics,
    PolyInternals,
    Other,
}
impl Shard {
    pub const ALL: [Self; 21] = [
        Self::Polynomials,
        Self::Integrals,
        Self::Simplify,
        Self::Solvers,
        Self::Series,
        Self::Matrices,
        Self::Core,
        Self::Functions,
        Self::Physics,
        Self::Sets,
        Self::Combinatorics,
        Self::Printing,
        Self::Assumptions,
        Self::Geometry,
        Self::TensorVector,
        Self::Discrete,
        Self::Infrastructure,
        Self::Runtime,
        Self::Statistics,
        Self::PolyInternals,
        Self::Other,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Polynomials => "polynomials",
            Self::Integrals => "integrals",
            Self::Simplify => "simplify",
            Self::Solvers => "solvers",
            Self::Series => "series",
            Self::Matrices => "matrices",
            Self::Core => "core",
            Self::Functions => "functions",
            Self::Physics => "physics",
            Self::Sets => "sets",
            Self::Combinatorics => "combinatorics",
            Self::Printing => "printing",
            Self::Assumptions => "assumptions",
            Self::Geometry => "geometry",
            Self::TensorVector => "tensor-vector",
            Self::Discrete => "discrete",
            Self::Infrastructure => "infrastructure",
            Self::Runtime => "runtime",
            Self::Statistics => "statistics",
            Self::PolyInternals => "poly-internals",
            Self::Other => "other",
        }
    }
    pub const fn is_promoted(self) -> bool {
        matches!(
            self,
            Self::Polynomials
                | Self::Integrals
                | Self::Simplify
                | Self::Solvers
                | Self::Series
                | Self::Matrices
                | Self::Core
                | Self::Functions
                | Self::Physics
                | Self::Sets
                | Self::Combinatorics
                | Self::Printing
                | Self::Assumptions
                | Self::Geometry
                | Self::TensorVector
                | Self::Discrete
                | Self::Infrastructure
                | Self::Runtime
                | Self::Statistics
                | Self::PolyInternals
                | Self::Other
        )
    }
    pub const fn status(self) -> &'static str {
        if self.is_promoted() {
            "generated_with_rollback"
        } else {
            "shadow"
        }
    }
    /// This shard's rows in installation order.
    pub fn installed(self) -> Vec<&'static Registration> {
        installation_order(self.rows())
    }
    /// This shard's rows in declaration order. Only the order of legacy
    /// groups' first rows carries meaning.
    pub const fn rows(self) -> &'static [Registration] {
        match self {
            Self::Polynomials => POLYNOMIAL_REGISTRATIONS,
            Self::Integrals => INTEGRAL_REGISTRATIONS,
            Self::Simplify => SIMPLIFY_REGISTRATIONS,
            Self::Solvers => solvers::ROWS,
            Self::Series => series::ROWS,
            Self::Matrices => matrices::ROWS,
            Self::Core => core::ROWS,
            Self::Functions => functions::ROWS,
            Self::Physics => physics::ROWS,
            Self::Sets => sets::ROWS,
            Self::Combinatorics => combinatorics::ROWS,
            Self::Printing => printing::ROWS,
            Self::Assumptions => assumptions::ROWS,
            Self::Geometry => geometry::ROWS,
            Self::TensorVector => tensor_vector::ROWS,
            Self::Discrete => discrete::ROWS,
            Self::Infrastructure => infrastructure::ROWS,
            Self::Runtime => runtime::ROWS,
            Self::Statistics => statistics::ROWS,
            Self::PolyInternals => poly_internals::ROWS,
            Self::Other => other::ROWS,
        }
    }
}

/// A handwritten legacy group, `area::GROUP_<n>`, as opposed to a
/// discovered module group.
fn is_legacy(group: &str) -> bool {
    group.split_once("::GROUP_").is_some_and(|(area, n)| {
        !area.is_empty()
            && area.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// Rows in the native loader's installation order: legacy groups first, in
/// order of their first declaration, then discovered groups in lexical
/// order, and each group's slots in ascending order.
pub fn installation_order(rows: &[Registration]) -> Vec<&Registration> {
    let mut legacy: Vec<&str> = Vec::new();
    for row in rows {
        if is_legacy(row.group) && !legacy.contains(&row.group) {
            legacy.push(row.group);
        }
    }
    let mut ordered: Vec<_> = rows.iter().collect();
    ordered.sort_by_key(|r| match legacy.iter().position(|g| *g == r.group) {
        Some(rank) => (0, rank, "", r.slot),
        None => (1, 0, r.group, r.slot),
    });
    ordered
}

pub(crate) fn manifest_rows(
    owner: &str,
    status: &str,
    declarations: &[Registration],
) -> Result<Vec<serde_json::Value>, String> {
    use std::collections::BTreeSet;
    let mut keys = BTreeSet::new();
    let mut rows: Vec<_> = installation_order(declarations)
        .into_iter()
        .enumerate()
        .collect();
    rows.sort_unstable_by_key(|(_, r)| (r.group, r.slot));
    rows.into_iter()
        .map(|(i, r)| {
            if !keys.insert((r.group, r.slot)) || [r.group, r.name, r.qualified].contains(&"") {
                return Err(format!("invalid {owner} registration: {r:?}"));
            }
            Ok(serde_json::json!({
                "status": status, "classification": match (r.contribution, r.side_conditions) {
                    (Some(_), _) => "contributed",
                    (None, RegistrationConditions::Classified(_)) => "classified",
                    _ => "legacy/unclassified",
                }, "owner_lane": owner,
                "install_order": i, "group": r.group, "slot": r.slot,
                "name": r.name, "legacy_registration": r.qualified, "receiver": r.receiver,
                "lookup_keys": [r.name, r.qualified],
                "side_conditions": match r.side_conditions {
                    RegistrationConditions::Unclassified => "unclassified",
                    RegistrationConditions::Pending => "pending",
                    RegistrationConditions::Classified(description) => description,
                },
                "contribution": r.contribution,
                "unknown_conditions": "no_rewrite", "evidence_level": r.evidence.map_or("unverified", Evidence::level),
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests;

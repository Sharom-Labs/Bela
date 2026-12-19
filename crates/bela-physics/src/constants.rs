//! Offline CODATA catalogue. Decimal strings preserve the published precision.

use std::sync::OnceLock;

pub const DEFAULT_EDITION: &str = "2022";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalConstant {
    pub name: &'static str,
    /// Includes `...` when CODATA prints only a prefix of an exact value.
    pub value: &'static str,
    /// Absolute standard uncertainty in `unit`; `"0"` when exact.
    pub standard_uncertainty: &'static str,
    /// Original CODATA notation; empty for dimensionless quantities.
    pub unit: &'static str,
    pub exact: bool,
    pub defined: bool,
    pub truncated: bool,
}

/// The complete table for an explicit edition. Unknown editions return `None`.
pub fn edition(year: &str) -> Option<&'static [PhysicalConstant]> {
    static CODATA_2022: OnceLock<Vec<PhysicalConstant>> = OnceLock::new();
    match year {
        "2022" => Some(CODATA_2022.get_or_init(|| {
            include_str!("../data/codata/2022.tsv")
                .lines()
                .map(|line| {
                    let fields: Vec<_> = line.split('\t').collect();
                    let [
                        name,
                        value,
                        standard_uncertainty,
                        unit,
                        exact,
                        defined,
                        truncated,
                    ] = fields[..]
                    else {
                        unreachable!("invalid generated CODATA row");
                    };
                    PhysicalConstant {
                        name,
                        value,
                        standard_uncertainty,
                        unit,
                        exact: exact == "1",
                        defined: defined == "1",
                        truncated: truncated == "1",
                    }
                })
                .collect()
        })),
        _ => None,
    }
}

/// Full names are ASCII-case-insensitive; aliases are case-sensitive, as in SI.
pub fn lookup(year: &str, name: &str) -> Option<&'static PhysicalConstant> {
    let name = match name.trim() {
        "c" => "speed of light in vacuum",
        "h" => "Planck constant",
        "hbar" | "ℏ" => "reduced Planck constant",
        "e" => "elementary charge",
        "k_B" => "Boltzmann constant",
        "N_A" => "Avogadro constant",
        "delta_nu_Cs" => "hyperfine transition frequency of Cs-133",
        "K_cd" => "luminous efficacy",
        "alpha" | "α" => "fine-structure constant",
        "G" => "Newtonian constant of gravitation",
        name => name,
    };
    edition(year)?
        .iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(name))
}

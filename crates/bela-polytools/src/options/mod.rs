//! SymPy's polynomial options (`polyoptions.Options`) as the constructors
//! use them: the generators and their order (`sort`, `wrt`), the domain or
//! how to construct one (`field`, `composite`, `extension=True`), and which
//! factors are coefficients (`greedy`, the domain's elements). The
//! constructors over them are `_dict_from_expr`, `construct_domain` and
//! `_poly_from_expr`/`_parallel_poly_from_expr`.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod algebraic;
pub mod construct;
mod domain;
pub(crate) use construct::{clear_memo, not_a_coeff};
pub use domain::domain_from_name;

use bela_polys::domain::Dom;

use crate::bridge::CoeffMode;
use crate::expr::Expr;

/// The options of `Poly` and the polynomial functions that shape the
/// polynomials they build.
#[derive(Clone, Debug)]
pub struct PolyOpts {
    pub gens: Vec<Expr>,
    pub domain: Option<Dom>,
    pub field: bool,
    pub composite: Option<bool>,
    /// `extension=True`: algebraic coefficients make an algebraic field.
    /// (A given extension is already the `domain`.)
    pub extension: bool,
    pub greedy: Option<bool>,
    pub expand: bool,
    /// `sort='x > y'`: the generator names ranked first, in order.
    pub sort: Vec<String>,
    /// `wrt`: the generators (by name) put first.
    pub wrt: Vec<String>,
    /// `factor`'s `fraction` (`together(expr, fraction=...)` first).
    pub fraction: bool,
}

impl Default for PolyOpts {
    fn default() -> Self {
        PolyOpts {
            gens: vec![],
            domain: None,
            field: false,
            composite: None,
            extension: false,
            greedy: None,
            expand: true,
            sort: vec![],
            wrt: vec![],
            fraction: true,
        }
    }
}

impl PolyOpts {
    /// Whether these are the default options (no generators, domain or
    /// other choice given).
    pub(crate) fn is_default(&self) -> bool {
        self.gens.is_empty() && self.is_default_but_gens()
    }

    /// Whether these are the default options, apart from the generators.
    pub(crate) fn is_default_but_gens(&self) -> bool {
        let d = PolyOpts::default();
        self.domain.is_none()
            && self.field == d.field
            && self.composite.is_none()
            && self.extension == d.extension
            && self.greedy.is_none()
            && self.expand == d.expand
            && self.sort.is_empty()
            && self.wrt.is_empty()
            && self.fraction == d.fraction
    }

    /// The default options with the generators `gens`.
    pub fn with_gens(gens: &[Expr]) -> PolyOpts {
        PolyOpts {
            gens: gens.to_vec(),
            ..PolyOpts::default()
        }
    }

    /// `_is_coeff` of `_parallel_dict_from_expr_no_gens`.
    pub fn coeff_mode(&self) -> CoeffMode {
        if let Some(k) = &self.domain {
            CoeffMode::Domain(k.clone())
        } else if self.extension {
            CoeffMode::Algebraic
        } else if self.greedy == Some(false) {
            CoeffMode::Number
        } else {
            CoeffMode::Greedy
        }
    }
}

/// `_sort_gens`' key: `(rank, name, index)`, the name and index from
/// `^(.*?)(\d*)$` (multiline); `wrt` names first, then the `sort` names.
pub fn gen_order_key(
    s: &str,
    wrt: &[String],
    sort: &[String],
) -> (i64, String, num_bigint::BigInt) {
    if let Some(i) = wrt.iter().position(|w| w == s) {
        return (i as i64 - wrt.len() as i64, s.to_string(), 0.into());
    }
    let line = s.split('\n').next().unwrap_or("");
    let digits = line.chars().rev().take_while(char::is_ascii_digit).count();
    let (name, index) = line.split_at(line.len() - digits);
    let index = index.parse().unwrap_or_else(|_| 0.into());
    let rank = match sort.iter().position(|g| g == name) {
        Some(i) => i as i64 + 1,
        None => crate::poly::gens_order(name).unwrap_or(1000),
    };
    (rank, name.to_string(), index)
}

//! `str` and `srepr` of the vector classes, as their `_sympystr` and
//! `_sympyrepr` methods (and SymPy's `StrPrinter` and `ReprPrinter` for
//! the rest) print them.

use super::{class, index_of, sys_name, sys_names, sys_sympy_args};
use crate::display::{ReprPrinter, StrPrinter};
use crate::expr::{Compound, Expr, Node};
use crate::order::{ordered_terms, sort_factors};

/// The terms of a sum of vectors or dyadics in the order SymPy's
/// `as_ordered_terms` gives them: that of the sum with the products as
/// `Mul`s of their factors.
pub fn basis_ordered_terms(e: &Expr) -> Vec<Expr> {
    crate::ext::native_vector::ordered_terms(e).unwrap_or_else(|| structural_ordered_terms(e))
}

/// Registry-independent native fallback; also shared by the owner.
pub fn structural_ordered_terms(e: &Expr) -> Vec<Expr> {
    let c = e.context();
    let natives: Vec<Expr> = e
        .args()
        .iter()
        .map(|t| match class(t) {
            Some(Compound::VectorMul | Compound::DyadicMul) => c.raw_mul(t.args().to_vec()),
            _ => t.clone(),
        })
        .collect();
    let sum = c.raw_add(natives.clone());
    ordered_terms(&sum)
        .iter()
        .map(|n| {
            let i = natives.iter().position(|m| m == n).expect("a term");
            e.args()[i].clone()
        })
        .collect()
}

/// The factors of a product of a scalar and a base vector or dyadic in
/// `as_ordered_factors` order.
pub fn basis_ordered_factors(e: &Expr) -> Vec<Expr> {
    crate::ext::native_vector::ordered_factors(e).unwrap_or_else(|| structural_ordered_factors(e))
}

/// Registry-independent native fallback; also shared by the owner.
pub fn structural_ordered_factors(e: &Expr) -> Vec<Expr> {
    let mut f = e.args().to_vec();
    sort_factors(&mut f);
    f
}

/// The base-vector or scalar name of a base vector or scalar.
fn base_name(e: &Expr, vector: bool) -> String {
    let sys = &e.args()[1];
    let (vectors, variables) = sys_names(sys);
    let names = if vector { vectors } else { variables };
    format!("{}.{}", sys_name(sys), names[index_of(e)])
}

fn str_name(e: &Expr) -> String {
    match e.node() {
        Node::Str(s) => s.to_string(),
        _ => String::new(),
    }
}

impl StrPrinter<'_> {
    /// `str` of a vector node.
    pub(crate) fn print_vector(&mut self, e: &Expr, k: Compound) -> String {
        let a = e.args();
        match k {
            Compound::CoordSys3D => sys_name(e).to_string(),
            Compound::BaseScalar => base_name(e, false),
            Compound::BaseVector => base_name(e, true),
            Compound::VectorZero | Compound::DyadicZero => "0".into(),
            Compound::Del => "delop".into(),
            Compound::Point => str_name(&a[0]),
            Compound::BaseDyadic => format!("({}|{})", self.print(&a[0]), self.print(&a[1])),
            // The sums and products need the vector subsystem (components).
            Compound::VectorMul
            | Compound::DyadicMul
            | Compound::VectorAdd
            | Compound::DyadicAdd => {
                crate::ext::native_vector::str_basis(e, k, &mut |x| self.print(x))
            }
            _ => {
                let args: Vec<String> = a.iter().map(|x| self.print(x)).collect();
                format!("{}({})", k.name(), args.join(", "))
            }
        }
    }
}

impl ReprPrinter<'_> {
    /// `srepr` of a vector node.
    pub(crate) fn repr_vector(&mut self, e: &Expr, k: Compound) -> String {
        match k {
            Compound::BaseScalar => base_name(e, false),
            Compound::BaseVector => {
                let sys = &e.args()[1];
                let name = sys_names(sys).0[index_of(e)];
                format!("{}.{name}", self.repr(sys))
            }
            Compound::CoordSys3D => format!("CoordSys3D({})", self.reprs(sys_sympy_args(e))),
            Compound::VectorAdd | Compound::DyadicAdd => {
                format!("{}({})", k.name(), self.reprs(&basis_ordered_terms(e)))
            }
            Compound::VectorMul | Compound::DyadicMul => {
                format!("{}({})", k.name(), self.reprs(&basis_ordered_factors(e)))
            }
            _ => format!("{}({})", k.name(), self.reprs(e.args())),
        }
    }
}

//! Python set ordering of the relational atoms replaced by Boolean dummies.
use super::is_relational;
use crate::Expr;
use crate::order::{ordered, sympy_args};
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolalgRelationalAtomsContextInternal {
    /// `expr.atoms(Relational)` in its Python set-table (and pop) order.
    fn relational_atoms(&self, e: &Expr) -> Vec<Expr>;
    fn relational_atom_set(&self, e: &Expr, extra: Option<&Expr>) -> Vec<Expr>;
}

impl BoolalgRelationalAtomsContextInternal for crate::Context {
    fn relational_atoms(&self, e: &Expr) -> Vec<Expr> {
        self.relational_atom_set(e, None)
    }
    fn relational_atom_set(&self, e: &Expr, extra: Option<&Expr>) -> Vec<Expr> {
        use crate::python_hash::py_set_union_order_by;
        use crate::python_hash::structural_hash;
        // Basic.atoms uses preorder: _argset when present, public args otherwise.
        let atoms = |root: &Expr| {
            let mut out = vec![];
            let mut stack = vec![root.clone()];
            let mut seen = crate::hash::ExprSet::default();
            while let Some(node) = stack.pop() {
                if !seen.insert(node.clone()) {
                    continue;
                }
                if is_relational(&node) {
                    out.push(node.clone());
                }
                let args = node.boolean_argset().unwrap_or_else(|| sympy_args(&node));
                stack.extend(args.into_iter().rev());
            }
            out
        };
        let mut values = atoms(e);
        let others = extra.map(atoms).unwrap_or_default();
        let hashed = |values: &[Expr]| {
            values
                .iter()
                .map(|e| structural_hash(e).map(|hash| (e.clone(), hash)))
                .collect::<Option<Vec<_>>>()
        };
        if let (Some(values), Some(others)) = (hashed(&values), hashed(&others)) {
            return py_set_union_order_by(values, others, |(_, hash)| *hash)
                .into_iter()
                .map(|(e, _)| e)
                .collect();
        }
        // Standalone Rust has no host's salted string-hash primitive.
        for other in others {
            if !values.contains(&other) {
                values.push(other);
            }
        }
        ordered(&mut values);
        values
    }
}

//! Legacy canonical-basis and transformation APIs, retained by SymPy.
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Node, Result};
use bela_core::matrix_node as immutable;
use bela_matrices::expressions as me;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnitsDimensionSystemLegacyContext {
    fn unit_list_canonical_dimensions(&self, system: &Expr) -> Result<Vec<Expr>>;
    fn unit_dimension_canonical_vector(&self, system: &Expr, dimension: &Expr) -> Result<Expr>;
    fn unit_canonical_transform(&self, system: &Expr, inverse: bool) -> Result<Expr>;
    fn unit_dimension_vector(&self, system: &Expr, dimension: &Expr) -> Result<Expr>;
    fn unit_print_dimension_base(&self, system: &Expr, dimension: &Expr) -> Result<Expr>;
}

impl UnitsDimensionSystemLegacyContext for crate::Context {
    fn unit_list_canonical_dimensions(&self, system: &Expr) -> Result<Vec<Expr>> {
        let mut dims = vec![];
        for d in system.args()[0].args() {
            for (dim, _) in self.unit_dependencies_for_name(system, d)? {
                if !dims.contains(&dim) {
                    dims.push(dim);
                }
            }
        }
        dims.sort_by_key(crate::display::to_str);
        Ok(dims)
    }
    fn unit_dimension_canonical_vector(&self, system: &Expr, dimension: &Expr) -> Result<Expr> {
        let canonical = self.unit_list_canonical_dimensions(system)?;
        let deps = self.unit_dependencies_for_name(system, dimension)?;
        let values = canonical
            .iter()
            .map(|d| {
                deps.iter()
                    .find(|(k, _)| k == d)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| self.zero())
            })
            .collect();
        immutable::new(
            self,
            canonical.len(),
            usize::from(!canonical.is_empty()),
            values,
        )
    }
    fn unit_canonical_transform(&self, system: &Expr, inverse: bool) -> Result<Expr> {
        let mut base = system.args()[0].args().to_vec();
        if base.is_empty() {
            return Err(Error::Type(
                "reduce() of empty iterable with no initial value".into(),
            ));
        }
        if !inverse {
            base.sort_by_key(crate::display::to_str);
        }
        let columns = base
            .iter()
            .map(|d| {
                self.unit_dimension_canonical_vector(system, d)
                    .and_then(|v| immutable::to_matrix(&v))
            })
            .collect::<Result<Vec<_>>>()?;
        let rows = columns[0].rows;
        let cols = columns.iter().map(|c| c.cols).sum();
        let data = (0..rows)
            .flat_map(|i| columns.iter().flat_map(move |c| c.row(i).to_vec()))
            .collect();
        let matrix = immutable::from_matrix(self, &Matrix::new(rows, cols, data));
        if inverse {
            Ok(matrix)
        } else {
            me::doit::inverse(&matrix)
        }
    }
    fn unit_dimension_vector(&self, system: &Expr, dimension: &Expr) -> Result<Expr> {
        me::ops::binary(
            me::ops::Op::Mul,
            &self.unit_canonical_transform(system, false)?,
            &self.unit_dimension_canonical_vector(system, dimension)?,
        )?
        .ok_or_else(|| Error::Type("invalid dimensional vector".into()))
    }
    fn unit_print_dimension_base(&self, system: &Expr, dimension: &Expr) -> Result<Expr> {
        let v = immutable::to_matrix(&self.unit_dimension_vector(system, dimension)?)?;
        let mut result = self.one();
        for (d, p) in system.args()[0].args().iter().zip(v.data.iter()) {
            let Node::Compound(_, a) = d.node() else {
                unreachable!()
            };
            let symbol = if matches!(a[1].node(), Node::Symbol(_)) {
                &a[1]
            } else {
                &a[0]
            };
            result = self.mul([result, self.pow(symbol, p)?])?;
        }
        Ok(result)
    }
}

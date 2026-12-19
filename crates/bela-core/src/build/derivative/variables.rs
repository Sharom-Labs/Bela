use super::*;

impl Context {
    /// `e._diff_wrt`: whether one can differentiate with respect to `e`.
    pub fn diff_wrt(&self, e: &Expr) -> Result<bool> {
        if let Some(h) = crate::ext::head(e)
            && let Some(value) = crate::ext::family(h.family).diff_wrt(h)
        {
            return Ok(value);
        }
        Ok(match e.node() {
            Node::Symbol(_) | Node::Compound(Compound::BaseScalar, _) => true,
            // MatrixExpr symbols/elements and immutable MatrixBase instances
            // all advertise _diff_wrt, including constant explicit matrices.
            _ if crate::matrix_node::is_symbol_like(e) || crate::matrix_node::is_explicit(e) => {
                true
            }
            Node::Compound(Compound::Ext(h), _) if h.has(crate::ext::flags::DERIVATIVE) => true,
            Node::Apply(h, _) => h.is_undefined(),
            Node::Opaque(c, _) => c.has(crate::opaque::hooks::DIFF_WRT),
            Node::Compound(Compound::Derivative, a) => {
                self.diff_wrt(&a[0])? && is_derivative(&self.derivative_doit(e)?)
            }
            _ => false,
        })
    }

    /// `Derivative._sort_variable_count(vc)`: the `(variable, count)`
    /// pairs in canonical order, the counts of adjacent equal variables
    /// summed.
    pub fn derivative_sort_variable_count(
        &self,
        vc: Vec<(Expr, Expr)>,
    ) -> Result<Vec<(Expr, Expr)>> {
        self.sort_variable_count(vc)
    }

    /// `Derivative._sort_variable_count`: canonical order, keeping the order
    /// of variables that don't commute during differentiation.
    pub(super) fn sort_variable_count(&self, vc: Vec<VarCount>) -> Result<Vec<VarCount>> {
        if vc.len() <= 1 {
            return Ok(vc);
        }
        let d = self.dummy(None, &[], None)?;
        let n = vc.len();
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for i in 0..n {
            for j in 0..i {
                if self.block(&vc[j].0, &vc[i].0, false, &d)? {
                    edges.push((j, i));
                }
            }
        }
        // Ties are broken by the default order of the distinct variables.
        let mut distinct: Vec<Expr> = Vec::new();
        for (v, _) in &vc {
            if !distinct.contains(v) {
                distinct.push(v.clone());
            }
        }
        let mut keys = crate::order::SortKeys;
        distinct.sort_by_cached_key(|v| keys.key(v));
        let rank = |i: usize| distinct.iter().position(|v| *v == vc[i].0).unwrap();
        let order = topological_sort(n, edges, rank);
        let mut merged: Vec<VarCount> = Vec::new();
        for i in order {
            let (v, c) = vc[i].clone();
            if merged.last().is_some_and(|(mv, _)| *mv == v) {
                let (_, mc) = merged.pop().unwrap();
                merged.push((v, self.add_(vec![mc, c])));
            } else {
                merged.push((v, c));
            }
        }
        Ok(merged)
    }

    /// `_block(d, v, wrt)` of `_sort_variable_count`: whether `v` must not
    /// come before `d`.
    fn block(&self, d: &Expr, v: &Expr, wrt: bool, dummy: &Expr) -> Result<bool> {
        if d == v {
            return Ok(wrt);
        }
        if is_symbol(d) {
            return Ok(false);
        }
        if is_derivative(d) {
            for (k, _) in Self::variable_count(d) {
                if self.block(&k, v, true, dummy)? {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        if !wrt && is_applied_undef(d) {
            return Ok(false);
        }
        if is_symbol(v) {
            return Ok(self.free_symbols(d).contains(v));
        }
        if is_applied_undef(v) {
            let map: ExprMap<Expr> = [(v.clone(), dummy.clone())].into_iter().collect();
            return self.block(&self.xreplace_one(d, &map), dummy, false, dummy);
        }
        Ok(!self.free_symbols(d).is_disjoint(&self.free_symbols(v)))
    }
}

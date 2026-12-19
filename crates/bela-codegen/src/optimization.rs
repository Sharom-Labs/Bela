//! Optimization traversal independent of a calling runtime. Runtime objects,
//! comparisons and callbacks cross the protocol; ordering policy lives here.

pub trait Protocol {
    type Object: Clone;
    type Error;
    fn priority(&self, optimization: &Self::Object) -> Result<Self::Object, Self::Error>;
    fn less(&self, a: &Self::Object, b: &Self::Object) -> Result<bool, Self::Error>;
    fn apply(
        &self,
        optimization: &Self::Object,
        expression: &Self::Object,
    ) -> Result<Self::Object, Self::Error>;
    fn without_cost(&self, optimization: &Self::Object) -> Result<bool, Self::Error>;
    fn cheapest(
        &self,
        optimization: &Self::Object,
        old: &Self::Object,
        new: Self::Object,
    ) -> Result<Self::Object, Self::Error>;
}

pub fn optimize<P: Protocol>(
    p: &P,
    mut expression: P::Object,
    optimizations: impl IntoIterator<Item = Result<P::Object, P::Error>>,
) -> Result<P::Object, P::Error> {
    let mut opts = Vec::new();
    for optimization in optimizations {
        let optimization = optimization?;
        let priority = p.priority(&optimization)?;
        opts.push((optimization, priority));
    }
    // Preserve the source's stable descending sort, including its comparison
    // order and continuing the sort after retaining the first comparison error.
    let mut order: Vec<usize> = (0..opts.len()).collect();
    let mut error = None;
    order.sort_by(|&i, &j| {
        let (a, b) = (&opts[i].1, &opts[j].1);
        let compare = || -> Result<_, P::Error> {
            Ok(if p.less(b, a)? {
                std::cmp::Ordering::Less
            } else if p.less(a, b)? {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            })
        };
        compare().unwrap_or_else(|e| {
            error.get_or_insert(e);
            std::cmp::Ordering::Equal
        })
    });
    if let Some(error) = error {
        return Err(error);
    }
    for i in order {
        let optimization = &opts[i].0;
        let new = p.apply(optimization, &expression)?;
        expression = if p.without_cost(optimization)? {
            new
        } else {
            p.cheapest(optimization, &expression, new)?
        };
    }
    Ok(expression)
}

/// Structural part of `_matinv_predicate`; the runtime supplies the full-rank
/// assumption query only after all these shape tests have succeeded.
pub fn inverse_vector_argument(expression: &bela_core::Expr) -> Option<&bela_core::Expr> {
    use bela_matrices::MatClass;
    use bela_matrices::expressions::{class, shape};
    if class(expression) != Some(MatClass::MatMul) || expression.args().len() != 2 {
        return None;
    }
    let (left, right) = (&expression.args()[0], &expression.args()[1]);
    if class(left) != Some(MatClass::Inverse) {
        return None;
    }
    let (_, cols) = shape(right).ok()?;
    if !cols.is_one() {
        return None;
    }
    let argument = &left.args()[0];
    (class(argument) == Some(MatClass::MatrixSymbol)).then_some(argument)
}

pub fn matrix_solve(c: &bela_core::Context, expression: &bela_core::Expr) -> bela_core::Expr {
    bela_matrices::expressions::raw(
        c,
        bela_matrices::MatClass::MatrixSolve,
        vec![
            expression.args()[0].args()[0].clone(),
            expression.args()[1].clone(),
        ],
    )
}

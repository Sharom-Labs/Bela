//! Visit grammar productions in cost order, without precomputing a layer.
use bela_core::{Context, Error, Expr, Func};

#[derive(Clone, Copy)]
pub enum Unary {
    Square,
    Cube,
    Sin,
    Cos,
    Exp,
}

impl Unary {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "square" => Self::Square,
            "cube" => Self::Cube,
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "exp" => Self::Exp,
            _ => return None,
        })
    }

    fn trig(self) -> Option<Func> {
        match self {
            Self::Sin => Some(Func::Sin),
            Self::Cos => Some(Func::Cos),
            _ => None,
        }
    }

    fn apply(self, c: &Context, expr: &Expr) -> Result<Expr, Error> {
        match self {
            Self::Square | Self::Cube => c.pow(
                expr,
                &c.integer(if matches!(self, Self::Square) { 2 } else { 3 }),
            ),
            Self::Exp => c.func(Func::Exp, std::slice::from_ref(expr)),
            Self::Sin | Self::Cos => c.func(self.trig().unwrap(), std::slice::from_ref(expr)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Atom {
    pub expr: Expr,
    pub cost: usize,
    pub nonlinear: bool,
}

/// Returns false when the consumer has reached a budget.
pub(super) fn visit<E: From<Error>>(
    c: &Context,
    variables: &[Expr],
    frequency: &Expr,
    max_size: usize,
    unary: &[Unary],
    mut visit: impl FnMut(&Atom) -> Result<bool, E>,
) -> Result<(), E> {
    let mut layers = vec![
        vec![],
        variables
            .iter()
            .cloned()
            .map(|expr| Atom {
                expr,
                cost: 1,
                nonlinear: false,
            })
            .collect::<Vec<_>>(),
    ];
    for atom in &layers[1] {
        if !visit(atom)? {
            return Ok(());
        }
    }
    for cost in 2..=max_size {
        let mut layer = Vec::new();
        let mut offer = |expr, nonlinear| -> Result<bool, E> {
            let atom = Atom {
                expr,
                cost,
                nonlinear,
            };
            if !visit(&atom)? {
                return Ok(false);
            }
            layer.push(atom);
            Ok(true)
        };
        for &op in unary {
            for child in &layers[cost - 1] {
                if !offer(op.apply(c, &child.expr)?, child.nonlinear)? {
                    return Ok(());
                }
            }
            if cost >= 3
                && let Some(fun) = op.trig()
            {
                for child in &layers[cost - 2] {
                    if !child.nonlinear
                        && !offer(
                            c.func(fun, &[c.mul(vec![frequency.clone(), child.expr.clone()])?])?,
                            true,
                        )?
                    {
                        return Ok(());
                    }
                }
            }
        }
        let mut product = |left: &Atom, right: &Atom| -> Result<bool, E> {
            if left.nonlinear && right.nonlinear {
                return Ok(true);
            }
            offer(
                c.mul(vec![left.expr.clone(), right.expr.clone()])?,
                left.nonlinear || right.nonlinear,
            )
        };
        for left in 1..cost / 2 {
            for a in &layers[left] {
                for b in &layers[cost - 1 - left] {
                    if !product(a, b)? {
                        return Ok(());
                    }
                }
            }
        }
        if !cost.is_multiple_of(2) {
            let row = &layers[cost / 2];
            for (i, a) in row.iter().enumerate() {
                for b in &row[i..] {
                    if !product(a, b)? {
                        return Ok(());
                    }
                }
            }
        }
        layers.push(layer);
    }
    Ok(())
}

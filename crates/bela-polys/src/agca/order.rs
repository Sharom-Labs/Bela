//! Monomial orders of the old polynomial rings and their modules:
//! SymPy's `ProductOrder` (`build_product_order`) and `ModuleOrder`, as
//! sort keys.

use crate::orderings::{MonomialKey, MonomialOrder};

/// An order of `sympy.polys.orderings` as the old rings use it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Order {
    /// One of `lex`, `grlex`, ... on the whole monomial.
    Mono(MonomialOrder),
    /// `ProductOrder((O_1, l_1), ...)`: each order on the exponents at its
    /// positions, the keys compared in turn.
    Product(Vec<(Order, Vec<usize>)>),
}

impl Order {
    /// `order.is_global`: `None` for a product of global and local orders.
    pub fn is_global(&self) -> Option<bool> {
        match self {
            Order::Mono(o) => Some(o.is_global()),
            Order::Product(parts) => {
                let g: Vec<Option<bool>> = parts.iter().map(|(o, _)| o.is_global()).collect();
                if g.iter().all(|x| *x == Some(true)) {
                    Some(true)
                } else if g.iter().all(|x| *x == Some(false)) {
                    Some(false)
                } else {
                    None
                }
            }
        }
    }

    /// `str(order)`.
    pub fn name(&self) -> String {
        match self {
            Order::Mono(o) => o.name().to_string(),
            Order::Product(parts) => {
                let names: Vec<String> = parts.iter().map(|(o, _)| o.name()).collect();
                format!("ProductOrder({})", names.join(", "))
            }
        }
    }

    /// `build_product_order(((name, *gens), ...), gens)`: each order on the
    /// positions of its generators.
    pub fn product(parts: Vec<(MonomialOrder, Vec<usize>)>) -> Order {
        Order::Product(
            parts
                .into_iter()
                .map(|(o, idx)| (Order::Mono(o), idx))
                .collect(),
        )
    }

    /// `ModuleOrder(o1, o2, TOP)` for monomials `(i, e_1, ..., e_n)`: `o1`
    /// on the index and `o2` on the exponents, the exponents first for
    /// `TOP` ("term over position").
    pub fn module(o1: MonomialOrder, o2: &Order, n: usize, top: bool) -> Order {
        let index = (Order::Mono(o1), vec![0]);
        let exps = (o2.clone(), (1..=n).collect());
        Order::Product(if top {
            vec![exps, index]
        } else {
            vec![index, exps]
        })
    }

    /// The order's sort key of `monom`.
    pub fn key_of(&self, monom: &[usize]) -> Vec<i64> {
        match self {
            Order::Mono(o) => o.key(monom),
            Order::Product(parts) => {
                let mut key = vec![];
                for (o, idx) in parts {
                    let sub: Vec<usize> = idx.iter().map(|&i| monom[i]).collect();
                    key.extend(o.key_of(&sub));
                }
                key
            }
        }
    }
}

impl MonomialKey for Order {
    fn key(&self, monom: &[usize]) -> Vec<i64> {
        self.key_of(monom)
    }
}

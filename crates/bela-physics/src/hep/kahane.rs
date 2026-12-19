//! Kahane's algorithm for products of gamma matrices with contracted
//! Lorentz indices (J. Kahane, "Algorithm for Reducing Contracted Products
//! of gamma Matrices", J. Math. Phys. 9 (1968) 1732), as SymPy's
//! `kahane_simplify` implements it.
#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeMap;

use super::{Dirac, Gamma, plus, times};
use crate::matrix_data::Matrix;
use crate::{Error, Expr, Node, Result};
use bela_tensor::tens as tn;
use bela_tensor::tens::T;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HepKahaneContext {
    /// `kahane_simplify(expression)`.
    fn hep_kahane_simplify(&self, e: &Expr, d: Dirac<'_>) -> Result<Gamma>;
}

impl HepKahaneContext for crate::Context {
    fn hep_kahane_simplify(&self, e: &Expr, d: Dirac<'_>) -> Result<Gamma> {
        if matches!(e.node(), Node::Mul(_)) || tn::is_tensor(e) {
            return Ok(Gamma::Expr(e.clone()));
        }
        if tn::is(e, T::TensAdd) {
            let terms = e
                .args()
                .iter()
                .map(|a| match self.hep_kahane_simplify(a, d)? {
                    Gamma::Expr(x) => Ok(x),
                    Gamma::Matrix(m) => Ok(bela_core::matrix_node::from_matrix(self, &m)),
                })
                .collect::<Result<Vec<_>>>()?;
            return Ok(Gamma::Expr(tn::add::new(self, terms)?));
        }
        if !tn::is(e, T::TensMul) {
            return Err(Error::Assertion(String::new()));
        }
        for g in e.args() {
            if !tn::is_tensor(g) {
                return Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'component'",
                    crate::order::class_name(g)
                )));
            }
            if tn::component(g) != d.gamma {
                return Err(Error::Assertion(String::new()));
            }
        }
        let free = tn::expr::free(e)?;
        let indices = tn::expr::get_indices(e)?;
        let mut dum: Vec<(usize, usize)> = tn::expr::dum(e)?
            .into_iter()
            .filter(|&(p, _)| tn::index_type(&indices[p]) == d.lorentz)
            .collect();
        dum.sort();
        if dum.is_empty() {
            return Ok(Gamma::Expr(e.clone()));
        }
        let first = dum.iter().map(|&(a, b)| a.min(b)).min().unwrap_or(0);
        let total = free.len() + dum.len() * 2;
        let contractions = dum.len() as i64;
        let mut free_pos: Vec<Option<Expr>> = vec![None; total];
        let mut is_free = vec![false; total];
        for (index, pos) in &free {
            free_pos[*pos] = Some(index.clone());
            is_free[*pos] = true;
        }
        let ti = |i: usize| i as i64;
        let mut links: BTreeMap<i64, Vec<i64>> = (first..total).map(|i| (ti(i), vec![])).collect();
        let mut cum_sign: i64 = -1;
        let mut cum_sign_list: Vec<i64> = vec![0; total];
        let mut block_free = 0usize;
        let mut coeff: i64 = 1;
        let mut resulting: Vec<Vec<Expr>> = vec![vec![]];
        let mut connected = 1i64;
        for (i, &free_here) in is_free.iter().enumerate() {
            if i < first {
                continue;
            }
            let i = ti(i);
            if free_here {
                block_free += 1;
                if block_free > 1 {
                    links.entry(i - 1).or_default().push(i);
                    links.entry(i).or_default().push(i - 1);
                }
            } else {
                cum_sign *= if block_free % 2 == 1 { 1 } else { -1 };
                if block_free == 0 && i != ti(first) && cum_sign == -1 {
                    // Two consecutive dummies: virtual indices stand for a
                    // `gamma^0 gamma^0` inserted between them.
                    links.insert(-1 - i, vec![-i]);
                    links.insert(-i, vec![-1 - i]);
                }
                if links.contains_key(&(i - cum_sign)) {
                    if i != ti(first) {
                        links.entry(i).or_default().push(i - cum_sign);
                    }
                    // (Python indexes a negative position from the end.)
                    let at = i - cum_sign;
                    let at = if at < 0 { at + ti(total) } else { at };
                    if block_free != 0 && at < ti(total) && is_free[at as usize] {
                        links.entry(i - cum_sign).or_default().push(i);
                    }
                }
                block_free = 0;
            }
            cum_sign_list[i as usize] = cum_sign;
        }
        for &(p1, p2) in &dum {
            let (pos1, pos2) = (ti(p1), ti(p2));
            links.entry(pos1).or_default().push(pos2);
            links.entry(pos2).or_default().push(pos1);
            let mut l1 = pos1 + cum_sign_list[p1];
            let mut l2 = pos2 + cum_sign_list[p2];
            if l1 >= ti(total) || l2 >= ti(total) || l1 < ti(first) || l2 < ti(first) {
                continue;
            }
            if links.contains_key(&(-1 - l1)) {
                l1 = -1 - l1;
            }
            if links.contains_key(&(-1 - l2)) {
                l2 = -1 - l2;
            }
            if l1 >= 0 && !is_free[l1 as usize] {
                l1 = pos1;
            }
            if l2 >= 0 && !is_free[l2 as usize] {
                l2 = pos2;
            }
            if !links.get(&l1).is_some_and(|v| v.contains(&l2)) {
                links.entry(l1).or_default().push(l2);
            }
            if !links.get(&l2).is_some_and(|v| v.contains(&l1)) {
                links.entry(l2).or_default().push(l1);
            }
        }
        // Walk from the first dummy, collecting the free indices met.
        let free_at = |p: i64| -> Option<&Expr> {
            if p >= 0 {
                free_pos.get(p as usize).and_then(Option::as_ref)
            } else {
                // Python's negative index counts from the end.
                free_pos
                    .get((ti(total) + p) as usize)
                    .and_then(Option::as_ref)
            }
        };
        let mut pointer = ti(first);
        let mut previous = 0i64;
        while let Some(mut next) = links.remove(&pointer) {
            if let Some(k) = next.iter().position(|&x| x == previous) {
                next.remove(k);
            }
            previous = pointer;
            match next.first() {
                Some(&n) => pointer = n,
                None => break,
            }
            if pointer == previous {
                break;
            }
            if pointer >= 0
                && let Some(f) = free_at(pointer)
            {
                for ri in &mut resulting {
                    ri.push(f.clone());
                }
            }
        }
        // The remaining connected components.
        while let Some(&start) = links.keys().next() {
            connected += 1;
            let mut pointer = start;
            let mut previous = pointer;
            let mut prepend: Vec<Expr> = vec![];
            while let Some(mut next) = links.remove(&pointer) {
                if let Some(k) = next.iter().position(|&x| x == previous)
                    && next.len() > 1
                {
                    next.remove(k);
                }
                previous = pointer;
                if let Some(&n) = next.first() {
                    pointer = n;
                }
                if pointer >= ti(first)
                    && let Some(f) = free_at(pointer)
                {
                    prepend.insert(0, f.clone());
                }
            }
            if prepend.is_empty() {
                coeff *= 2;
            } else {
                let reversed: Vec<Expr> = prepend.iter().rev().cloned().collect();
                resulting = resulting
                    .iter()
                    .flat_map(|ri| {
                        [&prepend, &reversed]
                            .map(|x| x.iter().chain(ri).cloned().collect::<Vec<_>>())
                    })
                    .collect();
            }
        }
        if (contractions - connected + 1).rem_euclid(2) == 1 {
            coeff = -coeff;
        }
        let coeff = self.mul([
            self.int(coeff),
            self.pow(&self.int(2), &self.int(contractions))?,
        ])?;
        let leading: Vec<Expr> = free_pos[..first].iter().flatten().cloned().collect();
        let mut sum = self.zero();
        for ri in &resulting {
            let mut term = self.one();
            for j in leading.iter().chain(ri) {
                term = times(self, &term, &tn::head::call(d.gamma, vec![j.clone()])?)?;
            }
            sum = plus(self, &sum, &term)?;
        }
        let t = times(self, &coeff, &sum)?;
        if tn::is(&t, T::TensAdd) || tn::is(&t, T::TensMul) {
            return Ok(Gamma::Expr(t));
        }
        let eye = Matrix::eye(self, 4);
        if tn::is_tens_expr(&t) {
            let node = bela_core::matrix_node::from_matrix(self, &eye);
            return Ok(Gamma::Expr(tn::expr::mul(&node, &t)?));
        }
        Ok(Gamma::Matrix(self.matrix_scalar_mul(&eye, &t, false)))
    }
}

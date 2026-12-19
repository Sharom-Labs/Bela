//! Fock states (`FockState` and its boson and fermion kets and bras),
//! inner products and operators applied to states.
use super::{SqClass, SqErrorKind, fact, fermi_level, is_sq_error, set_fermi_level, sq_class};
use crate::expr::Func;
use crate::number::Number;
use crate::order::{args_cnc, sympy_args};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Node, Result};

/// `i.is_number and i <= level` / `i > level` for a numeric index.
fn numeric_cmp(i: &Expr, level: i64) -> Option<std::cmp::Ordering> {
    match i.as_number()? {
        Number::Integer(n) => Some(n.to_big().cmp(&level.into())),
        Number::Rational(r) => {
            let (p, q) = (r.numer().to_big(), r.denom().to_big());
            Some(p.cmp(&(q * num_bigint::BigInt::from(level))))
        }
        _ => None,
    }
}

/// `FermionState._only_below_fermi(i)` for the class's Fermi level.
fn only_below_fermi(i: &Expr, level: i64) -> bool {
    if i.is_number() {
        return numeric_cmp(i, level).is_some_and(|o| o != std::cmp::Ordering::Greater);
    }
    fact(i, "below_fermi")
}

/// `FermionState._only_above_fermi(i)`.
fn only_above_fermi(i: &Expr, level: i64) -> bool {
    if i.is_number() {
        return numeric_cmp(i, level).is_some_and(|o| o == std::cmp::Ordering::Greater);
    }
    if fact(i, "above_fermi") {
        return true;
    }
    level == 0
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantStatesContext {
    /// `FermionState.__new__(occupations, fermi_level)` for class `k`:
    /// sorted (with the sign of the permutation), zero for a doubly
    /// occupied orbit or more holes than the Fermi level allows. It sets
    /// the class's Fermi level.
    fn sq_fermion_state(&self, k: SqClass, occupations: Vec<Expr>, level: i64) -> Result<Expr>;
    /// `state[i]`.
    fn sq_state_item(&self, state: &Expr, i: &Expr) -> Result<Expr>;
    /// `state.up(i)`.
    fn sq_up(&self, state: &Expr, i: &Expr) -> Result<Expr>;
    /// `state.down(i)`.
    fn sq_down(&self, state: &Expr, i: &Expr) -> Result<Expr>;
    /// `FermionState._labels()`: the occupations with numeric holes
    /// negated; a boson state's occupations.
    fn sq_state_labels(&self, state: &Expr) -> Result<Vec<Expr>>;
    /// `InnerProduct(bra, ket)`: the product of the deltas of the
    /// occupations.
    fn sq_inner_product(&self, bra: &Expr, ket: &Expr) -> Result<Expr>;
    /// The evaluation loop accepts lazy occupation readers: `zip` and the
    /// zero short-circuit must not consume the remainder of a user's iterator.
    fn sq_inner_product_values<T, E>(
        &self,
        bra: impl Iterator<Item = std::result::Result<T, E>>,
        ket: impl Iterator<Item = std::result::Result<T, E>>,
        sympify: impl FnMut(T) -> std::result::Result<Expr, E>,
    ) -> std::result::Result<Expr, E>;
    /// `apply_operators(e)`: each product in the expansion of `e` with its
    /// operators applied to its ket.
    fn sq_apply_operators(&self, e: &Expr) -> Result<Expr>;
    /// `matrix_rep(op, basis)`: the matrix elements
    /// `apply_operators(Dagger(basis[i])*op*basis[j])`, by rows.
    fn sq_matrix_rep(&self, op: &Expr, basis: &[Expr]) -> Result<Vec<Vec<Expr>>>;
    /// `matrix_rep(op, basis)` as an immutable matrix.
    fn sq_matrix_rep_matrix(&self, op: &Expr, basis: &[Expr]) -> Result<Expr>;
    /// `a * b` as Python evaluates it: a bra times a ket is their
    /// `InnerProduct` (`FockStateBra.__mul__`).
    fn sq_mul(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// The states of `FixedBosonicBasis(n_particles, n_levels)`.
    fn sq_fixed_bosonic_basis(&self, n_particles: usize, n_levels: usize) -> Vec<Expr>;
    /// The states of `VarBosonicBasis(n_max)`.
    fn sq_var_bosonic_basis(&self, n_max: usize) -> Vec<Expr>;
    /// The occupations of a state (`state.args[0]`), for `sympy_args`.
    fn sq_occupations(&self, state: &Expr) -> Vec<Expr>;
}

impl SecondquantStatesContext for crate::Context {
    fn sq_fermion_state(&self, k: SqClass, occupations: Vec<Expr>, level: i64) -> Result<Expr> {
        let (occupations, sign) = if occupations.len() > 1 {
            match super::sort_anticommuting(&occupations, |e| Some(super::operators::index_key(e)))
            {
                Ok(v) => v,
                Err(e) if is_sq_error(&e, SqErrorKind::ViolationOfPauliPrinciple) => {
                    return Ok(self.zero());
                }
                Err(e) => return Err(e),
            }
        } else {
            (occupations, 0)
        };
        set_fermi_level(k, level);
        let holes = occupations
            .iter()
            .filter(|i| only_below_fermi(i, level))
            .count();
        if i64::try_from(holes).unwrap_or(i64::MAX) > level {
            return Ok(self.zero());
        }
        let state = self.sq_raw(k, vec![self.tuple_(occupations)]);
        Ok(if sign % 2 == 1 {
            self.neg_(&state)
        } else {
            state
        })
    }
    fn sq_state_item(&self, state: &Expr, i: &Expr) -> Result<Expr> {
        let (_, occ) = self.state_parts(state)?;
        Ok(occ[Self::state_index(i, occ.len())?].clone())
    }
    fn sq_up(&self, state: &Expr, i: &Expr) -> Result<Expr> {
        let (k, mut occ) = self.state_parts(state)?;
        if k.is_fermion_state() {
            return self.fermion_step(k, &occ, i, true);
        }
        if !k.is_boson_state() {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'up'",
                k.name()
            )));
        }
        let idx = Self::state_index(i, occ.len())?;
        occ[idx] = self.add_(vec![occ[idx].clone(), self.one()]);
        self.sq_new(k, vec![self.tuple_(occ)])
    }
    fn sq_down(&self, state: &Expr, i: &Expr) -> Result<Expr> {
        let (k, mut occ) = self.state_parts(state)?;
        if k.is_fermion_state() {
            return self.fermion_step(k, &occ, i, false);
        }
        if !k.is_boson_state() {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'down'",
                k.name()
            )));
        }
        let idx = Self::state_index(i, occ.len())?;
        if occ[idx].is_zero() {
            return Ok(self.zero());
        }
        occ[idx] = self.sub_(&occ[idx], &self.one());
        self.sq_new(k, vec![self.tuple_(occ)])
    }
    fn sq_state_labels(&self, state: &Expr) -> Result<Vec<Expr>> {
        let (k, occ) = self.state_parts(state)?;
        if !k.is_fermion_state() {
            return Ok(occ);
        }
        let level = fermi_level(k);
        Ok(occ
            .into_iter()
            .map(|i| {
                if only_below_fermi(&i, level) && i.is_number() {
                    self.neg_(&i)
                } else {
                    i
                }
            })
            .collect())
    }
    fn sq_inner_product(&self, bra: &Expr, ket: &Expr) -> Result<Expr> {
        if !sq_class(bra).is_some_and(SqClass::is_bra) {
            return Err(Error::Type("must be a bra".into()));
        }
        if !sq_class(ket).is_some_and(SqClass::is_ket) {
            return Err(Error::Type("must be a ket".into()));
        }
        self.sq_inner_product_values(
            bra.args()[0].args().iter().cloned().map(Ok),
            ket.args()[0].args().iter().cloned().map(Ok),
            Ok,
        )
    }
    fn sq_inner_product_values<T, E>(
        &self,
        mut bra: impl Iterator<Item = std::result::Result<T, E>>,
        mut ket: impl Iterator<Item = std::result::Result<T, E>>,
        mut sympify: impl FnMut(T) -> std::result::Result<Expr, E>,
    ) -> std::result::Result<Expr, E> {
        let mut result = self.one();
        while let Some(i) = bra.next() {
            let i = i?;
            let Some(j) = ket.next() else { break };
            let j = j?;
            let d = self.func_(Func::KroneckerDelta, vec![sympify(i)?, sympify(j)?]);
            result = self.mul_(vec![result, d]);
            if result.is_zero() {
                break;
            }
        }
        Ok(result)
    }
    fn sq_apply_operators(&self, e: &Expr) -> Result<Expr> {
        let e = self.expand(e)?;
        let muls: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(&e))
            .into_iter()
            .filter(|n| matches!(n.node(), Node::Mul(_)))
            .collect();
        let mut pairs = Vec::with_capacity(muls.len());
        for m in muls {
            let r = self.sq_apply_mul(&m)?;
            pairs.push((m, r));
        }
        bela_integrals::risch::basics::subs_seq(self, &e, &pairs)
    }
    fn sq_matrix_rep(&self, op: &Expr, basis: &[Expr]) -> Result<Vec<Vec<Expr>>> {
        let mut rows = Vec::with_capacity(basis.len());
        for bi in basis {
            let bra = self.sq_dagger(bi)?;
            let mut row = Vec::with_capacity(basis.len());
            for bj in basis {
                let product = self.sq_mul(&self.sq_mul(&bra, op)?, bj)?;
                row.push(self.sq_apply_operators(&product)?);
            }
            rows.push(row);
        }
        Ok(rows)
    }
    fn sq_matrix_rep_matrix(&self, op: &Expr, basis: &[Expr]) -> Result<Expr> {
        let n = basis.len();
        let values = self
            .sq_matrix_rep(op, basis)?
            .into_iter()
            .flatten()
            .collect();
        bela_core::matrix_node::new(self, n, n, values)
    }
    fn sq_mul(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if sq_class(a).is_some_and(SqClass::is_bra) && sq_class(b).is_some_and(SqClass::is_ket) {
            return self.sq_inner_product(a, b);
        }
        self.mul(vec![a.clone(), b.clone()])
    }
    fn sq_fixed_bosonic_basis(&self, n_particles: usize, n_levels: usize) -> Vec<Expr> {
        // the nested loops `for i0 in range(n_levels) for i1 in
        // range(i0 + 1) ...`
        let mut locations: Vec<Vec<usize>> = vec![vec![]];
        for depth in 0..n_particles {
            let mut next = Vec::new();
            for loc in &locations {
                let bound = if depth == 0 {
                    n_levels
                } else {
                    loc[depth - 1] + 1
                };
                for i in 0..bound {
                    let mut l = loc.clone();
                    l.push(i);
                    next.push(l);
                }
            }
            locations = next;
        }
        if n_particles == 0 {
            locations = vec![vec![]; n_levels];
        }
        locations
            .into_iter()
            .map(|loc| {
                let mut occ = vec![0i64; n_levels];
                for level in loc {
                    occ[level] += 1;
                }
                let occ = occ.into_iter().map(|v| self.int(v)).collect();
                self.sq_raw(SqClass::FockStateBosonKet, vec![self.tuple_(occ)])
            })
            .collect()
    }
    fn sq_var_bosonic_basis(&self, n_max: usize) -> Vec<Expr> {
        (0..n_max)
            .map(|i| {
                let occ = self.tuple_(vec![self.int(i as i64)]);
                self.sq_raw(SqClass::FockStateBosonKet, vec![occ])
            })
            .collect()
    }
    fn sq_occupations(&self, state: &Expr) -> Vec<Expr> {
        sympy_args(&state.args()[0])
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SecondquantStatesContextInternal {
    fn state_parts(&self, state: &Expr) -> Result<(SqClass, Vec<Expr>)>;
    /// `int(i)` of a state index.
    fn state_index(i: &Expr, len: usize) -> Result<usize>;
    /// `FermionState.up(i)` (`up`) or `down(i)`.
    fn fermion_step(&self, k: SqClass, occ: &[Expr], i: &Expr, up: bool) -> Result<Expr>;
    /// `_apply_Mul(m)`: apply the operators of a product to the ket at
    /// its end, right to left.
    fn sq_apply_mul(&self, m: &Expr) -> Result<Expr>;
}

impl SecondquantStatesContextInternal for crate::Context {
    fn state_parts(&self, state: &Expr) -> Result<(SqClass, Vec<Expr>)> {
        match sq_class(state) {
            Some(k) if k.is_state() => Ok((k, state.args()[0].args().to_vec())),
            _ => Err(Error::Type("expected a FockState".into())),
        }
    }
    fn state_index(i: &Expr, len: usize) -> Result<usize> {
        let n = match i.as_number() {
            Some(Number::Integer(n)) => n.to_i64(),
            _ => None,
        }
        .ok_or_else(|| Error::Type("int() argument must be an integer".into()))?;
        let idx = if n < 0 { n + len as i64 } else { n };
        usize::try_from(idx)
            .ok()
            .filter(|&u| u < len)
            .ok_or_else(|| Error::Index("tuple index out of range".into()))
    }
    fn fermion_step(&self, k: SqClass, occ: &[Expr], i: &Expr, up: bool) -> Result<Expr> {
        let level = fermi_level(k);
        let present = occ.contains(i);
        let add = |c: &Context| {
            c.sq_fermion_state(
                k,
                std::iter::once(i.clone())
                    .chain(occ.iter().cloned())
                    .collect(),
                level,
            )
        };
        let remove = |c: &Context| {
            let pos = occ.iter().position(|o| o == i).ok_or_else(|| {
                Error::InvalidArgument(format!("{} is not in list", crate::display::to_str(i)))
            })?;
            let mut new = occ.to_vec();
            new.remove(pos);
            let s = c.sq_fermion_state(k, new, level)?;
            Ok::<Expr, Error>(if pos % 2 == 1 { c.neg_(&s) } else { s })
        };
        let delta = |c: &Context, name: &str, key: &str| -> Result<Expr> {
            let d = c.symbol_custom(Some(name), &[], &[(key.to_string(), true)], Some(None))?;
            Ok(c.func_(Func::KroneckerDelta, vec![i.clone(), d]))
        };
        let zero = || Ok(self.zero());
        if only_above_fermi(i, level) {
            return match (up, present) {
                (true, true) | (false, false) => zero(),
                (true, false) => add(self),
                (false, true) => remove(self),
            };
        }
        if only_below_fermi(i, level) {
            return match (up, present) {
                (true, true) => remove(self),
                (true, false) | (false, true) => zero(),
                (false, false) => add(self),
            };
        }
        let d = if present {
            delta(self, "i", "below_fermi")?
        } else {
            delta(self, "a", "above_fermi")?
        };
        let s = if up == present {
            remove(self)?
        } else {
            add(self)?
        };
        Ok(self.mul_(vec![d, s]))
    }
    fn sq_apply_mul(&self, m: &Expr) -> Result<Expr> {
        if !matches!(m.node(), Node::Mul(_)) {
            return Ok(m.clone());
        }
        let (c_part, nc_part) = args_cnc(m);
        let n = nc_part.len();
        if n < 2 {
            return Ok(m.clone());
        }
        let last = &nc_part[n - 1];
        let next_to_last = &nc_part[n - 2];
        if !sq_class(last).is_some_and(SqClass::is_ket) {
            return Ok(m.clone());
        }
        let symbolic = |op: &Expr| !matches!(op.args()[0].as_number(), Some(Number::Integer(_)));
        let rebuild = |c: &Context, result: Expr| -> Result<Expr> {
            if result.is_zero() {
                return Ok(c.zero());
            }
            let mut f = c_part.clone();
            f.extend(nc_part[..n - 2].iter().cloned());
            f.push(result);
            c.sq_apply_mul(&c.mul_(f))
        };
        if sq_class(next_to_last).is_some_and(SqClass::is_operator) {
            if symbolic(next_to_last) {
                return Ok(m.clone());
            }
            let result = self.sq_apply_operator(next_to_last, last)?;
            return rebuild(self, result);
        }
        if let Node::Pow([b, e]) = next_to_last.node() {
            let exp = match e.as_number() {
                Some(Number::Integer(i)) => i.to_i64(),
                _ => None,
            };
            if let (true, Some(exp)) = (sq_class(b).is_some_and(SqClass::is_operator), exp) {
                if symbolic(b) {
                    return Ok(m.clone());
                }
                let mut result = last.clone();
                for _ in 0..exp.max(0) {
                    result = self.sq_apply_operator(b, &result)?;
                    if result.is_zero() {
                        break;
                    }
                }
                return rebuild(self, result);
            }
            return Ok(m.clone());
        }
        if sq_class(next_to_last).is_some_and(SqClass::is_bra) {
            let result = self.sq_inner_product(next_to_last, last)?;
            return rebuild(self, result);
        }
        Ok(m.clone())
    }
}

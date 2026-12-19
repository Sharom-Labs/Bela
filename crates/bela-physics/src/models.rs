//! The closed-form quantum models of `sympy.physics`: the hydrogen atom
//! (`hydrogen.py`), the 3D isotropic oscillator (`sho.py`), the 1D
//! oscillator (`qho_1d.py`) and the particle on a ring (`pring.py`).
//! Ported from SymPy 1.14 (BSD-3-Clause).
use crate::assume::{Fact, ask};
use crate::expr::{Func, Special};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Error, Expr, Node, Result};

struct WaveMemoEntry {
    setting: crate::build::memo::Setting,
    epoch: u64,
    args: [Expr; 5],
    result: Expr,
}

pub(crate) fn clear_wave_memo() {
    let entries = QHO_WAVES.with(|cache| cache.take());
    drop(entries);
}

thread_local! {
    // Pure scalar bindings only. Keep a bounded number of native nodes, never
    // Python views or origins. Isolated C contexts deliberately do not enter
    // this cache, so releasing one cannot leave it retained by a global memo.
    static QHO_WAVES: std::cell::RefCell<Vec<WaveMemoEntry>> = const {
        std::cell::RefCell::new(Vec::new())
    };
}

fn plain_model_scalar(expression: &Expr) -> bool {
    match expression.node() {
        Node::Number(_) | Node::Special(_) => return true,
        Node::Symbol(symbol) => return symbol.subclass().is_none(),
        _ => (),
    }
    let mut stack = vec![expression];
    let mut count = 0;
    while let Some(node) = stack.pop() {
        count += 1;
        if count > 32 {
            return false;
        }
        stack.extend(node.args());
        match node.node() {
            Node::Number(_)
            | Node::Special(_)
            | Node::Add(_)
            | Node::Mul(_)
            | Node::Pow(_)
            | Node::Func(_, _) => (),
            Node::Symbol(symbol) if symbol.subclass().is_none() => (),
            _ => return false,
        }
    }
    true
}

fn small_model_result(expression: &Expr) -> bool {
    let mut stack = vec![expression];
    let mut count = 0;
    while let Some(node) = stack.pop() {
        count += 1;
        if count > 256 {
            return false;
        }
        stack.extend(node.args());
    }
    true
}

#[cfg(test)]
mod oscillator_memo_tests {
    use super::*;

    #[test]
    fn oscillator_memo_is_bounded_and_keys_all_bindings() {
        crate::test_support::install_subsystems();
        QHO_WAVES.with(|cache| cache.borrow_mut().clear());
        let context = Context::global();
        let zero = context.int(0);
        let one = context.int(1);
        for index in 0..40 {
            let x = context.symbol(&format!("memo_wave_{index}"));
            let first = context.qho_psi_n(&zero, &x, &one, &one, &one).unwrap();
            assert_eq!(
                first,
                context.qho_psi_n(&zero, &x, &one, &one, &one).unwrap()
            );
        }
        QHO_WAVES.with(|cache| assert_eq!(cache.borrow().len(), 32));
        let x = context.symbol("memo_wave_binding");
        let first = context.qho_psi_n(&zero, &x, &one, &one, &one).unwrap();
        let changed = context
            .qho_psi_n(&zero, &x, &one, &one, &context.int(2))
            .unwrap();
        assert_ne!(first, changed);
        crate::build::clear_memos();
        QHO_WAVES.with(|cache| assert!(cache.borrow().is_empty()));
    }

    #[test]
    fn oscillator_memo_respects_construction_parameters() {
        crate::test_support::install_subsystems();
        let context = Context::global();
        let args = [
            context.int(1),
            context.symbol("memo_settings_x"),
            context.int(1),
            context.int(1),
            context.int(1),
        ];
        context
            .qho_psi_n(&args[0], &args[1], &args[2], &args[3], &args[4])
            .unwrap();
        let previous = crate::parameters::exp_is_pow();
        crate::parameters::set_exp_is_pow(!previous);
        let actual = context.qho_psi_n(&args[0], &args[1], &args[2], &args[3], &args[4]);
        let expected = context.qho_psi_uncached(&args[0], &args[1], &args[2], &args[3], &args[4]);
        crate::parameters::set_exp_is_pow(previous);
        assert_eq!(actual.unwrap(), expected.unwrap());
    }

    #[test]
    fn isolated_oscillator_context_is_not_retained() {
        crate::test_support::install_subsystems();
        let weak = {
            let context = Context::new();
            let result = context
                .qho_psi_n(
                    &context.int(1),
                    &context.symbol("x"),
                    &context.symbol("m"),
                    &context.symbol("w"),
                    &context.symbol("h"),
                )
                .unwrap();
            QHO_WAVES.with(|cache| {
                assert!(
                    cache
                        .borrow()
                        .iter()
                        .all(|entry| !context.owns(&entry.result))
                )
            });
            result.downgrade()
        };
        // Pow/Function constructor memos independently retain native results.
        // The isolated context is absent from the oscillator memo above; after
        // ordinary cache clearing no other construction memo may retain it.
        crate::build::clear_memos();
        assert!(!weak.is_alive());
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ModelsContext {
    /// `hydrogen.R_nl(n, l, r, Z)`: the radial wavefunction.
    fn hydrogen_r_nl(&self, n: &Expr, l: &Expr, r: &Expr, z: &Expr) -> Result<Expr>;
    /// `hydrogen.Psi_nlm(n, l, m, r, phi, theta, Z)`.
    #[allow(clippy::too_many_arguments)]
    fn hydrogen_psi_nlm(
        &self,
        n: &Expr,
        l: &Expr,
        m: &Expr,
        r: &Expr,
        phi: &Expr,
        theta: &Expr,
        z: &Expr,
    ) -> Result<Expr>;
    /// `hydrogen.E_nl(n, Z)`.
    fn hydrogen_e_nl(&self, n: &Expr, z: &Expr) -> Result<Expr>;
    /// `hydrogen.E_nl_dirac(n, l, spin_up, Z, c)`; `spin_is_false` is
    /// `spin_up is False`.
    fn hydrogen_e_nl_dirac(
        &self,
        n: &Expr,
        l: &Expr,
        spin_up: bool,
        spin_is_false: bool,
        z: &Expr,
        c: &Expr,
    ) -> Result<Expr>;
    /// `sho.R_nl(n, l, nu, r)`: the radial wavefunction of the 3D
    /// isotropic oscillator.
    fn sho_r_nl(&self, n: &Expr, l: &Expr, nu: &Expr, r: &Expr) -> Result<Expr>;
    /// `sho.E_nl(n, l, hw)`.
    fn sho_e_nl(&self, n: &Expr, l: &Expr, hw: &Expr) -> Result<Expr>;
    /// `qho_1d.psi_n(n, x, m, omega)` with Planck's reduced constant.
    fn qho_psi_n(&self, n: &Expr, x: &Expr, m: &Expr, omega: &Expr, hbar: &Expr) -> Result<Expr>;
    /// `qho_1d.E_n(n, omega)` with Planck's reduced constant.
    fn qho_e_n(&self, n: &Expr, omega: &Expr, hbar: &Expr) -> Result<Expr>;
    /// `qho_1d.coherent_state(n, alpha)`.
    fn qho_coherent_state(&self, n: &Expr, alpha: &Expr) -> Result<Expr>;
    /// `pring.wavefunction(n, x)`.
    fn pring_wavefunction(&self, n: &Expr, x: &Expr) -> Result<Expr>;
    /// `pring.energy(n, m, r)` with Planck's reduced constant.
    fn pring_energy(&self, n: &Expr, m: &Expr, r: &Expr, hbar: &Expr) -> Result<Expr>;
}

impl ModelsContext for crate::Context {
    fn hydrogen_r_nl(&self, n: &Expr, l: &Expr, r: &Expr, z: &Expr) -> Result<Expr> {
        let n_r = self.sub(&self.sub(n, l)?, &self.one())?;
        let a = self.div(&self.one(), z)?;
        let na = self.mul([n.clone(), a])?;
        let r0 = self.div(&self.mul([self.int(2), r.clone()])?, &na)?;
        let fact = |e: &Expr| self.func(Func::Factorial, std::slice::from_ref(e));
        let inner = self.pow(&self.div(&self.int(2), &na)?, &self.int(3))?;
        let num = self.mul([inner, fact(&n_r)?])?;
        let den = self.mul([
            self.int(2),
            n.clone(),
            fact(&self.add([n.clone(), l.clone()])?)?,
        ])?;
        let c = self.sqrt(&self.div(&num, &den)?)?;
        let two_l1 = self.add([self.mul([self.int(2), l.clone()])?, self.one()])?;
        let lag = self.func(Func::AssocLaguerre, &[n_r, two_l1, r0.clone()])?;
        let lag = self.expand(&lag)?;
        let e = self.func(Func::Exp, &[self.div(&self.neg(&r0)?, &self.int(2))?])?;
        self.mul([self.mul([self.mul([c, self.pow(&r0, l)?])?, lag])?, e])
    }
    #[allow(clippy::too_many_arguments)]
    fn hydrogen_psi_nlm(
        &self,
        n: &Expr,
        l: &Expr,
        m: &Expr,
        r: &Expr,
        phi: &Expr,
        theta: &Expr,
        z: &Expr,
    ) -> Result<Expr> {
        self.models_check_n(n)?;
        if ask(l, Fact::Integer) == Some(true)
            && !self.models_truth(Compound::StrictGreaterThan, n, l)?
        {
            return Err(Error::InvalidArgument(
                "'n' must be greater than 'l'".into(),
            ));
        }
        if ask(m, Fact::Integer) == Some(true) {
            let abs = self.func(Func::Abs, std::slice::from_ref(m))?;
            if !self.models_truth(Compound::LessThan, &abs, l)? {
                return Err(Error::InvalidArgument(
                    "|'m'| must be less or equal 'l'".into(),
                ));
            }
        }
        let radial = self.hydrogen_r_nl(n, l, r, z)?;
        let ynm = self.func(
            Func::Ynm,
            &[l.clone(), m.clone(), theta.clone(), phi.clone()],
        )?;
        let ynm = self.expand(&self.expand_func(&ynm, true)?)?;
        self.mul([radial, ynm])
    }
    fn hydrogen_e_nl(&self, n: &Expr, z: &Expr) -> Result<Expr> {
        self.models_check_n(n)?;
        let num = self.neg(&self.pow(z, &self.int(2))?)?;
        let den = self.mul([self.int(2), self.pow(n, &self.int(2))?])?;
        self.div(&num, &den)
    }
    fn hydrogen_e_nl_dirac(
        &self,
        n: &Expr,
        l: &Expr,
        spin_up: bool,
        spin_is_false: bool,
        z: &Expr,
        c: &Expr,
    ) -> Result<Expr> {
        if !self.models_truth(Compound::GreaterThan, l, &self.zero())? {
            return Err(Error::InvalidArgument(
                "'l' must be positive or zero".into(),
            ));
        }
        if !self.models_truth(Compound::StrictGreaterThan, n, l)? {
            return Err(Error::InvalidArgument(
                "'n' must be greater than 'l'".into(),
            ));
        }
        if l.is_zero() && spin_is_false {
            return Err(Error::InvalidArgument("Spin must be up for l==0.".into()));
        }
        let skappa = if spin_up {
            self.sub(&self.neg(l)?, &self.one())?
        } else {
            self.neg(l)?
        };
        let two = self.int(2);
        let z2 = self.pow(z, &two)?;
        let c2 = self.pow(c, &two)?;
        let beta = self.sqrt(&self.sub(&self.pow(&skappa, &two)?, &self.div(&z2, &c2)?)?)?;
        let shifted = self.pow(&self.add([n.clone(), skappa, beta])?, &two)?;
        let inner = self.add([self.one(), self.div(&self.div(&z2, &shifted)?, &c2)?])?;
        self.sub(&self.div(&c2, &self.sqrt(&inner)?)?, &c2)
    }
    fn sho_r_nl(&self, n: &Expr, l: &Expr, nu: &Expr, r: &Expr) -> Result<Expr> {
        let one = self.one();
        let two = self.int(2);
        let n = self.add([n.clone(), one.clone()])?;
        let three_halves = self.rational(3, 2)?;
        let two_nu = self.mul([two.clone(), nu.clone()])?;
        let p1 = self.pow(&two_nu, &self.add([l.clone(), three_halves])?)?;
        let p2 = self.pow(&two, &self.add([n.clone(), l.clone(), one.clone()])?)?;
        let n1 = self.sub(&n, &one)?;
        let f = self.func(Func::Factorial, std::slice::from_ref(&n1))?;
        let num = self.mul([self.mul([p1, p2])?, f])?;
        let sqrt_pi = self.sqrt(&self.special(Special::Pi))?;
        let arg2 = self.sub(
            &self.add([
                self.mul([two.clone(), n.clone()])?,
                self.mul([two.clone(), l.clone()])?,
            ])?,
            &one,
        )?;
        let f2 = self.func(Func::Factorial2, &[arg2])?;
        let c = self.sqrt(&self.div(&num, &self.mul([sqrt_pi, f2])?)?)?;
        let r2 = self.pow(r, &two)?;
        let e = self.func(Func::Exp, &[self.mul([self.neg(nu)?, r2.clone()])?])?;
        let half = self.rational(1, 2)?;
        let lag = self.func(
            Func::AssocLaguerre,
            &[n1, self.add([l.clone(), half])?, self.mul([two_nu, r2])?],
        )?;
        self.mul([self.mul([self.mul([c, self.pow(r, l)?])?, e])?, lag])
    }
    fn sho_e_nl(&self, n: &Expr, l: &Expr, hw: &Expr) -> Result<Expr> {
        let s = self.add([
            self.mul([self.int(2), n.clone()])?,
            l.clone(),
            self.rational(3, 2)?,
        ])?;
        self.mul([s, hw.clone()])
    }
    fn qho_psi_n(&self, n: &Expr, x: &Expr, m: &Expr, omega: &Expr, hbar: &Expr) -> Result<Expr> {
        let args = [n, x, m, omega, hbar];
        let builtin_hbar = matches!(hbar.node(), Node::Opaque(class, args) if args.is_empty() && crate::quantum::registry::builtin(crate::quantum::QRole::HBar).is_some_and(|builtin| builtin.id() == class.id()));
        let setting = crate::build::memo::Setting::of(self);
        let epoch = crate::build::memo_epoch();
        let stamp = crate::build::func::eval_stamp();
        let cacheable = stamp.is_some()
            && crate::recursion::can_enter()
            && self.ptr_eq(Context::global())
            && args.iter().all(|arg| self.owns(arg))
            && args[..4].iter().all(|arg| plain_model_scalar(arg))
            && (builtin_hbar || plain_model_scalar(hbar));
        if cacheable
            && let Some(result) = QHO_WAVES.with(|cache| {
                cache
                    .borrow()
                    .iter()
                    .rev()
                    .find(|entry| {
                        entry.setting == setting
                            && entry.epoch == epoch
                            && entry
                                .args
                                .iter()
                                .zip(args)
                                .all(|(key, value)| key.id() == value.id())
                    })
                    .map(|entry| entry.result.clone())
            })
        {
            return Ok(result);
        }
        let result = self.qho_psi_uncached(n, x, m, omega, hbar)?;
        if cacheable && stamp == crate::build::func::eval_stamp() && small_model_result(&result) {
            crate::install();
            let evicted = QHO_WAVES.with(|cache| {
                let mut cache = cache.borrow_mut();
                let evicted = if cache.len() == 32 {
                    Some(cache.remove(0))
                } else {
                    None
                };
                cache.push(WaveMemoEntry {
                    setting,
                    epoch,
                    args: args.map(Clone::clone),
                    result: result.clone(),
                });
                evicted
            });
            // A class/argument finalizer must not run while a cache is borrowed.
            drop(evicted);
        }
        Ok(result)
    }
    fn qho_e_n(&self, n: &Expr, omega: &Expr, hbar: &Expr) -> Result<Expr> {
        let level = self.add([n.clone(), self.rational(1, 2)?])?;
        self.mul([hbar.clone(), omega.clone(), level])
    }
    fn qho_coherent_state(&self, n: &Expr, alpha: &Expr) -> Result<Expr> {
        let abs2 = self.pow(
            &self.func(Func::Abs, std::slice::from_ref(alpha))?,
            &self.int(2),
        )?;
        let e = self.func(Func::Exp, &[self.div(&self.neg(&abs2)?, &self.int(2))?])?;
        let f = self.func(Func::Factorial, std::slice::from_ref(n))?;
        self.div(&self.mul([e, self.pow(alpha, n)?])?, &self.sqrt(&f)?)
    }
    fn pring_wavefunction(&self, n: &Expr, x: &Expr) -> Result<Expr> {
        let i = self.special(Special::ImaginaryUnit);
        let e = self.func(
            Func::Exp,
            &[self.mul([self.mul([n.clone(), i])?, x.clone()])?],
        )?;
        let two_pi = self.mul([self.int(2), self.special(Special::Pi)])?;
        self.div(&e, &self.sqrt(&two_pi)?)
    }
    fn pring_energy(&self, n: &Expr, m: &Expr, r: &Expr, hbar: &Expr) -> Result<Expr> {
        if ask(n, Fact::Integer) != Some(true) {
            return Err(Error::InvalidArgument("'n' must be integer".into()));
        }
        let two = self.int(2);
        let num = self.mul([self.pow(n, &two)?, self.pow(hbar, &two)?])?;
        let den = self.mul([two.clone(), m.clone(), self.pow(r, &two)?])?;
        self.div(&num, &den)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ModelsContextInternal {
    /// `bool(lhs <op> rhs)`: a TypeError for an undecided relation.
    fn models_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool>;
    /// `n.is_integer and n < 1`: the check of a principal quantum number.
    fn models_check_n(&self, n: &Expr) -> Result<()>;
    fn qho_psi_uncached(
        &self,
        n: &Expr,
        x: &Expr,
        m: &Expr,
        omega: &Expr,
        hbar: &Expr,
    ) -> Result<Expr>;
}

impl ModelsContextInternal for crate::Context {
    fn models_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool> {
        let r = self.relational(k, lhs, rhs)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::RelationalTruth(r)),
        }
    }
    fn models_check_n(&self, n: &Expr) -> Result<()> {
        if ask(n, Fact::Integer) == Some(true)
            && self.models_truth(Compound::StrictLessThan, n, &self.one())?
        {
            return Err(Error::InvalidArgument(
                "'n' must be positive integer".into(),
            ));
        }
        Ok(())
    }
    fn qho_psi_uncached(
        &self,
        n: &Expr,
        x: &Expr,
        m: &Expr,
        omega: &Expr,
        hbar: &Expr,
    ) -> Result<Expr> {
        let two = self.int(2);
        let pi = self.special(Special::Pi);
        let nu = self.div(&self.mul([m.clone(), omega.clone()])?, hbar)?;
        let quarter = self.rational(1, 4)?;
        let f = self.func(Func::Factorial, std::slice::from_ref(n))?;
        let c = self.mul([
            self.pow(&self.div(&nu, &pi)?, &quarter)?,
            self.sqrt(&self.div(&self.one(), &self.mul([self.pow(&two, n)?, f])?)?)?,
        ])?;
        let x2 = self.pow(x, &two)?;
        let e = self.func(
            Func::Exp,
            &[self.div(&self.mul([self.neg(&nu)?, x2])?, &two)?],
        )?;
        let h = self.func(
            Func::Hermite,
            &[n.clone(), self.mul([self.sqrt(&nu)?, x.clone()])?],
        )?;
        self.mul([self.mul([c, e])?, h])
    }
}

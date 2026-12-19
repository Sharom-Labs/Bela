//! Coincidences of cosets: the union-find over `p` (`rep`, `merge`) and
//! the processing of a coincidence (`coincidence`, `coincidence_c`).

use std::collections::VecDeque;

use super::{CosetTable, col_letter};
use crate::Result;
use crate::free_groups::Word;

impl CosetTable {
    /// `rep(k, modified)`: the representative of coset `k`, compressing
    /// the path (and, modified, the words `p_p` along it).
    pub fn rep(&mut self, k: usize, modified: bool) -> Result<usize> {
        let mut lamda = k;
        let mut rho = self.p[lamda];
        let mut s = if modified { self.p.clone() } else { Vec::new() };
        while rho != lamda {
            if modified {
                s[rho] = lamda;
            }
            lamda = rho;
            rho = self.p[lamda];
        }
        if modified {
            let mut rho = s[lamda];
            while rho != k {
                let mu = rho;
                rho = s[mu];
                self.p[rho] = lamda;
                let w = self.pp(rho)?.mul(&self.pp(mu)?);
                self.p_p.insert(rho, w);
            }
        } else {
            let mut mu = k;
            let mut rho = self.p[mu];
            while rho != lamda {
                self.p[mu] = lamda;
                mu = rho;
                rho = self.p[mu];
            }
        }
        Ok(lamda)
    }

    /// `merge(k, lamda, q, w, modified)`.
    pub fn merge(
        &mut self,
        k: usize,
        lamda: usize,
        q: &mut VecDeque<usize>,
        w: Option<&Word>,
        modified: bool,
    ) -> Result<()> {
        let phi = self.rep(k, modified)?;
        let psi = self.rep(lamda, modified)?;
        if phi != psi {
            let mu = phi.min(psi);
            let v = phi.max(psi);
            self.p[v] = mu;
            if modified {
                let w = w.cloned().unwrap_or_default();
                if v == phi {
                    let x = self.pp(k)?.inverse().mul(&w).mul(&self.pp(lamda)?);
                    self.p_p.insert(phi, x);
                } else {
                    let x = self
                        .pp(lamda)?
                        .inverse()
                        .mul(&w.inverse())
                        .mul(&self.pp(k)?);
                    self.p_p.insert(psi, x);
                }
            }
            q.push_back(v);
        }
        Ok(())
    }

    /// `coincidence(alpha, beta, w, modified)`.
    pub fn coincidence(
        &mut self,
        alpha: usize,
        beta: usize,
        w: Option<&Word>,
        modified: bool,
    ) -> Result<()> {
        let mut q = VecDeque::new();
        self.merge(alpha, beta, &mut q, w, modified)?;
        while let Some(gamma) = q.pop_front() {
            for x in 0..self.width() {
                let xi = x ^ 1;
                let Some(delta) = self.table[gamma][x] else {
                    continue;
                };
                self.table[delta][xi] = None;
                let mu = self.rep(gamma, modified)?;
                let nu = self.rep(delta, modified)?;
                if let Some(t) = self.table[mu][x] {
                    if modified {
                        let v = self
                            .pp(delta)?
                            .inverse()
                            .mul(&self.pword(gamma, x)?.inverse())
                            .mul(&self.pp(gamma)?)
                            .mul(&self.pword(mu, x)?);
                        self.merge(nu, t, &mut q, Some(&v), true)?;
                    } else {
                        self.merge(nu, t, &mut q, None, false)?;
                    }
                } else if let Some(t) = self.table[nu][xi] {
                    if modified {
                        let v = self
                            .pp(gamma)?
                            .inverse()
                            .mul(&self.pword(gamma, x)?)
                            .mul(&self.pp(delta)?)
                            .mul(&self.pword(mu, xi)?);
                        self.merge(mu, t, &mut q, Some(&v), true)?;
                    } else {
                        self.merge(mu, t, &mut q, None, false)?;
                    }
                } else {
                    self.table[mu][x] = Some(nu);
                    self.table[nu][xi] = Some(mu);
                    if modified {
                        let v = self
                            .pp(gamma)?
                            .inverse()
                            .mul(&self.pword(gamma, x)?)
                            .mul(&self.pp(delta)?);
                        self.pw[nu][xi] = Some(v.inverse());
                        self.pw[mu][x] = Some(v);
                    }
                }
            }
        }
        Ok(())
    }

    /// `coincidence_c(alpha, beta)`: a coincidence in Felsch enumeration,
    /// stacking the deductions.
    pub fn coincidence_c(&mut self, alpha: usize, beta: usize) {
        let mut q = VecDeque::new();
        let _ = self.merge(alpha, beta, &mut q, None, false);
        while let Some(gamma) = q.pop_front() {
            for x in 0..self.width() {
                let xi = x ^ 1;
                let Some(delta) = self.table[gamma][x] else {
                    continue;
                };
                self.table[delta][xi] = None;
                self.deduction_stack.push((delta, -col_letter(x)));
                let mu = self.rep(gamma, false).unwrap();
                let nu = self.rep(delta, false).unwrap();
                if let Some(t) = self.table[mu][x] {
                    let _ = self.merge(nu, t, &mut q, None, false);
                } else if let Some(t) = self.table[nu][xi] {
                    let _ = self.merge(mu, t, &mut q, None, false);
                } else {
                    self.table[mu][x] = Some(nu);
                    self.table[nu][xi] = Some(mu);
                }
            }
        }
    }
}

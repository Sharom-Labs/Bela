//! Runtime projections of engine-owned sparse coefficient storage.
use pyo3::prelude::*;
use std::{
    ops::{Deref, DerefMut},
    sync::{Arc, MutexGuard},
};
use bela_native::{
    ops::polys::{
        element_state::{self, Owner, Storage},
        parents,
    },
    shared::Shared,
};
use bela_polys::{
    domain::{Coef, Dom},
    rings::{PolyRing, SPoly, big::BigPoly},
};

pub enum PolyData {
    Small(Arc<SPoly>),
    Wide(Arc<BigPoly>),
}
pub struct PolyValue {
    pub owner: Shared<Owner>,
    pub storage: Shared<Storage>,
    ring: Arc<PolyRing>,
}
#[derive(PartialEq, Eq)]
pub struct Small(Arc<SPoly>);
impl Deref for Small {
    type Target = SPoly;
    fn deref(&self) -> &SPoly {
        &self.0
    }
}
pub struct SmallMut<'a>(MutexGuard<'a, Storage>);
impl Deref for SmallMut<'_> {
    type Target = SPoly;
    fn deref(&self) -> &SPoly {
        let Coef::Poly(p) = self.0.scalar().as_ref() else {
            unreachable!()
        };
        p
    }
}
impl DerefMut for SmallMut<'_> {
    fn deref_mut(&mut self) -> &mut SPoly {
        let Coef::Poly(p) = Arc::make_mut(self.0.scalar_mut()) else {
            unreachable!()
        };
        Arc::make_mut(p)
    }
}
impl Clone for PolyValue {
    fn clone(&self) -> Self {
        Self::from_coefficient(self.coefficient())
    }
}
impl PolyValue {
    #[allow(non_snake_case)]
    pub fn Small(p: SPoly) -> Self {
        Self::from_coefficient(Coef::Poly(Arc::new(p)))
    }
    pub fn from_owner(owner: Shared<Owner>) -> Self {
        let storage = owner.lock().unwrap().storage.clone();
        let Dom::Poly(ring) = storage.lock().unwrap().dom.clone() else {
            unreachable!("polynomial owner")
        };
        Self {
            owner,
            storage,
            ring,
        }
    }
    pub fn from_coefficient(coefficient: Coef) -> Self {
        let ring = match &coefficient {
            Coef::Poly(p) => p.ring.clone(),
            Coef::BigPoly(p) => p.ring.clone(),
            _ => unreachable!("polynomial coefficient"),
        };
        let parent = parents::state(ring.clone(), false);
        let storage = element_state::storage(Dom::Poly(ring), coefficient);
        Self::from_owner(element_state::own(&storage, &parent.object()).unwrap())
    }
    pub fn ring(&self) -> &Arc<PolyRing> {
        &self.ring
    }
    pub fn coefficient(&self) -> Coef {
        self.storage.lock().unwrap().scalar().as_ref().clone()
    }
    pub fn snapshot(&self) -> PolyData {
        match self.coefficient() {
            Coef::Poly(p) => PolyData::Small(p),
            Coef::BigPoly(p) => PolyData::Wide(p),
            _ => unreachable!(),
        }
    }
    pub fn replace(&self, value: Coef) {
        element_state::update(&self.storage, |c| *c = value).unwrap();
    }
    pub fn small(&self) -> PyResult<Small> {
        match self.snapshot() {
            PolyData::Small(p) => Ok(Small(p)),
            PolyData::Wide(_) => Err(pyo3::exceptions::PyNotImplementedError::new_err(
                "this polynomial operation requires machine-word exponents",
            )),
        }
    }
    pub fn small_mut(&mut self) -> PyResult<SmallMut<'_>> {
        let guard = self.storage.lock().unwrap();
        if !matches!(guard.scalar().as_ref(), Coef::Poly(_)) {
            return Err(pyo3::exceptions::PyNotImplementedError::new_err(
                "this polynomial operation requires machine-word exponents",
            ));
        }
        Ok(SmallMut(guard))
    }
    pub fn is_wide(&self) -> bool {
        matches!(self.snapshot(), PolyData::Wide(_))
    }
}
macro_rules! projections {($($name:ident=>$ret:ty),*$(,)?)=>{impl PolyValue {$ (pub fn $name(&self)->$ret {match self.snapshot(){PolyData::Small(p)=>p.$name(),PolyData::Wide(p)=>p.$name()}})*}};}
projections!(is_generator=>bool,is_ground=>bool,is_monomial=>bool,is_linear=>bool,is_quadratic=>bool,lc=>Coef,content=>Coef,is_zero=>bool,is_one=>bool);

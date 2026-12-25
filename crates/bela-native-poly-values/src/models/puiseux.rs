//! Puiseux polynomial snapshot and its retained parent.
use crate::{Result, Value, ValueExt};
use bela_polys::puiseux::{PuiseuxPoly, Q};
use std::sync::Arc;

/// A Puiseux snapshot. The optional source is the host's parent ring, retained
/// only while a result still belongs to that same ring.
#[derive(Clone, Debug)]
pub struct PuiseuxValue {
    pub p: PuiseuxPoly,
    pub source: Option<Value>,
}
impl PuiseuxValue {
    pub fn py_repr(&self) -> Result<String> {
        let k = &self.p.ring.dom;
        let mut terms = vec![];
        for (m, c) in &self.p.terms {
            let factors = self
                .p
                .ring
                .symbols
                .iter()
                .zip(m)
                .filter(|(_, e)| **e != Q::from_integer(0))
                .map(|(s, e)| {
                    let s = s.0.name();
                    if *e == Q::from_integer(1) {
                        s
                    } else if e.is_integer() && *e.numer() >= 0 {
                        format!("{s}**{}", e.numer())
                    } else if e.is_integer() {
                        format!("{s}**({})", e.numer())
                    } else {
                        format!("{s}**({}/{})", e.numer(), e.denom())
                    }
                })
                .collect::<Vec<_>>()
                .join("*");
            terms.push(if k.is_one(c) {
                if factors.is_empty() {
                    "1".into()
                } else {
                    factors
                }
            } else {
                let coefficient = Value::Elem(Arc::new(crate::Element {
                    rational_source: Default::default(),
                    parent: None,
                    dom: k.clone(),
                    coef: c.clone(),
                }))
                .py_str()?;
                if factors.is_empty() {
                    coefficient
                } else {
                    format!("{coefficient}*{factors}")
                }
            });
        }
        Ok(terms.join(" + "))
    }
}

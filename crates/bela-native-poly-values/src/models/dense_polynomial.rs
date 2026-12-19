//! Owned dense polynomial storage, independent of either adapter.

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{Result, Value};
use bela_polys::densebasic::Dmp;
use bela_polys::domain::Dom;

/// Immutable functional value. Level and domain travel with every result.
#[derive(Clone, Debug)]
pub struct DensePolynomialValue {
    pub rep: Dmp,
    pub lev: usize,
    pub dom: Dom,
    /// Exact trusted-constructor coefficients, when not canonicalized by a
    /// mathematical operation. The engine snapshot is not a codec substitute.
    pub raw_rep: Option<Value>,
    /// Runtime owner only for observable identity of unchanged results.
    /// All newly computed and C-produced polynomials leave this absent.
    pub source: Option<Value>,
}

impl DensePolynomialValue {
    pub fn class_name(&self) -> &'static str {
        "DMP_Python"
    }

    /// Exact internal sequence, including trusted tuple containers. Arithmetic
    /// must not confuse this with the public shallow-list accessor.
    pub fn representation(&self) -> Value {
        if let Some(rep) = &self.raw_rep {
            return rep.clone();
        }
        fn visit(rep: &Dmp, domain: &Dom) -> Value {
            Value::List(match rep {
                Dmp::L(coefficients) => coefficients
                    .iter()
                    .cloned()
                    .map(|coefficient| Value::element(domain, coefficient))
                    .collect(),
                Dmp::N(children) => children.iter().map(|child| visit(child, domain)).collect(),
            })
        }
        visit(&self.rep, &self.dom)
    }

    /// Public shallow list conversion: only the outer tuple becomes a list.
    pub fn to_list(&self) -> Value {
        match self.representation() {
            Value::Tuple(values) => Value::List(values),
            value => value,
        }
    }

    /// Original native coefficient at a dense exponent, if trusted storage
    /// carried one. Missing terms use the declared domain's zero.
    pub fn raw_coefficient(&self, monomial: &[usize]) -> Option<Value> {
        let mut current = self.raw_rep.as_ref()?;
        for exponent in monomial {
            let values = match current {
                Value::List(values) | Value::Tuple(values) => values,
                _ => return None,
            };
            current = values.get(values.len().checked_sub(exponent + 1)?)?;
        }
        Some(current.clone())
    }

    pub fn edge(&self, leading: bool) -> Value {
        let mut current = self.representation();
        loop {
            match current {
                Value::List(values) | Value::Tuple(values) => {
                    let selected = if leading {
                        values.first()
                    } else {
                        values.last()
                    };
                    let Some(selected) = selected else {
                        return Value::element(&self.dom, self.dom.zero());
                    };
                    current = selected.clone();
                }
                coefficient => return coefficient,
            }
        }
    }

    pub fn py_repr(&self) -> Result<String> {
        Ok(format!(
            "{}({}, {})",
            self.class_name(),
            self.to_list().py_repr()?,
            self.dom.name()
        ))
    }
}

//! Adapter-independent monomial receiver storage and constructor parsing.
//! Generators are retained values, not names: assumptions and runtime identity
//! must survive rebuilding a monomial and crossing the C boundary.
use crate::{Ctx, Result, Value, shared::Shared};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::{Error, Integer};

#[derive(Clone)]
pub struct Monomial {
    pub exponents: Vec<Integer>,
    pub generators: Value,
}
pub type State = Shared<Monomial>;

pub fn sequence(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    match value {
        Value::List(values) | Value::Tuple(values) => Ok(Some(values.clone())),
        _ => ctx.host.iter_items(value, false),
    }
}

pub fn state(exponents: Vec<Integer>, generators: Value) -> State {
    Shared::new(
        "Monomial",
        Monomial {
            exponents,
            generators,
        },
    )
}

pub fn snapshot(state: &State) -> Result<Monomial> {
    Ok(state
        .lock()
        .map_err(|_| Error::Runtime("monomial state poisoned".into()))?
        .clone())
}

/// Match the public constructor's `tuple(map(int, monom))`, including signed
/// arbitrary-precision integers. A symbolic/string input uses the existing
/// shared polynomial-expression parser, not a frontend implementation.
pub fn construct(ctx: &Ctx<'_>, monom: Value, generators: Value) -> Result<State> {
    if !matches!(&monom, Value::Str(_)) {
        if let Some(items) = sequence(ctx, &monom)? {
            let exponents = items
                .iter()
                .map(|item| ctx.host.int(item))
                .collect::<Result<Vec<_>>>()?;
            return Ok(state(exponents, generators));
        }
    }
    let generators = crate::owned_data::projection(&generators)?;
    let kwargs: Vec<(String, Value)> = if generators.is_none() {
        vec![]
    } else {
        vec![("gens".into(), generators)]
    };
    let op = &super::polyutils::DICT_FROM_EXPR;
    let expression = ctx.host.sympify(ctx.core, &monom)?;
    let args = crate::bind(op, vec![expression], kwargs)?;
    let Value::Tuple(mut parts) = op.run(ctx, &args)? else {
        unreachable!("dict_from_expr result")
    };
    let generators = parts.pop().expect("generators");
    let Value::Dict(mut terms) = parts.pop().expect("terms") else {
        unreachable!("dict_from_expr terms")
    };
    if terms.len() == 1 {
        let (exponents, coefficient) = terms.pop().unwrap();
        if ctx.convert(&coefficient)? == ctx.core.one() {
            let exponents = ctx
                .host
                .tuple_items(&exponents)?
                .iter()
                .map(|item| ctx.host.int(item))
                .collect::<Result<Vec<_>>>()?;
            return Ok(state(exponents, generators));
        }
    }
    Err(Error::InvalidArgument(format!(
        "Expected a monomial got {}",
        ctx.host.to_str(&monom)?
    ))
    .into())
}

impl Monomial {
    pub fn exponent_value(&self) -> Value {
        Value::Tuple(self.exponents.iter().cloned().map(Value::Int).collect())
    }
    /// Source monomial helpers zip to the shorter tuple; they do not require
    /// equal lengths or narrow exponents to machine-sized unsigned monomials.
    pub fn multiply(&self, other: &[Integer]) -> Self {
        Self {
            exponents: self
                .exponents
                .iter()
                .zip(other)
                .map(|(a, b)| a.add(b))
                .collect(),
            generators: self.generators.clone(),
        }
    }
    pub fn gcd(&self, other: &[Integer]) -> Self {
        Self {
            exponents: self
                .exponents
                .iter()
                .zip(other)
                .map(|(a, b)| a.min(b).clone())
                .collect(),
            generators: self.generators.clone(),
        }
    }
    pub fn lcm(&self, other: &[Integer]) -> Self {
        Self {
            exponents: self
                .exponents
                .iter()
                .zip(other)
                .map(|(a, b)| a.max(b).clone())
                .collect(),
            generators: self.generators.clone(),
        }
    }
    pub fn quotient(&self, other: &[Integer]) -> Option<Self> {
        let exponents = self
            .exponents
            .iter()
            .zip(other)
            .map(|(a, b)| a.sub(b))
            .collect::<Vec<_>>();
        exponents
            .iter()
            .all(|e| e >= &Integer::from(0))
            .then(|| Self {
                exponents,
                generators: self.generators.clone(),
            })
    }
    pub fn pow(&self, exponent: &Integer) -> Self {
        Self {
            exponents: self.exponents.iter().map(|a| a.mul(exponent)).collect(),
            generators: self.generators.clone(),
        }
    }
    pub fn as_expr(&self, ctx: &Ctx<'_>, override_generators: Option<Value>) -> Result<Value> {
        let generators = match override_generators {
            Some(value) if ctx.host.truthy(&value)? => value,
            _ => self.generators.clone(),
        };
        if !ctx.host.truthy(&generators)? {
            return Err(Error::InvalidArgument(format!(
                "Cannot convert {} to an expression without generators",
                self.display(ctx)?
            ))
            .into());
        }
        let generators = sequence(ctx, &generators)?.ok_or_else(|| {
            Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(&generators)
            ))
        })?;
        let factors = generators
            .iter()
            .zip(&self.exponents)
            .map(|(generator, exponent)| {
                Ok(ctx.core.pow(
                    &ctx.convert(generator)?,
                    &ctx.core.integer(exponent.clone()),
                )?)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.core.mul(factors)?))
    }
    pub fn display(&self, ctx: &Ctx<'_>) -> Result<String> {
        if ctx.host.truthy(&self.generators)? {
            let generators = sequence(ctx, &self.generators)?.ok_or_else(|| {
                Error::Type(format!(
                    "'{}' object is not iterable",
                    ctx.host.type_name(&self.generators)
                ))
            })?;
            generators
                .iter()
                .zip(&self.exponents)
                .map(|(g, e)| Ok(format!("{}**{e}", ctx.host.to_str(g)?)))
                .collect::<Result<Vec<_>>>()
                .map(|parts| parts.join("*"))
        } else {
            Ok(format!("Monomial({})", self.exponent_value().py_repr()?))
        }
    }
}

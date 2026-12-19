//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::NativeError;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use bela_core::Error;
use bela_polys::matrices::{Rep, SMat};

/// `is_sq_maxrank_HNF(dm)`
pub static IS_SQ_MAXRANK_HNF: Op = Op::function(
    "is_sq_maxrank_HNF",
    "sympy.polys.numberfields.modules.is_sq_maxrank_HNF",
    &[pos("dm", Ty::Any)],
    Ty::Any,
    is_sq_maxrank_hnf,
);

fn is_sq_maxrank_hnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let dm = c
        .domain_matrix(&a.value(0))?
        .ok_or_else(|| Error::Type("expected DomainMatrix".into()))?;
    Ok(Value::Bool(
        bela_polys::numberfields::modules::is_sq_maxrank_hnf(&dm.to_dense()),
    ))
}

/// `sympy_dict_to_dm(eqs_coeffs, eqs_rhs, syms)`
pub static SYMPY_DICT_TO_DM: Op = Op::function(
    "sympy_dict_to_dm",
    "sympy.polys.matrices.linsolve.sympy_dict_to_dm",
    &[
        pos("eqs_coeffs", Ty::Any),
        pos("eqs_rhs", Ty::Any),
        pos("syms", Ty::Any),
    ],
    Ty::Any,
    sympy_dict_to_dm,
);

fn sympy_dict_to_dm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let equations = super::domainmatrix::items(c, &a.value(0))?;
    let rhs = super::domainmatrix::items(c, &a.value(1))?;
    let syms = super::domainmatrix::items(c, &a.value(2))?;
    let mut dicts = Vec::with_capacity(equations.len());
    for eq in &equations {
        match c.items(eq)? {
            Some(crate::context::Items::Mapping(kv)) => dicts.push(kv),
            _ => return Err(Error::Type("expected a coefficient mapping".into()).into()),
        }
    }
    // Deduplicate before sympification: e.g. builtin 1 and 1.0 compare equal,
    // whereas SymPy Integer(1) and Float(1) do not. RHS elements enter first.
    let mut values = Vec::<Value>::new();
    let mut hashes = Vec::new();
    for v in rhs
        .iter()
        .chain(dicts.iter().flat_map(|d| d.iter().map(|(_, v)| v)))
    {
        let hash = c.host.hash_value(v)?;
        let mut found = false;
        for (old, old_hash) in values.iter().zip(&hashes) {
            if *old_hash == hash && c.host.eq(old, v)? {
                found = true;
                break;
            }
        }
        if !found {
            hashes.push(hash);
            values.push(v.clone());
        }
    }
    let exprs = values
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let opts = bela_polytools::options::PolyOpts {
        field: true,
        extension: true,
        ..Default::default()
    };
    let (dom, coefs) = c.detached(|| c.core.construct_domain_opts(&exprs, &opts))?;
    let elem = |v: &Value| -> Result<_> {
        for (i, old) in values.iter().enumerate() {
            if c.host.eq(old, v)? {
                return Ok(coefs[i].clone());
            }
        }
        Err(Error::InvalidArgument("coefficient not found".into()).into())
    };
    let mut rows = BTreeMap::new();
    for (eq, rhs) in dicts.iter().zip(&rhs) {
        let mut row = BTreeMap::new();
        for (symbol, coefficient) in eq {
            // dict(zip(syms, range(nsyms))) keeps the LAST duplicate index.
            let mut index = None;
            for (j, sym) in syms.iter().enumerate() {
                if c.host.eq(symbol, sym)? {
                    index = Some(j);
                }
            }
            let j = index.ok_or_else(|| NativeError::Key {
                key: symbol.clone(),
                message: c.host.repr(symbol).unwrap_or_default(),
            })?;
            row.insert(j, elem(coefficient)?);
        }
        if c.truthy(rhs)? {
            row.insert(syms.len(), dom.neg(&elem(rhs)?));
        }
        // Preserve explicit zero coefficients and compact only empty mappings,
        // while retaining the ORIGINAL equation count in the declared shape.
        if !row.is_empty() {
            rows.insert(rows.len(), row);
        }
    }
    Ok(Value::MatrixRep(Arc::new(Rep::Sparse(SMat {
        a: rows,
        rows: equations.len(),
        cols: syms.len() + 1,
        dom,
    }))))
}

crate::register_ops! {
    IS_SQ_MAXRANK_HNF,
    SYMPY_DICT_TO_DM,
}

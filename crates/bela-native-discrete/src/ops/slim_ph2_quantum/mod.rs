//! PH2 shared sequence/circuit quantum dispatch. State remains in QArg and
//! the existing engine algorithms; adapters only transport runtime values.
use crate::op::{Ty, pos, varargs, varkw};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_physics::prelude::*;
use bela_physics::quantum::gate::{circuitutils as cu, identitysearch as ids};
use bela_physics::quantum::{self as q, Opts, QArg};

/// Keep the historical PH2 wire codec at its own boundary. Existing native
/// public operations retain their established argument codec unchanged.
pub(super) fn argument(ctx: &Ctx<'_>, value: &Value) -> Result<QArg> {
    if let Some(argument) = ctx.host.quantum_argument(value)? {
        return Ok(argument.into_inner::<QArg>());
    }
    crate::ops::quantum::argument(ctx, value)
}

fn function(ctx: &Ctx<'_>, name: &str, args: &[Value], a: Vec<QArg>, opts: Opts) -> Result<Value> {
    let c = &ctx.core;
    let get = |i: usize| a.get(i).cloned().unwrap_or(QArg::None);
    let expr = |i: usize| -> Result<Expr> {
        ctx.sympify_expr(
            args.get(i)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?,
        )
    };
    let ex = |r: bela_core::Result<Expr>| r.map(QArg::Expr);
    let r = match name {
        "measure_all" => pairs(c.measure_all(&expr(0)?, &get(1), get(2).truthy())),
        "measure_partial" => {
            let bits = int_list(&get(1));
            pairs(c.measure_partial(&expr(0)?, &bits, &get(2), get(3).truthy()))
        }
        "measure_partial_oneshot" => {
            let bits = int_list(&get(1));
            c.measure_partial_oneshot(&expr(0)?, &bits, &get(2), &expr(3)?)
                .map(|r| r.map(QArg::Expr).unwrap_or(QArg::None))
        }
        "apply_grover" => {
            let it = match get(2) {
                QArg::None => None,
                _ => Some(expr(2)?),
            };
            // (No gate is built for a nonpositive number of qubits.)
            let v = match get(0) {
                QArg::Expr(v) => v,
                _ => c.zero(),
            };
            ex(c.apply_grover(&v, int(&get(1))?, it.as_ref()))
        }
        "represent_dtype" => Ok(QArg::Str(q::sho1d::numpy_dtype(&expr(0)?).to_string())),
        "measure_all_oneshot" => ex(c.measure_all_oneshot(&expr(0)?, &get(1), &expr(2)?)),
        "get_matrix" => match get(0) {
            QArg::Str(name) => ex(c.get_cached_matrix(&name, &get(1))),
            _ => return Err(Error::Type("matrix name expected".into()).into()),
        },
        "represent_zbasis" => {
            let exprs = |q: &QArg| -> Vec<Expr> {
                match q {
                    QArg::List(v) => v.iter().filter_map(QArg::sympified).collect(),
                    other => other.sympified().into_iter().collect(),
                }
            };
            ex(c.represent_zbasis(
                &exprs(&get(0)),
                &exprs(&get(1)),
                &expr(2)?,
                &expr(3)?,
                &get(4),
            ))
        }
        "shor" => ex(c.shor(int(&get(0))?, int(&get(1))?)),
        "shor_period_find" => ex(c.shor_period_find(int(&get(0))?, int(&get(1))?)),
        "qasm_trim" => Ok(QArg::Str(
            q::gate::qasm::trim(&string(&get(0))?).to_string(),
        )),
        "qasm_fixcommand" => Ok(QArg::Str(q::gate::qasm::fixcommand(&string(&get(0))?))),
        "qasm_stripquotes" => Ok(QArg::Str(q::gate::qasm::stripquotes(&string(&get(0))?))),
        "qasm_fullsplit" => q::gate::qasm::fullsplit(&string(&get(0))?).map(|(c, rest)| {
            QArg::List(vec![
                QArg::Str(c),
                QArg::List(rest.into_iter().map(QArg::Str).collect()),
            ])
        }),
        "qasm_nonblank" => Ok(QArg::List(
            q::gate::qasm::nonblank(&strings(&get(0))?)
                .into_iter()
                .map(QArg::Str)
                .collect(),
        )),
        "qasm_get_index" => {
            q::gate::qasm::get_index(&string(&get(0))?, &strings(&get(1))?).map(QArg::Int)
        }
        "qasm_flip_index" => Ok(QArg::Int(q::gate::qasm::flip_index(
            int(&get(0))?,
            int(&get(1))?,
        ))),
        "kmp_table" => Ok(QArg::List(
            cu::kmp_table(&cu::circuit_items(&get(0))?)
                .into_iter()
                .map(QArg::Int)
                .collect(),
        )),
        "convert_to_symbolic_indices" => {
            let seq = cu::circuit_items(&get(0))?;
            let mut st = cu::SymbolicIndices {
                cur: expr(1)?,
                map: pairs_of(&get(2)),
                symbols: exprs_of_list(&get(3)),
                used: 0,
            };
            let top = get(4).truthy();
            c.convert_to_symbolic_indices(&seq, &mut st, top).map(|s| {
                QArg::List(vec![
                    QArg::List(s),
                    pairs_to(st.map),
                    QArg::Expr(st.cur),
                    QArg::Int(st.used as i64),
                ])
            })
        }
        "circuit_leaves" => Ok(QArg::Int(
            cu::count_leaves(&cu::circuit_items(&get(0))?) as i64
        )),
        "convert_to_real_indices" => {
            let seq = cu::circuit_items(&get(0))?;
            c.convert_to_real_indices(&seq, &pairs_of(&get(1)))
                .map(QArg::List)
        }
        "is_scalar_matrix" => {
            let circ = exprs_of_list(&get(0));
            c.is_scalar_matrix(&circ, int(&get(1))?, get(2).truthy())
                .map(QArg::Bool)
        }
        "gate_rule_op" => {
            let (l, r) = (exprs_of_list(&get(0)), exprs_of_list(&get(1)));
            c.gate_rule_op(&l, &r, get(2).truthy(), get(3).truthy())
                .map(|o| o.map(rule_to).unwrap_or(QArg::None))
        }
        "generate_gate_rules" => {
            let seq = ids::Seq::of(&get(0))?;
            let muls = get(1).truthy();
            c.generate_gate_rules(&seq).map(|rules| {
                if muls {
                    let n = matches!(seq, ids::Seq::Number);
                    QArg::Set(
                        rules
                            .into_iter()
                            .map(|(l, r)| {
                                let m = |v: Vec<Expr>| if n { c.one() } else { c.circuit_mul(v) };
                                QArg::List(vec![QArg::Expr(m(l)), QArg::Expr(m(r))])
                            })
                            .collect(),
                    )
                } else {
                    QArg::Set(rules.into_iter().map(rule_to).collect())
                }
            })
        }
        "generate_equivalent_ids" => {
            let seq = ids::Seq::of(&get(0))?;
            let muls = get(1).truthy();
            c.generate_equivalent_ids(&seq).map(|r| match r {
                None => QArg::Set(vec![QArg::Expr(c.one())]),
                Some(v) => QArg::Set(
                    v.into_iter()
                        .map(|id| {
                            if muls {
                                QArg::Expr(c.circuit_mul(id))
                            } else {
                                QArg::List(id.into_iter().map(QArg::Expr).collect())
                            }
                        })
                        .collect(),
                ),
            })
        }
        "is_reducible" => {
            let circ = exprs_of_list(&get(0));
            let (b, e) = (int(&get(2))?, int(&get(3))?);
            c.is_reducible(&circ, int(&get(1))?, b.max(0) as usize, e.max(0) as usize)
                .map(QArg::Bool)
        }
        "is_degenerate" => {
            let ids: Vec<Vec<Expr>> = match get(0) {
                QArg::List(v) | QArg::Set(v) => v
                    .iter()
                    .filter_map(|x| x.expr().map(|e| e.args().to_vec()))
                    .collect(),
                _ => vec![],
            };
            c.is_degenerate(&ids, &exprs_of_list(&get(1)))
                .map(QArg::Bool)
        }
        "bfs_identity_search" => {
            let gates = exprs_of_list(&get(0));
            let depth = match get(2) {
                QArg::None => None,
                d => Some(int(&d)?),
            };
            c.bfs_identity_search(&gates, int(&get(1))?, depth, get(3).truthy())
                .map(|v| QArg::Set(v.into_iter().map(QArg::Expr).collect()))
        }
        "flatten_ids" => {
            let ids = exprs_of_list(&get(0));
            c.flatten_ids(&ids).map(|v| {
                QArg::List(
                    v.into_iter()
                        .map(|id| QArg::List(id.into_iter().map(QArg::Expr).collect()))
                        .collect(),
                )
            })
        }
        "commutator_doit" => ex(c.commutator_doit_hints(&expr(0)?, true, &opts)),
        "gate_normalized" => {
            q::gate::set_normalized(get(0).truthy());
            Ok(QArg::None)
        }
        _ => return Err(Error::Type(format!("unknown function {name}")).into()),
    };
    super::slim_ph2_quantum_objects::result(ctx, r?)
}

/// `[(a, b), ...]` as a list of pairs.
fn pairs(r: bela_core::Result<Vec<(Expr, Expr)>>) -> bela_core::Result<QArg> {
    r.map(|v| {
        QArg::List(
            v.into_iter()
                .map(|(a, b)| QArg::List(vec![QArg::Expr(a), QArg::Expr(b)]))
                .collect(),
        )
    })
}

/// The expressions of a sequence argument.
fn exprs_of_list(q: &QArg) -> Vec<Expr> {
    match q {
        QArg::List(v) | QArg::Set(v) => v.iter().filter_map(QArg::sympified).collect(),
        QArg::Expr(e) => vec![e.clone()],
        _ => vec![],
    }
}

/// Key/value pairs (a dict's items as a list of pairs).
fn pairs_of(q: &QArg) -> Vec<(Expr, Expr)> {
    match q {
        QArg::List(v) => v
            .iter()
            .filter_map(|p| match p {
                QArg::List(kv) if kv.len() == 2 => Some((kv[0].sympified()?, kv[1].sympified()?)),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

fn pairs_to(v: Vec<(Expr, Expr)>) -> QArg {
    QArg::List(
        v.into_iter()
            .map(|(k, x)| QArg::List(vec![QArg::Expr(k), QArg::Expr(x)]))
            .collect(),
    )
}

/// A gate rule as a pair of tuples.
fn rule_to((l, r): (Vec<Expr>, Vec<Expr>)) -> QArg {
    QArg::List(vec![
        QArg::List(l.into_iter().map(QArg::Expr).collect()),
        QArg::List(r.into_iter().map(QArg::Expr).collect()),
    ])
}

/// A Python str argument.
fn string(q: &QArg) -> Result<String> {
    match q {
        QArg::Str(s) => Ok(s.clone()),
        _ => Err(Error::Type("str expected".into()).into()),
    }
}

/// A sequence of Python strs.
fn strings(q: &QArg) -> Result<Vec<String>> {
    match q {
        QArg::List(v) => v.iter().map(string).collect(),
        _ => Err(Error::Type("sequence of str expected".into()).into()),
    }
}

/// A Python int argument.
fn int(q: &QArg) -> Result<i64> {
    match q {
        QArg::Int(i) => Ok(*i),
        QArg::Expr(e) => {
            q::qubit::int_of(e).ok_or_else(|| Error::Type("integer expected".into()).into())
        }
        _ => Err(Error::Type("integer expected".into()).into()),
    }
}

/// A Python int or a sequence of them.
fn int_list(q: &QArg) -> Vec<i64> {
    let one = |x: &QArg| match x {
        QArg::Int(i) => Some(*i),
        QArg::Expr(e) => q::qubit::int_of(e),
        _ => None,
    };
    match q {
        QArg::List(v) => v.iter().filter_map(one).collect(),
        other => one(other).into_iter().collect(),
    }
}

pub static FUNCTION: Op = Op::function(
    "_q_fn",
    "sympy_bela._runtime._q_fn",
    &[
        pos("name", Ty::Str),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let name = c.string(&a.value(0), "name")?;
        let args = a
            .varargs
            .iter()
            .map(|v| argument(c, v))
            .collect::<Result<Vec<_>>>()?;
        let opts = a
            .varkw
            .iter()
            .map(|(k, v)| Ok((k.clone(), argument(c, v)?)))
            .collect::<Result<Opts>>()?;
        function(c, &name, &a.varargs, args, opts)
    },
);
crate::register_ops! { FUNCTION, }

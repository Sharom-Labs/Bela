//! Primitive operations on circuits (`circuitutils.py`): finding and
//! replacing subcircuits (Knuth-Morris-Pratt) and converting between
//! real and symbolic qubit indices.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Error;
use crate::order::sympy_args;
use crate::quantum::registry::{QArg, QRole, is};
use crate::{Expr, Node, Result};

/// `a == b` of circuit items.
fn same(a: &QArg, b: &QArg) -> bool {
    match (a, b) {
        (QArg::Expr(x), QArg::Expr(y)) => x == y,
        (QArg::Str(x), QArg::Str(y)) => x == y,
        (QArg::Int(x), QArg::Int(y)) => x == y,
        (QArg::Int(i), QArg::Expr(e)) | (QArg::Expr(e), QArg::Int(i)) => {
            crate::quantum::qubit::int_of(e) == Some(*i)
        }
        (QArg::Bool(x), QArg::Bool(y)) => x == y,
        (QArg::List(x), QArg::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        _ => false,
    }
}

/// A circuit argument as its items: a `Mul`'s factors or the sequence.
pub fn circuit_items(c: &QArg) -> Result<Vec<QArg>> {
    match c {
        QArg::List(v) => Ok(v.clone()),
        QArg::Expr(e) if matches!(e.node(), Node::Mul(_)) => {
            Ok(sympy_args(e).into_iter().map(QArg::Expr).collect())
        }
        QArg::Str(s) => Ok(s.chars().map(|c| QArg::Str(c.to_string())).collect()),
        QArg::Expr(e) => Err(Error::Type(format!(
            "object of type '{}' has no len()",
            crate::quantum::qexpr::class_name(e)
        ))),
        _ => Err(Error::Type("a circuit expected".into())),
    }
}

/// `kmp_table(word)`.
pub fn kmp_table(word: &[QArg]) -> Vec<i64> {
    kmp_table_by::<std::convert::Infallible>(|| Ok(word.len()), |a, b| Ok(same(&word[a], &word[b])))
        .expect("infallible circuit indexing")
}

/// The same KMP kernel over retained sequence reads. Length and equality
/// remain live: a user comparison may mutate the input between reads.
pub fn kmp_table_by<E>(
    mut len: impl FnMut() -> std::result::Result<usize, E>,
    mut equal: impl FnMut(usize, usize) -> std::result::Result<bool, E>,
) -> std::result::Result<Vec<i64>, E> {
    let mut pos = 2;
    let mut cnd = 0usize;
    let mut table = vec![-1i64, 0];
    while pos < len()? {
        if equal(pos - 1, cnd)? {
            cnd += 1;
            table.push(cnd as i64);
            pos += 1;
        } else if cnd > 0 {
            cnd = table[cnd] as usize;
        } else {
            table.push(0);
            pos += 1;
        }
    }
    Ok(table)
}

/// `find_subcircuit(circuit, subcircuit, start, end)`.
pub fn find_subcircuit(circuit: &[QArg], sub: &[QArg], start: i64, end: i64) -> i64 {
    if sub.is_empty() || sub.len() > circuit.len() {
        return -1;
    }
    let end = if end < 1 { circuit.len() as i64 } else { end };
    let mut pos = start;
    let mut index = 0i64;
    let table = kmp_table(sub);
    while pos + index < end {
        let at = (pos + index) as usize;
        let Some(item) = circuit.get(at) else {
            return -1;
        };
        if same(&sub[index as usize], item) {
            index += 1;
        } else {
            let t = table[index as usize];
            pos = pos + index - t;
            index = if t > -1 { t } else { 0 };
        }
        if index as usize == sub.len() {
            return pos;
        }
    }
    -1
}

/// `replace_subcircuit(circuit, subcircuit, replace, pos)`.
pub fn replace_subcircuit(circuit: &[QArg], sub: &[QArg], replace: &[QArg], pos: i64) -> Vec<QArg> {
    let pos = pos.max(0);
    let loc = find_subcircuit(circuit, sub, pos, 0);
    if loc < 0 {
        return circuit.to_vec();
    }
    let loc = loc as usize;
    let mut out = circuit[..loc].to_vec();
    out.extend_from_slice(replace);
    out.extend_from_slice(&circuit[(loc + sub.len()).min(circuit.len())..]);
    out
}

/// The state of `convert_to_symbolic_indices`: the map from symbolic to
/// real indices and the supply of fresh symbols.
pub struct SymbolicIndices {
    pub map: Vec<(Expr, Expr)>,
    pub symbols: Vec<Expr>,
    pub used: usize,
    pub cur: Expr,
}

impl SymbolicIndices {
    fn lookup(&self, real: &Expr) -> Option<Expr> {
        // `inv_map`: the last symbol mapped to the index wins.
        self.map
            .iter()
            .rev()
            .find(|(_, r)| r == real)
            .map(|(s, _)| s.clone())
    }
}

/// The number of leaves (indices) of a circuit's items.
pub fn count_leaves(items: &[QArg]) -> usize {
    items
        .iter()
        .map(|i| match i {
            QArg::List(v) => count_leaves(v),
            QArg::Expr(e)
                if is(e, QRole::Gate)
                    || matches!(e.node(), Node::Compound(crate::Compound::Tuple, _)) =>
            {
                count_leaves(&e.args().iter().cloned().map(QArg::Expr).collect::<Vec<_>>())
            }
            _ => 1,
        })
        .sum()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateCircuitutilsContext {
    /// `convert_to_symbolic_indices(seq, ...)` of the items `seq`; `top`
    /// whether this is the outer call without a generator (where a bare
    /// index can't be numbered).
    fn convert_to_symbolic_indices(
        &self,
        seq: &[QArg],
        st: &mut SymbolicIndices,
        top_without_gen: bool,
    ) -> Result<Vec<QArg>>;
    /// `convert_to_real_indices(seq, qubit_map)`.
    fn convert_to_real_indices(&self, seq: &[QArg], map: &[(Expr, Expr)]) -> Result<Vec<QArg>>;
}

impl QuantumGateCircuitutilsContext for crate::Context {
    fn convert_to_symbolic_indices(
        &self,
        seq: &[QArg],
        st: &mut SymbolicIndices,
        top_without_gen: bool,
    ) -> Result<Vec<QArg>> {
        let mut out = vec![];
        for item in seq {
            let gate = item.expr().filter(|e| is(e, QRole::Gate)).cloned();
            let sym_item = if let Some(g) = &gate {
                let inner: Vec<QArg> = g.args().iter().cloned().map(QArg::Expr).collect();
                let s = self.convert_to_symbolic_indices(&inner, st, false)?;
                let args = s
                    .into_iter()
                    .map(crate::quantum::qexpr::qsympify)
                    .collect::<Result<Vec<_>>>()?;
                let Node::Opaque(class, _) = g.node() else {
                    unreachable!()
                };
                QArg::Expr(self.q_construct(class, args)?)
            } else {
                match item {
                    QArg::List(v) => QArg::List(self.convert_to_symbolic_indices(v, st, false)?),
                    QArg::Expr(e)
                        if matches!(e.node(), Node::Compound(crate::Compound::Tuple, _)) =>
                    {
                        let inner: Vec<QArg> = e.args().iter().cloned().map(QArg::Expr).collect();
                        QArg::List(self.convert_to_symbolic_indices(&inner, st, false)?)
                    }
                    _ => {
                        let real = item
                            .sympified()
                            .ok_or_else(|| Error::Type("an index expected".into()))?;
                        match st.lookup(&real) {
                            Some(s) => QArg::Expr(s),
                            None => {
                                if top_without_gen {
                                    return Err(Error::Type(
                                        "'NoneType' object is not an iterator".into(),
                                    ));
                                }
                                let s = st
                                    .symbols
                                    .get(st.used)
                                    .cloned()
                                    .ok_or_else(|| Error::Type("StopIteration".into()))?;
                                st.used += 1;
                                st.cur = s.clone();
                                st.map.push((s.clone(), real));
                                QArg::Expr(s)
                            }
                        }
                    }
                }
            };
            out.push(sym_item);
        }
        Ok(out)
    }
    fn convert_to_real_indices(&self, seq: &[QArg], map: &[(Expr, Expr)]) -> Result<Vec<QArg>> {
        let mut out = vec![];
        for item in seq {
            let gate = item.expr().filter(|e| is(e, QRole::Gate)).cloned();
            let real = if let Some(g) = &gate {
                let inner: Vec<QArg> = g.args().iter().cloned().map(QArg::Expr).collect();
                let r = self.convert_to_real_indices(&inner, map)?;
                let args = r
                    .into_iter()
                    .map(crate::quantum::qexpr::qsympify)
                    .collect::<Result<Vec<_>>>()?;
                let Node::Opaque(class, _) = g.node() else {
                    unreachable!()
                };
                QArg::Expr(self.q_construct(class, args)?)
            } else {
                match item {
                    QArg::List(v) => QArg::List(self.convert_to_real_indices(v, map)?),
                    QArg::Expr(e)
                        if matches!(e.node(), Node::Compound(crate::Compound::Tuple, _)) =>
                    {
                        let inner: Vec<QArg> = e.args().iter().cloned().map(QArg::Expr).collect();
                        QArg::List(self.convert_to_real_indices(&inner, map)?)
                    }
                    _ => {
                        let key = item
                            .sympified()
                            .ok_or_else(|| Error::Type("an index expected".into()))?;
                        let v = map
                            .iter()
                            .find(|(k, _)| *k == key)
                            .map(|(_, v)| v.clone())
                            .ok_or_else(|| Error::KeyExpr(key.clone()))?;
                        QArg::Expr(v)
                    }
                }
            };
            out.push(real);
        }
        Ok(out)
    }
}

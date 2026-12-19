//! The coupled spin eigenstates (`CoupledSpinState`): `JxKetCoupled`,
//! `JxBraCoupled`, ..., `JzBraCoupled`: construction and its checks, the
//! coupling scheme (`_build_coupled`), Hilbert spaces and representations.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Axis;
use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::opaque::OpaqueClass;
use crate::quantum::qexpr::{class_name, qsympify};
use crate::quantum::registry::{Opts, QArg, QRole, info};
use crate::quantum::represent::as_matrix;
use crate::{Compound, Context, Expr, Node, Result};

/// `coupled_n`: the spaces (1-based) of the two sides of each coupling.
pub type CoupledN = Vec<(Vec<i64>, Vec<i64>)>;

/// The coupled class of a spin state class (`coupled_class()`).
pub(crate) fn coupled_class(r: QRole) -> Option<QRole> {
    Some(match r {
        QRole::JxKet => QRole::JxKetCoupled,
        QRole::JxBra => QRole::JxBraCoupled,
        QRole::JyKet => QRole::JyKetCoupled,
        QRole::JyBra => QRole::JyBraCoupled,
        QRole::JzKet => QRole::JzKetCoupled,
        QRole::JzBra => QRole::JzBraCoupled,
        _ => return None,
    })
}

/// The uncoupled class of a coupled spin state class
/// (`uncoupled_class()`).
pub(crate) fn uncoupled_class(r: QRole) -> Option<QRole> {
    Some(match r {
        QRole::JxKetCoupled => QRole::JxKet,
        QRole::JxBraCoupled => QRole::JxBra,
        QRole::JyKetCoupled => QRole::JyKet,
        QRole::JyBraCoupled => QRole::JyBra,
        QRole::JzKetCoupled => QRole::JzKet,
        QRole::JzBraCoupled => QRole::JzBra,
        _ => return None,
    })
}

/// The axis of a (coupled or uncoupled) spin state class.
pub(crate) fn axis_of(r: QRole) -> Option<Axis> {
    Some(match r {
        QRole::JxKet | QRole::JxBra | QRole::JxKetCoupled | QRole::JxBraCoupled => Axis::X,
        QRole::JyKet | QRole::JyBra | QRole::JyKetCoupled | QRole::JyBraCoupled => Axis::Y,
        QRole::JzKet | QRole::JzBra | QRole::JzKetCoupled | QRole::JzBraCoupled => Axis::Z,
        _ => return None,
    })
}

/// The spin state class (`JxKet`, ..., `JzBraCoupled`) of `e`'s class.
pub(crate) fn spin_class(e: &Expr) -> Option<QRole> {
    info(e)?
        .roles
        .iter()
        .copied()
        .find(|r| axis_of(*r).is_some())
}

/// A Python index (`int(x)`) of an integer.
fn index(x: &Expr) -> Result<i64> {
    match x.as_number() {
        Some(crate::number::Number::Integer(i)) => i
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large".into())),
        _ => Err(Error::Type(
            "list indices must be integers or slices, not ".to_string() + &class_name(x),
        )),
    }
}

/// `seq[i - 1]` with Python's negative indices.
fn at<T: Clone>(seq: &[T], i: i64) -> Result<T> {
    let n = seq.len() as i64;
    let k = if i - 1 < 0 { i - 1 + n } else { i - 1 };
    if k < 0 || k >= n {
        return Err(Error::Index("list index out of range".into()));
    }
    Ok(seq[k as usize].clone())
}

/// `_build_coupled(jcoupling, length)`: `(coupled_n, coupled_jn)`.
pub fn build_coupled(jcoupling: &[[Expr; 3]], length: usize) -> Result<(CoupledN, Vec<Expr>)> {
    let mut n_list: Vec<Vec<i64>> = (1..=length as i64).map(|n| vec![n]).collect();
    let mut coupled_jn = vec![];
    let mut coupled_n = vec![];
    for [n1, n2, j_new] in jcoupling {
        let (n1, n2) = (index(n1)?, index(n2)?);
        coupled_jn.push(j_new.clone());
        let (a, b) = (at(&n_list, n1)?, at(&n_list, n2)?);
        let mut n_sort: Vec<i64> = a.iter().chain(&b).copied().collect();
        n_sort.sort();
        coupled_n.push((a, b));
        let slot = n_sort[0] - 1;
        let len = n_list.len() as i64;
        let k = if slot < 0 { slot + len } else { slot };
        n_list[k as usize] = n_sort;
    }
    Ok((coupled_n, coupled_jn))
}

/// The `jcoupling` triples of a coupled state's label.
pub(crate) fn coupling_of(e: &Expr) -> Vec<[Expr; 3]> {
    e.args()[3]
        .args()
        .iter()
        .map(|t| {
            let a = t.args();
            [a[0].clone(), a[1].clone(), a[2].clone()]
        })
        .collect()
}

/// `(coupled_n, coupled_jn)` of a coupled state.
pub fn coupled_of(e: &Expr) -> Result<(CoupledN, Vec<Expr>)> {
    build_coupled(&coupling_of(e), e.args()[2].args().len())
}

/// The items of a Python sequence (list, tuple or `Tuple`).
fn seq_items(a: &QArg) -> Option<Vec<QArg>> {
    match a {
        QArg::List(v) => Some(v.clone()),
        QArg::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => {
            Some(e.args().iter().cloned().map(QArg::Expr).collect())
        }
        _ => None,
    }
}

/// `type(a).__name__`.
fn py_type(a: &QArg) -> String {
    match a {
        QArg::None => "NoneType".into(),
        QArg::Int(_) => "int".into(),
        QArg::Float(_) => "float".into(),
        QArg::Bool(_) => "bool".into(),
        QArg::Str(_) => "str".into(),
        QArg::List(_) => "tuple".into(),
        QArg::Set(_) => "set".into(),
        QArg::Class(_) => "type".into(),
        QArg::Object(_) | QArg::Foreign(_) => "object".into(),
        QArg::Expr(e) => class_name(e),
    }
}

/// `'%d' % x`: a number truncated to an integer.
fn pct_d(x: &Expr) -> String {
    match x.as_number() {
        Some(crate::number::Number::Integer(i)) => i.to_string(),
        Some(n) => format!("{}", n.to_f64().trunc() as i64),
        None => to_str(x),
    }
}

/// Whether `2*x == int(2*x)`.
fn twice_integral(c: &Context, x: &Expr) -> bool {
    let t = c.mul_(vec![c.integer(2), x.clone()]);
    match t.as_number() {
        Some(crate::number::Number::Integer(_)) => true,
        Some(n @ crate::number::Number::Float(_)) => n.to_f64().fract() == 0.0,
        _ => false,
    }
}

/// `x != int(x)` of a coupling index.
fn not_integral(x: &Expr) -> Result<bool> {
    match x.as_number() {
        Some(crate::number::Number::Integer(_)) => Ok(false),
        Some(n @ crate::number::Number::Float(_)) => Ok(n.to_f64().fract() != 0.0),
        Some(_) => Ok(true),
        None if crate::assume::is_number(x) => Ok(true),
        None => Err(Error::Type("Cannot convert symbols to int".into())),
    }
}

/// A SymPy integer as a Python index.
pub(crate) fn py_index(e: &Expr) -> Result<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large".into())),
        _ => Err(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            class_name(e)
        ))),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumSpinCoupledContext {
    /// `CoupledSpinState.__new__(cls, j, m, jn, *jcoupling)`.
    fn coupled_spin_state_new(&self, class: &OpaqueClass, args: &[QArg]) -> Result<Expr>;
}

impl QuantumSpinCoupledContext for crate::Context {
    fn coupled_spin_state_new(&self, class: &OpaqueClass, args: &[QArg]) -> Result<Expr> {
        if args.len() < 3 {
            let missing = ["j", "m", "jn"][args.len()..]
                .iter()
                .map(|s| format!("'{s}'"))
                .collect::<Vec<_>>();
            let names = match missing.as_slice() {
                [a] => a.clone(),
                [a, b] => format!("{a} and {b}"),
                [a, b, c] => format!("{a}, {b}, and {c}"),
                _ => unreachable!(),
            };
            return Err(Error::Type(format!(
                "CoupledSpinState.__new__() missing {} required positional argument{}: {names}",
                missing.len(),
                if missing.len() == 1 { "" } else { "s" }
            )));
        }
        let j = qsympify(args[0].clone())?;
        let m = qsympify(args[1].clone())?;
        // `SpinState(j, m)` checks j and m.
        self.spin_state_new(class, &[j.clone(), m.clone()])?;
        let jn_arg = &args[2];
        let rest = &args[3..];
        let jcoupling_arg = match rest.len() {
            0 => {
                let jn = seq_items(jn_arg).ok_or_else(|| {
                    Error::Type(format!("object of type '{}' has no len()", py_type(jn_arg)))
                })?;
                let mut v = vec![];
                for n in 2..jn.len() {
                    let s = jn[..n]
                        .iter()
                        .cloned()
                        .map(qsympify)
                        .collect::<Result<Vec<_>>>()?;
                    v.push(QArg::List(vec![
                        QArg::Int(1),
                        QArg::Int(n as i64),
                        QArg::Expr(self.add_(s)),
                    ]));
                }
                v.push(QArg::List(vec![
                    QArg::Int(1),
                    QArg::Int(jn.len() as i64),
                    QArg::Expr(j.clone()),
                ]));
                QArg::List(v)
            }
            1 => rest[0].clone(),
            n => {
                return Err(Error::Type(format!(
                    "CoupledSpinState only takes 3 or 4 arguments, got: {}",
                    n + 3
                )));
            }
        };
        let jn = seq_items(jn_arg).ok_or_else(|| {
            Error::Type(format!(
                "jn must be Tuple, list or tuple, got {}",
                py_type(jn_arg)
            ))
        })?;
        let jcoupling = seq_items(&jcoupling_arg).ok_or_else(|| {
            Error::Type(format!(
                "jcoupling must be Tuple, list or tuple, got {}",
                py_type(&jcoupling_arg)
            ))
        })?;
        let terms = jcoupling
            .iter()
            .map(seq_items)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                Error::Type("All elements of jcoupling must be list, tuple or Tuple".into())
            })?;
        if jn.len() - 1 != terms.len() {
            return Err(Error::InvalidArgument(format!(
                "jcoupling must have length of {}, got {}",
                jn.len() as i64 - 1,
                terms.len()
            )));
        }
        if !terms.iter().all(|t| t.len() == 3) {
            return Err(Error::InvalidArgument(
                "All elements of jcoupling must have length 3".into(),
            ));
        }
        let jn = jn.into_iter().map(qsympify).collect::<Result<Vec<_>>>()?;
        let mut jc: Vec<[Expr; 3]> = vec![];
        for t in terms {
            let [a, b, c]: [QArg; 3] = t.try_into().unwrap();
            jc.push([qsympify(a)?, qsympify(b)?, qsympify(c)?]);
        }
        let jn_t = self.tuple(&jn)?;
        let num = crate::assume::is_number;
        if jn.iter().any(|ji| num(ji) && !twice_integral(self, ji)) {
            return Err(Error::InvalidArgument(format!(
                "All elements of jn must be integer or half-integer, got: {}",
                to_str(&jn_t)
            )));
        }
        for [n1, n2, _] in &jc {
            if not_integral(n1)? || not_integral(n2)? {
                return Err(Error::InvalidArgument(
                    "Indices in jcoupling must be integers".into(),
                ));
            }
        }
        let len = self.integer(jn.len() as i64);
        let one = self.one();
        let out = |n: &Expr| self.is_lt(n, &one) == Some(true) || self.is_gt(n, &len) == Some(true);
        if jc.iter().any(|[n1, n2, _]| out(n1) || out(n2)) {
            return Err(Error::InvalidArgument(
                "Indices must be between 1 and the number of coupled spin spaces".into(),
            ));
        }
        if jc
            .iter()
            .any(|[_, _, ji]| num(ji) && !twice_integral(self, ji))
        {
            return Err(Error::InvalidArgument(
                "All coupled j values in coupling scheme must be integer or half-integer".into(),
            ));
        }
        let (coupled_n, coupled_jn) = build_coupled(&jc, jn.len())?;
        let mut jvals = jn.clone();
        for (n, (n1, n2)) in coupled_n.iter().enumerate() {
            let j1 = at(&jvals, *n1.iter().min().unwrap())?;
            let j2 = at(&jvals, *n2.iter().min().unwrap())?;
            let j3 = coupled_jn[n].clone();
            if num(&j1) && num(&j2) && num(&j3) {
                let msg = |what: &str| {
                    Error::InvalidArgument(format!(
                        "All couplings must have {what}, in coupling number {} got j1,j2,j3: {},{},{}",
                        n + 1,
                        pct_d(&j1),
                        pct_d(&j2),
                        pct_d(&j3)
                    ))
                };
                if self.is_lt(&self.add_(vec![j1.clone(), j2.clone()]), &j3) == Some(true) {
                    return Err(msg("j1+j2 >= j3"));
                }
                let d = self.func(crate::Func::Abs, &[self.sub_(&j1, &j2)])?;
                if self.is_gt(&d, &j3) == Some(true) {
                    return Err(msg("|j1+j2| <= j3"));
                }
            }
            let k = *n1.iter().chain(n2).min().unwrap();
            let len = jvals.len() as i64;
            let slot = if k - 1 < 0 { k - 1 + len } else { k - 1 };
            jvals[slot as usize] = j3;
        }
        if let Some([_, _, last]) = jc.last()
            && *last != j
        {
            return Err(Error::InvalidArgument(
                "Last j value coupled together must be the final j of the state".into(),
            ));
        }
        let jc_t = jc
            .iter()
            .map(|t| self.tuple(t))
            .collect::<Result<Vec<_>>>()?;
        self.q_raw(class, vec![j, m, jn_t, self.tuple(&jc_t)?])
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSpinCoupledContextInternal {
    /// `CoupledSpinState._eval_hilbert_space(label)`.
    fn coupled_hilbert_space(&self, e: &Expr) -> Result<Expr>;
    /// The first row of a coupled state's block in its representation:
    /// `j**2` or `(2*j - 1)*(2*j + 1)/4`.
    fn coupled_start(&self, j: &Expr) -> Result<Expr>;
    /// `CoupledSpinState._represent_coupled_base(**options)` with the
    /// angles given.
    fn coupled_represent_base(&self, e: &Expr, ang: [Expr; 3], opts: &Opts) -> Result<Expr>;
}

impl QuantumSpinCoupledContextInternal for crate::Context {
    fn coupled_hilbert_space(&self, e: &Expr) -> Result<Expr> {
        let j = self.add_(e.args()[2].args().to_vec());
        let two_j1 = self.add_(vec![
            self.mul_(vec![self.integer(2), j.clone()]),
            self.one(),
        ]);
        if crate::assume::is_number(&j) {
            let top = match two_j1.as_number() {
                Some(n) => n.to_f64().trunc() as i64,
                None => 0,
            };
            let spaces = (1..=top)
                .rev()
                .step_by(2)
                .map(|x| self.q_role_new(QRole::ComplexSpace, vec![self.integer(x)]))
                .collect::<Result<Vec<_>>>()?;
            return self.q_role_new(QRole::DirectSumHilbertSpace, spaces);
        }
        self.q_role_new(QRole::ComplexSpace, vec![two_j1])
    }
    fn coupled_start(&self, j: &Expr) -> Result<Expr> {
        let integral = matches!(j.as_number(), Some(crate::number::Number::Integer(_)))
            || j.as_number().is_some_and(|n| n.to_f64().fract() == 0.0);
        if integral {
            return Ok(self.pow_(j, &self.integer(2)));
        }
        let two_j = self.mul_(vec![self.integer(2), j.clone()]);
        Ok(self.div_(
            &self.mul_(vec![
                self.sub_(&two_j, &self.one()),
                self.add_(vec![self.one(), two_j.clone()]),
            ]),
            &self.integer(4),
        ))
    }
    fn coupled_represent_base(&self, e: &Expr, ang: [Expr; 3], opts: &Opts) -> Result<Expr> {
        let role = spin_class(e).ok_or_else(|| Error::Type("not a spin state".into()))?;
        let evect = uncoupled_class(role).unwrap();
        let a = e.args();
        let (j, m) = (&a[0], &a[1]);
        if !crate::assume::is_number(j) {
            return Err(Error::InvalidArgument(
                "State must not have symbolic j value to represent".into(),
            ));
        }
        let dim = self.hilbert_dimension(&self.q_hilbert_space(e)?)?;
        if !crate::assume::is_number(&dim) {
            return Err(Error::InvalidArgument(
                "State must not have symbolic j values to represent".into(),
            ));
        }
        let n = py_index(&dim)? as usize;
        let start = py_index(&self.coupled_start(j)?)? as usize;
        let block = self.spin_state_base(
            &self.q_role_new(evect, vec![j.clone(), m.clone()])?,
            ang,
            opts,
        )?;
        let block = as_matrix(&block).ok_or_else(|| Error::Type("expected a vector".into()))?;
        let mut data = vec![self.zero(); n];
        for (k, x) in block.data.into_iter().enumerate() {
            let row = start + k;
            if row >= n {
                return Err(Error::Index("Index out of range".into()));
            }
            data[row] = x;
        }
        Ok(self.mat(&Matrix::new(n, 1, data)))
    }
}

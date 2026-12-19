//! `BranchIter`: the lazy results of a branching rule on one expression.
//! Each strategy is a small state machine; the rules it combines are
//! called (and their results iterated) only as results are asked for.

use pyo3::prelude::*;
use pyo3::types::{PyIterator, PySet};

use super::super::fns::Fns;
use super::{Action, BKind, BranchRule, new_brule};

type Obj = Py<PyAny>;

/// The results of `brule(expr)`.
fn results<'py>(
    brule: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyIterator>> {
    brule.call1((expr,))?.try_iter()
}

fn next<'py>(it: &Bound<'py, PyIterator>) -> PyResult<Option<Bound<'py, PyAny>>> {
    it.clone().next().transpose()
}

struct Frame {
    expr: Obj,
    seen: Py<PySet>,
    it: Py<PyIterator>,
}

enum State {
    Done,
    /// Yield this once.
    One(Obj),
    Yieldify {
        rule: Obj,
        expr: Obj,
    },
    /// Depth-first over results, yielding each expression no result of
    /// which is new.
    Exhaust {
        brule: Obj,
        start: Option<Obj>,
        stack: Vec<Frame>,
    },
    OnAction {
        brule: Obj,
        expr: Obj,
        it: Option<Py<PyIterator>>,
    },
    Multiplex {
        brules: Vec<Obj>,
        next: usize,
        expr: Obj,
        it: Option<Py<PyIterator>>,
        seen: Option<Py<PySet>>,
    },
    Condition {
        cond: Obj,
        brule: Obj,
        expr: Obj,
        it: Option<Py<PyIterator>>,
    },
    SFilter {
        pred: Obj,
        brule: Obj,
        expr: Obj,
        it: Option<Py<PyIterator>>,
    },
    NotEmpty {
        brule: Obj,
        expr: Obj,
        it: Option<Py<PyIterator>>,
        yielded: bool,
    },
    DoOne {
        brules: Vec<Obj>,
        next: usize,
        expr: Obj,
        it: Option<Py<PyIterator>>,
        yielded: bool,
    },
    /// One iterator per rule applied so far, depth-first.
    Chain {
        brules: Vec<Obj>,
        start: Option<Obj>,
        stack: Vec<Py<PyIterator>>,
    },
    /// The product of the children's results, the last varying fastest.
    Sall {
        brule: Obj,
        fns: Fns,
        start: Option<Obj>,
        op: Option<Obj>,
        lists: Vec<Vec<Obj>>,
        idx: Option<Vec<usize>>,
    },
}

#[pyclass(module = "sympy_bela.strategies.branch.core")]
pub struct BranchIter {
    state: State,
    /// The rule's action, for `OnAction`.
    action: Option<Obj>,
    debug: bool,
}

impl BranchIter {
    pub(crate) fn start(rule: &Bound<'_, BranchRule>, expr: Obj) -> PyResult<Self> {
        let py = rule.py();
        let c = |o: &Obj| o.clone_ref(py);
        let cv = |v: &Vec<Obj>| v.iter().map(c).collect::<Vec<_>>();
        let (mut action, mut debug) = (None, false);
        let state = match &rule.get().kind {
            BKind::Identity => State::One(expr),
            BKind::Yieldify(r) => State::Yieldify { rule: c(r), expr },
            BKind::Exhaust(b) => State::Exhaust {
                brule: c(b),
                start: Some(expr),
                stack: Vec::new(),
            },
            BKind::OnAction(b, a) => {
                match a {
                    Action::Py(f) => action = Some(c(f)),
                    Action::Debug(file) => (action, debug) = (Some(c(file)), true),
                }
                State::OnAction {
                    brule: c(b),
                    expr,
                    it: None,
                }
            }
            BKind::Multiplex(bs) => State::Multiplex {
                brules: cv(bs),
                next: 0,
                expr,
                it: None,
                seen: None,
            },
            BKind::Condition(cond, b) => State::Condition {
                cond: c(cond),
                brule: c(b),
                expr,
                it: None,
            },
            BKind::SFilter(p, b) => State::SFilter {
                pred: c(p),
                brule: c(b),
                expr,
                it: None,
            },
            BKind::NotEmpty(b) => State::NotEmpty {
                brule: c(b),
                expr,
                it: None,
                yielded: false,
            },
            BKind::DoOne(bs) => State::DoOne {
                brules: cv(bs),
                next: 0,
                expr,
                it: None,
                yielded: false,
            },
            BKind::Chain(bs) => State::Chain {
                brules: cv(bs),
                start: Some(expr),
                stack: Vec::new(),
            },
            BKind::TopDown(b, fns) => {
                // chain(do_one(brule, identity), sall(top_down(brule)))
                let ident = new_brule(py, BKind::Identity)?.into_any();
                let one = new_brule(py, BKind::DoOne(vec![c(b), ident]))?.into_any();
                let all = new_brule(
                    py,
                    BKind::Sall(rule.clone().into_any().unbind(), fns.clone_ref(py)),
                )?;
                State::Chain {
                    brules: vec![one, all.into_any()],
                    start: Some(expr),
                    stack: Vec::new(),
                }
            }
            BKind::Sall(b, fns) => State::Sall {
                brule: c(b),
                fns: fns.clone_ref(py),
                start: Some(expr),
                op: None,
                lists: Vec::new(),
                idx: None,
            },
        };
        Ok(BranchIter {
            state,
            action,
            debug,
        })
    }

    fn advance<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let b = |o: &Obj| o.bind(py).clone();
        let lazy = |it: &mut Option<Py<PyIterator>>,
                    brule: &Obj,
                    expr: &Obj|
         -> PyResult<Bound<'py, PyIterator>> {
            if it.is_none() {
                *it = Some(results(&b(brule), &b(expr))?.unbind());
            }
            Ok(it
                .as_ref()
                .map(|i| i.bind(py).clone())
                .unwrap_or_else(|| unreachable!()))
        };
        match &mut self.state {
            State::Done => Ok(None),
            State::One(x) => {
                let x = b(x);
                self.state = State::Done;
                Ok(Some(x))
            }
            State::Yieldify { rule, expr } => {
                let r = super::super::rule::call(&b(rule), b(expr))?;
                self.state = State::Done;
                Ok(Some(r))
            }
            State::Exhaust {
                brule,
                start,
                stack,
            } => {
                if let Some(expr) = start.take() {
                    stack.push(frame(&b(brule), b(&expr))?);
                }
                loop {
                    let Some(top) = stack.last() else {
                        return Ok(None);
                    };
                    match next(top.it.bind(py))? {
                        Some(n) => {
                            let seen = top.seen.bind(py);
                            if !seen.contains(&n)? {
                                seen.add(&n)?;
                                stack.push(frame(&b(brule), n)?);
                            }
                        }
                        None => {
                            let done = stack.pop().unwrap_or_else(|| unreachable!());
                            if done.seen.bind(py).len() == 1 {
                                return Ok(Some(b(&done.expr)));
                            }
                        }
                    }
                }
            }
            State::OnAction { brule, expr, it } => {
                let Some(result) = next(&lazy(it, brule, expr)?)? else {
                    return Ok(None);
                };
                let expr = b(expr);
                if result.ne(&expr)? {
                    let action = self
                        .action
                        .as_ref()
                        .map(b)
                        .unwrap_or_else(|| py.None().into_bound(py));
                    if self.debug {
                        let name = b(brule).getattr("__name__")?;
                        action.call_method1("write", (format!("Rule: {name}\n"),))?;
                        action.call_method1(
                            "write",
                            (format!("In: {}\nOut: {}\n\n", expr.str()?, result.str()?),),
                        )?;
                    } else {
                        action.call1((b(brule), expr, &result))?;
                    }
                }
                Ok(Some(result))
            }
            State::Multiplex {
                brules,
                next: i,
                expr,
                it,
                seen,
            } => {
                let seen = match seen {
                    Some(s) => s.bind(py).clone(),
                    None => {
                        let s = PySet::empty(py)?;
                        *seen = Some(s.clone().unbind());
                        s
                    }
                };
                loop {
                    if it.is_none() {
                        let Some(brule) = brules.get(*i) else {
                            return Ok(None);
                        };
                        *i += 1;
                        *it = Some(results(&b(brule), &b(expr))?.unbind());
                    }
                    match next(
                        it.as_ref()
                            .map(|x| x.bind(py))
                            .unwrap_or_else(|| unreachable!()),
                    )? {
                        Some(n) if !seen.contains(&n)? => {
                            seen.add(&n)?;
                            return Ok(Some(n));
                        }
                        Some(_) => {}
                        None => *it = None,
                    }
                }
            }
            State::Condition {
                cond,
                brule,
                expr,
                it,
            } => {
                if it.is_none() && !b(cond).call1((b(expr),))?.is_truthy()? {
                    self.state = State::Done;
                    return Ok(None);
                }
                next(&lazy(it, brule, expr)?)
            }
            State::SFilter {
                pred,
                brule,
                expr,
                it,
            } => {
                let it = lazy(it, brule, expr)?;
                while let Some(n) = next(&it)? {
                    if b(pred).call1((&n,))?.is_truthy()? {
                        return Ok(Some(n));
                    }
                }
                Ok(None)
            }
            State::NotEmpty {
                brule,
                expr,
                it,
                yielded,
            } => match next(&lazy(it, brule, expr)?)? {
                Some(n) => {
                    *yielded = true;
                    Ok(Some(n))
                }
                None if !*yielded => {
                    let e = b(expr);
                    self.state = State::Done;
                    Ok(Some(e))
                }
                None => Ok(None),
            },
            State::DoOne {
                brules,
                next: i,
                expr,
                it,
                yielded,
            } => loop {
                if it.is_none() {
                    let Some(brule) = brules.get(*i) else {
                        return Ok(None);
                    };
                    *i += 1;
                    *it = Some(results(&b(brule), &b(expr))?.unbind());
                }
                match next(
                    it.as_ref()
                        .map(|x| x.bind(py))
                        .unwrap_or_else(|| unreachable!()),
                )? {
                    Some(n) => {
                        *yielded = true;
                        return Ok(Some(n));
                    }
                    None if *yielded => {
                        self.state = State::Done;
                        return Ok(None);
                    }
                    None => *it = None,
                }
            },
            State::Chain {
                brules,
                start,
                stack,
            } => {
                if let Some(expr) = start.take() {
                    let Some(first) = brules.first() else {
                        self.state = State::Done;
                        return Ok(Some(b(&expr)));
                    };
                    stack.push(results(&b(first), &b(&expr))?.unbind());
                }
                loop {
                    let Some(top) = stack.last() else {
                        return Ok(None);
                    };
                    match next(top.bind(py))? {
                        None => {
                            stack.pop();
                        }
                        Some(n) if stack.len() == brules.len() => return Ok(Some(n)),
                        Some(n) => {
                            let it = results(&b(&brules[stack.len()]), &n)?;
                            stack.push(it.unbind());
                        }
                    }
                }
            }
            State::Sall {
                brule,
                fns,
                start,
                op,
                lists,
                idx,
            } => {
                if let Some(expr) = start.take() {
                    let expr = b(&expr);
                    if fns.is_leaf(&expr)? {
                        self.state = State::Done;
                        return Ok(Some(expr));
                    }
                    *op = Some(fns.op(&expr)?.unbind());
                    for child in fns.children(&expr)? {
                        let r: Vec<Obj> = results(&b(brule), &child)?
                            .map(|x| x.map(Bound::unbind))
                            .collect::<PyResult<_>>()?;
                        lists.push(r);
                    }
                    if lists.iter().all(|l| !l.is_empty()) {
                        *idx = Some(vec![0; lists.len()]);
                    }
                }
                let Some(at) = idx.as_mut() else {
                    return Ok(None);
                };
                let args: Vec<Bound<'py, PyAny>> = at
                    .iter()
                    .zip(lists.iter())
                    .map(|(&i, l)| b(&l[i]))
                    .collect();
                bela_native::ops::r1_tree::advance_product(idx, |position| lists[position].len());
                let op = op.as_ref().map(b).unwrap_or_else(|| unreachable!());
                Ok(Some(fns.rebuild(&op, args)?))
            }
        }
    }
}

fn frame<'py>(brule: &Bound<'py, PyAny>, expr: Bound<'py, PyAny>) -> PyResult<Frame> {
    let py = expr.py();
    let seen = PySet::new(py, [&expr])?.unbind();
    let it = results(brule, &expr)?.unbind();
    Ok(Frame {
        expr: expr.unbind(),
        seen,
        it,
    })
}

#[pymethods]
impl BranchIter {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.advance(py)
    }
}

//! The unification search: depth first over a stack of choice points,
//! each state a substitution and the goals left to unify.

use std::sync::Arc;

use super::kbins::KBins;

/// What a term is to the unifier.
pub enum Node<T> {
    /// A wild token.
    Var,
    /// A wild token that matches only where [`Host::valid`] holds.
    CondVar,
    /// An operator applied to `args` (normally a [`Node::Seq`]).
    Compound { op: T, args: T },
    /// A sequence of terms, unified item by item.
    Seq(Vec<T>),
    /// Anything else: it unifies only with an equal term or a variable.
    Leaf,
}

/// The terms and their semantics.
pub trait Host {
    type Term: Clone;
    type Error;

    fn node(&self, t: &Self::Term) -> Result<Node<Self::Term>, Self::Error>;

    fn eq(&self, a: &Self::Term, b: &Self::Term) -> Result<bool, Self::Error>;

    /// Whether the conditional variable `var` may stand for `x`.
    fn valid(&self, var: &Self::Term, x: &Self::Term) -> Result<bool, Self::Error>;

    /// Whether the compound `c` is associative; its args then match in
    /// groups.
    fn is_associative(&self, c: &Self::Term) -> Result<bool, Self::Error>;

    /// Whether the compound `c` is commutative; its args then match in
    /// any order.
    fn is_commutative(&self, c: &Self::Term) -> Result<bool, Self::Error>;

    /// The compound `op` of `args`, collected like `like` (`None`: the
    /// host's plain sequence).
    fn compound(
        &self,
        op: &Self::Term,
        args: Vec<Self::Term>,
        like: Option<&Self::Term>,
    ) -> Result<Self::Term, Self::Error>;
}

/// A substitution: `(variable, term)` pairs in binding order.
pub type Subst<T> = Vec<(T, T)>;

enum Goal<T> {
    Unify(T, T),
    /// `xs[i..]` with `ys[i..]`, equally long.
    Seq(Arc<[T]>, Arc<[T]>, usize),
    /// The args of two compounds whose operators unified.
    Args(T, T),
}

struct GoalNode<T> {
    goal: Goal<T>,
    rest: Goals<T>,
}

type Goals<T> = Option<Arc<GoalNode<T>>>;

fn push<T>(goals: Goals<T>, goal: Goal<T>) -> Goals<T> {
    Some(Arc::new(GoalNode { goal, rest: goals }))
}

struct State<T> {
    subst: Arc<Subst<T>>,
    goals: Goals<T>,
}

/// The ways to group the args of associative compounds `a` (no more args)
/// and `b` to the same count, tried in turn.
struct Groupings<T> {
    bins: KBins,
    /// Group `b`'s args (else `a`'s).
    group_b: bool,
    a_op: T,
    b_op: T,
    a_args: T,
    b_args: T,
    a_items: Vec<T>,
    b_items: Vec<T>,
    subst: Arc<Subst<T>>,
    goals: Goals<T>,
}

impl<T: Clone> Groupings<T> {
    /// The state unifying the next grouping, if any is left.
    fn next<H: Host<Term = T>>(&mut self, h: &H) -> Result<Option<State<T>>, H::Error> {
        let Some(bins) = self.bins.next() else {
            return Ok(None);
        };
        let grouped = |op: &T, like: &T, items: &[T]| -> Result<Vec<T>, H::Error> {
            bins.iter()
                .map(|bin| match bin.as_slice() {
                    [i] => Ok(items[*i].clone()),
                    _ => h.compound(
                        op,
                        bin.iter().map(|&i| items[i].clone()).collect(),
                        Some(like),
                    ),
                })
                .collect()
        };
        let (aa, bb) = if self.group_b {
            (
                self.a_items.clone(),
                grouped(&self.b_op, &self.b_args, &self.b_items)?,
            )
        } else {
            (
                grouped(&self.a_op, &self.a_args, &self.a_items)?,
                self.b_items.clone(),
            )
        };
        let goals = push(self.goals.clone(), Goal::Seq(aa.into(), bb.into(), 0));
        Ok(Some(State {
            subst: self.subst.clone(),
            goals,
        }))
    }
}

enum Frame<T> {
    Ready(State<T>),
    Groupings(Box<Groupings<T>>),
}

enum Outcome<T> {
    Found(Subst<T>),
    Failed,
    /// The state became a choice point.
    Branch(Frame<T>),
}

/// The substitutions unifying two terms, lazily.
pub struct Unifier<T> {
    stack: Vec<Frame<T>>,
}

fn items<H: Host>(h: &H, args: &H::Term) -> Result<Option<Vec<H::Term>>, H::Error> {
    Ok(match h.node(args)? {
        Node::Seq(items) => Some(items),
        _ => None,
    })
}

/// Does `var` occur in `x`?
pub fn occurs<H: Host>(h: &H, var: &H::Term, x: &H::Term) -> Result<bool, H::Error> {
    if h.eq(var, x)? {
        return Ok(true);
    }
    match h.node(x)? {
        Node::Compound { args, .. } => occurs(h, var, &args),
        Node::Seq(items) => {
            for item in &items {
                if occurs(h, var, item)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        _ => Ok(false),
    }
}

impl<T: Clone> Unifier<T> {
    /// Unify `x` with `y`, extending `subst`.
    pub fn new(x: T, y: T, subst: Subst<T>) -> Self {
        let goals = push(None, Goal::Unify(x, y));
        Unifier {
            stack: vec![Frame::Ready(State {
                subst: Arc::new(subst),
                goals,
            })],
        }
    }

    /// The next unifying substitution, `None` when there are no more.
    pub fn next<H: Host<Term = T>>(&mut self, h: &H) -> Result<Option<Subst<T>>, H::Error> {
        let r = self.search(h);
        if r.is_err() {
            self.stack.clear();
        }
        r
    }

    fn search<H: Host<Term = T>>(&mut self, h: &H) -> Result<Option<Subst<T>>, H::Error> {
        while let Some(frame) = self.stack.pop() {
            let state = match frame {
                Frame::Ready(s) => s,
                Frame::Groupings(mut g) => match g.next(h)? {
                    Some(s) => {
                        self.stack.push(Frame::Groupings(g));
                        s
                    }
                    None => continue,
                },
            };
            match run(h, state)? {
                Outcome::Found(s) => return Ok(Some(s)),
                Outcome::Failed => {}
                Outcome::Branch(f) => self.stack.push(f),
            }
        }
        Ok(None)
    }
}

fn is_var<T>(n: &Node<T>) -> bool {
    matches!(n, Node::Var | Node::CondVar)
}

/// Work through the goals of `st` until it fails, succeeds or branches.
fn run<H: Host>(h: &H, mut st: State<H::Term>) -> Result<Outcome<H::Term>, H::Error> {
    loop {
        let Some(node) = st.goals.take() else {
            return Ok(Outcome::Found(Arc::unwrap_or_clone(st.subst)));
        };
        st.goals = node.rest.clone();
        match &node.goal {
            Goal::Unify(x, y) => {
                if h.eq(x, y)? {
                    continue;
                }
                let nx = h.node(x)?;
                if is_var(&nx) {
                    if bind(h, &mut st, x, nx, y)? {
                        continue;
                    }
                    return Ok(Outcome::Failed);
                }
                let ny = h.node(y)?;
                if is_var(&ny) {
                    if bind(h, &mut st, y, ny, x)? {
                        continue;
                    }
                    return Ok(Outcome::Failed);
                }
                match (nx, ny) {
                    (Node::Compound { op: ox, .. }, Node::Compound { op: oy, .. }) => {
                        let goals = push(st.goals.take(), Goal::Args(x.clone(), y.clone()));
                        st.goals = push(goals, Goal::Unify(ox, oy));
                    }
                    (Node::Seq(xs), Node::Seq(ys)) if xs.len() == ys.len() => {
                        st.goals = push(st.goals.take(), Goal::Seq(xs.into(), ys.into(), 0));
                    }
                    _ => return Ok(Outcome::Failed),
                }
            }
            Goal::Seq(xs, ys, i) => {
                if *i < xs.len() {
                    let goals = push(st.goals.take(), Goal::Seq(xs.clone(), ys.clone(), i + 1));
                    st.goals = push(goals, Goal::Unify(xs[*i].clone(), ys[*i].clone()));
                }
            }
            Goal::Args(x, y) => {
                let (Node::Compound { op: ox, args: ax }, Node::Compound { op: oy, args: ay }) =
                    (h.node(x)?, h.node(y)?)
                else {
                    return Ok(Outcome::Failed);
                };
                let (ix, iy) = (items(h, &ax)?, items(h, &ay)?);
                if h.is_associative(x)? && h.is_associative(y)? {
                    let (Some(ix), Some(iy)) = (ix, iy) else {
                        return Ok(Outcome::Failed);
                    };
                    let comm = h.is_commutative(x)? && h.is_commutative(y)?;
                    // `a` has no more args than `b`.
                    let ((a_op, a_args, a_items), (b_op, b_args, b_items)) = if ix.len() < iy.len()
                    {
                        ((ox, ax, ix), (oy, ay, iy))
                    } else {
                        ((oy, ay, iy), (ox, ax, ix))
                    };
                    // SymPy splits the longer args, or `a`'s when as long
                    // and the args differ.
                    let group_b = a_items.len() < b_items.len() || h.eq(&a_args, &b_args)?;
                    let (n, k) = if group_b {
                        (b_items.len(), a_items.len())
                    } else {
                        (a_items.len(), b_items.len())
                    };
                    return Ok(Outcome::Branch(Frame::Groupings(Box::new(Groupings {
                        bins: KBins::new(n, k, comm),
                        group_b,
                        a_op,
                        b_op,
                        a_args,
                        b_args,
                        a_items,
                        b_items,
                        subst: st.subst,
                        goals: st.goals,
                    }))));
                }
                match (ix, iy) {
                    (Some(ix), Some(iy)) if ix.len() != iy.len() => return Ok(Outcome::Failed),
                    _ => st.goals = push(st.goals.take(), Goal::Unify(ax, ay)),
                }
            }
        }
    }
}

/// Bind the variable `var` (of kind `kind`) to `x` in `st`, or unify its
/// binding with `x`. `false` when it cannot stand for `x`.
fn bind<H: Host>(
    h: &H,
    st: &mut State<H::Term>,
    var: &H::Term,
    kind: Node<H::Term>,
    x: &H::Term,
) -> Result<bool, H::Error> {
    for (k, v) in st.subst.iter() {
        if h.eq(k, var)? {
            st.goals = push(st.goals.take(), Goal::Unify(v.clone(), x.clone()));
            return Ok(true);
        }
    }
    if occurs(h, var, x)? {
        return Ok(false);
    }
    if matches!(kind, Node::CondVar) && !h.valid(var, x)? {
        return Ok(false);
    }
    let mut s = (*st.subst).clone();
    s.push((var.clone(), x.clone()));
    st.subst = Arc::new(s);
    Ok(true)
}

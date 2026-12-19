//! An immutable, rooted tree of rigid coordinate maps. A child pose sends
//! the child's local coordinates into its parent, not the other way around.
use super::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use bela_core::build::memo::{Memo, clear, memoized_if};

const DIM: usize = 3;
// Enough for deep robotics trees, while bounding recursive projection and
// construction of nested C/Python containers in frame_tree.
const MAX_DEPTH: usize = 256;

type PoseMemo = Memo<Expr, Result<Expr>>;
thread_local! {
    static POSE_MEMO: PoseMemo = PoseMemo::default();
}

static MEMO_ENABLED: AtomicBool = AtomicBool::new(false);

/// Enable pose memoization after the engine installs its thread-clear hook.
/// Without that hook, standalone callers compute poses without retaining them.
#[doc(hidden)]
pub fn enable_pose_memo() {
    MEMO_ENABLED.store(true, Ordering::Release);
}

/// Release this thread's cached frame poses, including their contexts.
#[doc(hidden)]
pub fn clear_pose_memo() {
    clear(&POSE_MEMO);
}

pub fn world(c: &Context) -> Expr {
    make(c, Head::World, vec![])
}

pub fn is_frame(f: &Expr) -> bool {
    matches!(parts(f), Some((Head::World | Head::Frame, _)))
}

fn is_world(f: &Expr) -> bool {
    matches!(parts(f), Some((Head::World, _)))
}

pub(super) fn frame_name(f: &Expr) -> Option<&str> {
    match parts(f)? {
        (Head::World, _) => Some("world"),
        (Head::Frame, [name, ..]) => match name.node() {
            Node::Str(s) => Some(s),
            _ => None,
        },
        _ => None,
    }
}

pub fn parent(f: &Expr) -> Result<Option<&Expr>> {
    match parts(f) {
        Some((Head::World, [])) => Ok(None),
        Some((Head::Frame, [_, parent, _])) => Ok(Some(parent)),
        _ => Err(Error::Type("expected a Frame".into())),
    }
}

fn chain(f: &Expr) -> Result<Vec<&Expr>> {
    let mut path = vec![f];
    while let Some(parent) = parent(path[path.len() - 1])? {
        if path.len() >= MAX_DEPTH + 1 {
            return Err(Error::Overflow("the frame path is too deep".into()));
        }
        path.push(parent);
    }
    Ok(path)
}

pub fn ancestors(f: &Expr) -> Result<Vec<Expr>> {
    Ok(chain(f)?.into_iter().skip(1).cloned().collect())
}

pub fn frame(c: &Context, name: &str, parent: Option<&Expr>, pose: Option<&Expr>) -> Result<Expr> {
    if name.eq_ignore_ascii_case("world") || name.eq_ignore_ascii_case("root") {
        return Err(Error::InvalidArgument(
            "the root frame is `world`; `from sympy_bela import world`".into(),
        ));
    }
    if name.trim().is_empty() {
        return Err(Error::InvalidArgument("frame name cannot be empty".into()));
    }
    let p = parent.cloned().unwrap_or_else(|| world(c));
    let pose = pose
        .cloned()
        .map_or_else(|| rotation::identity(c, DIM), Ok)?;
    c.check_owned(&p)?;
    c.check_owned(&pose)?;
    if !transforms::is_rigid(&pose) {
        return Err(Error::Type("a frame pose must be a rigid transform".into()));
    }
    same_dimension(DIM, transforms::transform_dimension(&pose)?)?;
    let path = chain(&p)?;
    if path.len() > MAX_DEPTH {
        return Err(Error::Overflow("the frame path is too deep".into()));
    }
    if path.iter().any(|f| frame_name(f) == Some(name)) {
        return Err(Error::InvalidArgument(format!(
            "distinct frames share the name {name:?}"
        )));
    }
    Ok(make(c, Head::Frame, vec![c.str_atom(name), p, pose]))
}

fn unique_name<'a>(names: &mut HashMap<&'a str, &'a Expr>, f: &'a Expr) -> Result<()> {
    let name = frame_name(f).ok_or_else(|| Error::Type("expected a Frame".into()))?;
    if names.insert(name, f).is_some_and(|old| old != f) {
        return Err(Error::InvalidArgument(format!(
            "distinct frames share the name {name:?}"
        )));
    }
    Ok(())
}

pub(super) fn check_names(things: &[&Expr]) -> Result<()> {
    // Cartesian algebra avoids walking ordinary scalar DAGs. Only callers
    // that discovered a framed spatial operand need to check the graph.
    collect(things).map(|_| ())
}

/// Reject two distinct frames with the same name before they are used in
/// one spatial operation. Explicit world values need no graph walk.
pub(super) fn check_pair(a: &Expr, b: &Expr) -> Result<()> {
    let maybe = |x: &Expr| matches!(parts(x),Some((kind,_)) if (kind.is_vector() || kind.is_point()) && !matches!(kind,Head::Vector | Head::Point | Head::VSymbol | Head::PSymbol));
    if maybe(a) && maybe(b) {
        check_names(&[a, b])
    } else {
        Ok(())
    }
}

fn to_ancestor(c: &Context, links: &[&Expr]) -> Result<Expr> {
    let mut result = rotation::identity(c, DIM)?;
    for f in links {
        let Some((Head::Frame, [_, _, pose])) = parts(f) else {
            unreachable!("ancestors exclude the root link");
        };
        result = transforms::compose(c, pose, &result)?;
    }
    Ok(result)
}

fn relative_pose(c: &Context, from: &Expr, to: &Expr) -> Result<Expr> {
    let a = chain(from)?;
    let b = chain(to)?;
    let mut names = HashMap::new();
    for f in a.iter().chain(&b) {
        unique_name(&mut names, f)?;
    }
    let shared = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let source = to_ancestor(c, &a[..a.len() - shared])?;
    let dest = to_ancestor(c, &b[..b.len() - shared])?;
    let result = transforms::compose(c, &transforms::inverse(c, &dest)?, &source)?;
    // Even when a common path cancels, the frames must exist.
    let mut conditions = holes(c, from)?;
    conditions.extend(holes(c, to)?);
    transforms::guard_transform(c, &result, &c.and_or(true, conditions)?)
}

pub fn pose_in(c: &Context, from: &Expr, to: &Expr) -> Result<Expr> {
    c.check_owned(from)?;
    c.check_owned(to)?;
    if !is_frame(from) || !is_frame(to) {
        return Err(Error::Type("expected two frames".into()));
    }
    if is_world(from) && is_world(to) {
        return rotation::identity(c, DIM);
    }
    let compute = || relative_pose(c, from, to);
    if !MEMO_ENABLED.load(Ordering::Acquire) || to.has_impure_opaque() {
        return compute();
    }
    memoized_if(&POSE_MEMO, 256, c, from, to.clone(), compute, Result::is_ok)
}

pub fn axis(c: &Context, f: &Expr, i: usize) -> Result<Expr> {
    c.check_owned(f)?;
    if !is_frame(f) {
        return Err(Error::Type("expected a Frame".into()));
    }
    if i >= DIM {
        return Err(Error::Index("frame axis must be indexed 0, 1 or 2".into()));
    }
    Ok(sized(c, Head::FrameAxis, DIM, [f.clone(), c.int(i as i64)]))
}

pub fn origin(c: &Context, f: &Expr) -> Result<Expr> {
    c.check_owned(f)?;
    if !is_frame(f) {
        return Err(Error::Type("expected a Frame".into()));
    }
    Ok(sized(c, Head::FrameOrigin, DIM, [f.clone()]))
}

pub fn in_frame(c: &Context, x: &Expr, f: &Expr) -> Result<Expr> {
    c.check_owned(x)?;
    c.check_owned(f)?;
    if !is_frame(f) {
        return Err(Error::Type("expected a Frame".into()));
    }
    if is_world(f) {
        return Ok(x.clone());
    }
    same_dimension(DIM, dimension(x)?)?;
    let head = if is_vector(x) {
        Head::FramedVector
    } else if is_point(x) {
        Head::FramedPoint
    } else {
        return Err(Error::Type("a frame locates a vector or point".into()));
    };
    check_names(&[x, f])?;
    Ok(sized(c, head, DIM, [f.clone(), x.clone()]))
}

/// If x is recorded in a frame, return that frame and its ordinary local value.
fn local<'a>(c: &Context, x: &'a Expr) -> Result<Option<(&'a Expr, Expr)>> {
    Ok(match parts(x) {
        Some((Head::FramedVector | Head::FramedPoint, [_, f, x])) => Some((f, x.clone())),
        Some((Head::FrameOrigin, [_, f])) => Some((f, point(c, vec![c.zero(); DIM])?)),
        Some((Head::FrameAxis, [_, f, i])) => Some((
            f,
            vector(
                c,
                (0..DIM)
                    .map(|k| c.int(i64::from(Some(k) == as_usize(i))))
                    .collect(),
            )?,
        )),
        _ => None,
    })
}

pub(super) fn world_value(c: &Context, x: &Expr) -> Result<Expr> {
    let Some((f, local)) = local(c, x)? else {
        return Err(Error::Type("expected a value located in a frame".into()));
    };
    transforms::apply(c, &pose_in(c, f, &world(c))?, &local)
}

pub fn components_in(c: &Context, x: &Expr, f: &Expr) -> Result<Vec<Expr>> {
    c.check_owned(x)?;
    c.check_owned(f)?;
    if !is_frame(f) {
        return Err(Error::Type("expected a Frame".into()));
    }
    if is_world(f) {
        return components(c, x);
    }
    same_dimension(DIM, dimension(x)?)?;
    check_names(&[x, f])?;
    if let Some((source, local)) = local(c, x)? {
        return components(c, &transforms::apply(c, &pose_in(c, source, f)?, &local)?);
    }
    components(c, &transforms::apply(c, &pose_in(c, &world(c), f)?, x)?)
}

pub fn elementwise_in(
    c: &Context,
    args: &[Expr],
    f: &Expr,
    call: impl FnMut(&[Expr]) -> Result<Expr>,
) -> Result<Expr> {
    c.check_owned(f)?;
    if !is_frame(f) {
        return Err(Error::Type("expected a Frame".into()));
    }
    if is_world(f) {
        return elementwise(c, args, call);
    }
    let mut space = false;
    let local = args
        .iter()
        .map(|x| {
            if is_point(x) {
                space = true;
                point(c, components_in(c, x, f)?)
            } else if is_vector(x) {
                space = true;
                vector(c, components_in(c, x, f)?)
            } else {
                Ok(x.clone())
            }
        })
        .collect::<Result<Vec<_>>>()?;
    let result = elementwise(c, &local, call)?;
    if space {
        in_frame(c, &result, f)
    } else {
        Ok(result)
    }
}

#[derive(Debug)]
pub struct FrameTree {
    pub frame: Expr,
    pub children: Vec<FrameTree>,
}

fn collect<'a>(roots: &[&'a Expr]) -> Result<HashMap<&'a str, &'a Expr>> {
    let mut frame_names = HashMap::new();
    let mut seen = HashSet::new();
    let mut stack = roots.to_vec();
    while let Some(e) = stack.pop() {
        if !seen.insert(e.id()) {
            continue;
        }
        if is_frame(e) {
            unique_name(&mut frame_names, e)?;
        }
        stack.extend(e.args());
    }
    Ok(frame_names)
}

/// A deterministic tree for downward walking. The immutable expression graph
/// retains its frame inputs; no process-wide name index participates.
pub fn frame_tree(c: &Context, things: &[Expr]) -> Result<FrameTree> {
    for x in things {
        c.check_owned(x)?;
    }
    let names = collect(&things.iter().collect::<Vec<_>>())?;
    let mut children = HashMap::<&str, BTreeMap<&str, &Expr>>::new();
    for (name, f) in names {
        if let Some(p) = parent(f)? {
            children
                .entry(frame_name(p).expect("validated frame parent"))
                .or_default()
                .insert(name, f);
        }
    }
    fn node(f: &Expr, children: &mut HashMap<&str, BTreeMap<&str, &Expr>>) -> FrameTree {
        let branches = children.remove(frame_name(f).expect("validated frame"));
        FrameTree {
            frame: f.clone(),
            children: branches
                .into_iter()
                .flat_map(BTreeMap::into_values)
                .map(|child| node(child, children))
                .collect(),
        }
    }
    Ok(node(&world(c), &mut children))
}

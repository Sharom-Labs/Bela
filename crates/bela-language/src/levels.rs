//! Structural level specifications for held-language operations.
use super::{Definition, Eval, Flow, Result, Session, Value};

#[derive(Clone, Copy)]
enum Bound {
    FromRoot(u64),
    FromLeaves(u64),
    Infinity,
}

impl Bound {
    fn parse(v: &Value) -> Result<Self> {
        if v.name() == Some("Infinity") {
            Ok(Self::Infinity)
        } else {
            let n = v.integer().map_err(|_| "unsupported level bound")?;
            Ok(if n < 0 {
                Self::FromLeaves(n.unsigned_abs())
            } else {
                Self::FromRoot(n as u64)
            })
        }
    }
}

#[derive(Clone, Copy)]
struct Levels(Bound, Bound);
impl Levels {
    fn exact(n: u64) -> Self {
        Self(Bound::FromRoot(n), Bound::FromRoot(n))
    }

    fn parse(v: &Value) -> Result<Self> {
        if v.name() == Some("All") {
            return Ok(Self(Bound::FromRoot(0), Bound::Infinity));
        }
        if v.is("List") {
            return match v.args() {
                [n] => {
                    let bound = Bound::parse(n)?;
                    Ok(Self(bound, bound))
                }
                [m, n] => Ok(Self(Bound::parse(m)?, Bound::parse(n)?)),
                _ => Err("unsupported level specification: expected {n} or {m,n}".into()),
            };
        }
        Ok(Self(Bound::FromRoot(1), Bound::parse(v)?))
    }

    fn traversal_limit(self) -> usize {
        // Negative bounds require full subpart depths, even outside the selected positives.
        match (self.0, self.1) {
            (Bound::FromRoot(_), Bound::FromRoot(n)) => usize::try_from(n).unwrap_or(usize::MAX),
            _ => usize::MAX,
        }
    }

    fn includes(self, level: usize, depth: usize) -> bool {
        let level = level as u64;
        let depth = depth as u64;
        let above = match self.0 {
            Bound::FromRoot(n) => level >= n,
            Bound::FromLeaves(n) => depth <= n,
            Bound::Infinity => false,
        };
        let below = match self.1 {
            Bound::FromRoot(n) => level <= n,
            Bound::FromLeaves(n) => depth >= n,
            Bound::Infinity => true,
        };
        above && below
    }
}

struct PartTree {
    original: Value,
    head: Option<Box<PartTree>>,
    args: Vec<PartTree>,
    depth: usize,
}

impl PartTree {
    fn new(s: &Session, v: &Value, heads: bool, remaining: usize) -> Result<Self> {
        stacker::maybe_grow(64 * 1024, 1024 * 1024, || {
            let (mut head, mut args) = (None, vec![]);
            let mut depth = 1;
            if remaining != 0
                && let Value::Call(h, a) = s.structure(v)?
            {
                if heads {
                    head = Some(Box::new(Self::new(s, &h, heads, remaining - 1)?));
                }
                for item in a {
                    let part = Self::new(s, &item, heads, remaining - 1)?;
                    depth = depth.max(part.depth + 1);
                    args.push(part);
                }
            }
            Ok(Self {
                original: v.clone(),
                head,
                args,
                depth,
            })
        })
    }

    // Children first, left to right, including head position zero when requested.
    fn fold(
        &self,
        s: &mut Session,
        levels: Levels,
        path: &mut Vec<usize>,
        visit: &mut impl FnMut(&mut Session, &Value, Value, &[usize]) -> Eval,
    ) -> Eval {
        stacker::maybe_grow(64 * 1024, 1024 * 1024, || {
            let mut changed = false;
            let head = if let Some(h) = &self.head {
                path.push(0);
                let result = h.fold(s, levels, path, visit)?;
                path.pop();
                changed |= result != h.original;
                Some(result)
            } else {
                None
            };
            let mut args = Vec::with_capacity(self.args.len());
            for (i, p) in self.args.iter().enumerate() {
                path.push(i + 1);
                let result = p.fold(s, levels, path, visit)?;
                path.pop();
                changed |= result != p.original;
                args.push(result);
            }
            let result = if changed {
                let Value::Call(old_head, _) = s.structure(&self.original)? else {
                    unreachable!()
                };
                Value::Call(head.map(Box::new).unwrap_or(old_head), args)
            } else {
                self.original.clone()
            };
            if levels.includes(path.len(), self.depth) {
                visit(s, &self.original, result, path)
            } else {
                Ok(result)
            }
        })
    }
}

fn unsupported(h: &str, detail: &str) -> Flow {
    format!("{h}: unsupported {detail}").into()
}

fn arguments<'a>(h: &str, a: &'a [Value], default: bool) -> Result<(&'a [Value], bool)> {
    let [_, _, .., last] = a else {
        return Ok((a, default));
    };
    if !(last.is("Rule") || last.is("RuleDelayed"))
        || last.args().first().and_then(Value::name) != Some("Heads")
    {
        return Ok((a, default));
    }
    if !last.is("Rule") || last.args().len() != 2 {
        return Err(format!("{h}: unsupported Heads option"));
    }
    let heads = match last.args()[1].name() {
        Some("True") => true,
        Some("False") => false,
        _ => {
            return Err(format!(
                "{h}: unsupported Heads option; expected True or False"
            ));
        }
    };
    Ok((&a[..a.len() - 1], heads))
}

impl Session {
    pub(super) fn install_levels(&mut self) {
        for name in [
            "Map",
            "Apply",
            "MapAt",
            "MapIndexed",
            "Scan",
            "Level",
            "Cases",
            "Replace",
            "Composition",
            "Subsets",
            "Heads",
        ] {
            self.system_symbols.insert(name.into());
        }
    }

    pub(super) fn level_builtin(
        &mut self,
        h: &str,
        a: &[Value],
    ) -> std::result::Result<Option<Value>, Flow> {
        let result = match h {
            "MapAt" => {
                let [f, expr, positions] = a else {
                    return Err(unsupported(h, "arguments"));
                };
                self.map_at(f, expr, positions)?
            }
            "Subsets" => self.subsets(a)?,
            "Map" | "Apply" | "MapIndexed" | "Scan" | "Level" | "Cases" | "Replace" | "Count"
            | "Position" | "DeleteCases" | "FreeQ" | "MemberQ" => {
                let (a, heads) = arguments(h, a, matches!(h, "Position" | "FreeQ"))?;
                let [first, second, rest @ ..] = a else {
                    return Err(unsupported(h, "arguments"));
                };
                let default = match h {
                    "Apply" | "Replace" => Levels::exact(0),
                    "FreeQ" | "Position" => Levels(Bound::FromRoot(0), Bound::Infinity),
                    _ => Levels::exact(1),
                };
                let (levels, extra) = if h == "Level" {
                    (Levels::parse(second)?, rest)
                } else if let Some((spec, rest)) = rest.split_first() {
                    (Levels::parse(spec)?, rest)
                } else {
                    (default, rest)
                };
                if !extra.is_empty()
                    && (!matches!(h, "Level" | "Cases" | "Position") || extra.len() != 1)
                {
                    return Err(unsupported(h, "arguments"));
                }
                if h == "DeleteCases" && heads {
                    return Err(unsupported(h, "Heads -> True"));
                }
                let max = if matches!(h, "Cases" | "Position") {
                    match extra.first() {
                        None => usize::MAX,
                        Some(v) if v.name() == Some("Infinity") => usize::MAX,
                        Some(v) => v
                            .integer()
                            .ok()
                            .and_then(|n| usize::try_from(n).ok())
                            .ok_or("unsupported result limit")?,
                    }
                } else {
                    usize::MAX
                };
                let target = if matches!(h, "Map" | "MapIndexed" | "Apply" | "Scan") {
                    second
                } else {
                    first
                };
                let rules = if h == "Replace" {
                    let rs = if second.is("List") {
                        second.args()
                    } else {
                        std::slice::from_ref(second)
                    };
                    rs.iter().map(rule).collect::<Result<Vec<_>>>()?
                } else {
                    vec![]
                };
                let case_rule = if h == "Cases" && (second.is("Rule") || second.is("RuleDelayed")) {
                    Some(rule(second)?)
                } else {
                    None
                };
                let tree = PartTree::new(self, target, heads, levels.traversal_limit())?;
                let mut hits = vec![];
                let mut paths = std::collections::HashSet::new();
                let mut found = false;
                let position = |s: &Self, path: &[usize]| {
                    s.list(path.iter().map(|&i| s.num(i as i64)).collect())
                };
                let result = tree.fold(
                    self,
                    levels,
                    &mut vec![],
                    &mut |s, original, value, path| {
                        match h {
                            "Map" => return s.invoke(first, vec![value]),
                            "MapIndexed" => return s.invoke(first, vec![value, position(s, path)]),
                            "Apply" => {
                                if let Value::Call(_, args) = s.structure(&value)? {
                                    return s.invoke(first, args);
                                }
                            }
                            "Scan" => {
                                s.invoke(first, vec![original.clone()])?;
                            }
                            "Level" => hits.push(original.clone()),
                            "Replace" => {
                                for d in &rules {
                                    if let Some(r) = s.replace(d, &value)? {
                                        return s.eval(r);
                                    }
                                }
                            }
                            "Cases" if case_rule.is_some() => {
                                if hits.len() < max
                                    && let Some(r) =
                                        s.replace(case_rule.as_ref().unwrap(), original)?
                                {
                                    hits.push(s.eval(r)?);
                                }
                            }
                            _ if !matches!(h, "Apply" | "Replace")
                                && hits.len() < max
                                && !(found && matches!(h, "FreeQ" | "MemberQ")) =>
                            {
                                if s.matches(
                                    second,
                                    original,
                                    &mut std::collections::HashMap::new(),
                                )? {
                                    found = true;
                                    match h {
                                        "Position" => hits.push(position(s, path)),
                                        "DeleteCases" => {
                                            paths.insert(path.to_vec());
                                        }
                                        "MemberQ" | "FreeQ" => (),
                                        _ => hits.push(original.clone()),
                                    }
                                }
                            }
                            _ => (),
                        }
                        Ok(value)
                    },
                );
                if h == "Scan" {
                    match result {
                        Err(Flow::Return(v)) => v,
                        other => {
                            other?;
                            self.null()
                        }
                    }
                } else {
                    let value = result?;
                    match h {
                        "Level" => {
                            if let Some(head) = extra.first() {
                                self.invoke(head, hits)?
                            } else {
                                self.list(hits)
                            }
                        }
                        "Cases" | "Position" => self.list(hits),
                        "Count" => self.num(hits.len() as i64),
                        "FreeQ" => self.sym(if found { "False" } else { "True" }),
                        "MemberQ" => self.sym(if found { "True" } else { "False" }),
                        "DeleteCases" => {
                            if paths.contains(&vec![]) {
                                return Err(unsupported(h, "deletion of the entire expression"));
                            }
                            self.delete_paths(target, &paths, &mut vec![])?
                        }
                        _ if value != *target => self.eval(value)?,
                        _ => value,
                    }
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(result))
    }

    fn map_at(&mut self, f: &Value, expr: &Value, positions: &Value) -> Eval {
        if positions.is("List") && positions.args().is_empty() {
            return Ok(expr.clone());
        }
        let positions =
            if positions.is("List") && positions.args().first().is_some_and(|v| v.is("List")) {
                positions
                    .args()
                    .iter()
                    .map(|p| {
                        if p.is("List") {
                            position_indices(p)
                        } else {
                            Err("MapAt: unsupported mixed position specification".into())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                vec![position_indices(positions)?]
            };
        // Normalize against the original tree so earlier changes cannot retarget a position.
        let mut normalized = Vec::with_capacity(positions.len());
        for position in positions {
            let mut v = expr.clone();
            let mut path = vec![];
            for i in position {
                let Value::Call(h, a) = self.structure(&v)? else {
                    return Err(unsupported("MapAt", "position in an atom"));
                };
                if i == 0 {
                    path.push(0);
                    v = *h;
                } else {
                    let index = if i < 0 { a.len() as i64 + i } else { i - 1 };
                    let index = usize::try_from(index)
                        .ok()
                        .filter(|&n| n < a.len())
                        .ok_or("MapAt: unsupported out-of-range position")?;
                    path.push(index + 1);
                    v = a[index].clone();
                }
            }
            normalized.push(path);
        }
        if normalized.iter().any(|p| {
            normalized
                .iter()
                .any(|q| p.len() < q.len() && q.starts_with(p))
        }) {
            return Err(unsupported("MapAt", "overlapping positions"));
        }
        let mut counts = std::collections::HashMap::new();
        for path in normalized {
            *counts.entry(path).or_insert(0usize) += 1;
        }
        let heads = counts.keys().any(|p| p.contains(&0));
        let tree = PartTree::new(
            self,
            expr,
            heads,
            counts.keys().map(Vec::len).max().unwrap_or(0),
        )?;
        let result = tree.fold(
            self,
            Levels(Bound::FromRoot(0), Bound::Infinity),
            &mut vec![],
            &mut |s, _, mut value, path| {
                for _ in 0..counts.get(path).copied().unwrap_or(0) {
                    value = s.invoke(f, vec![value])?;
                }
                Ok(value)
            },
        )?;
        self.eval(result)
    }

    fn subsets(&mut self, a: &[Value]) -> Eval {
        let [expr, rest @ ..] = a else {
            return Err(unsupported("Subsets", "arguments"));
        };
        let Value::Call(head, args) = self.structure(expr)? else {
            return Err(unsupported("Subsets", "atomic expression"));
        };
        let n = args.len();
        let size = |v: &Value| -> Result<usize> {
            if v.name() == Some("Infinity") {
                return Ok(usize::MAX);
            }
            usize::try_from(v.integer().map_err(|_| "Subsets: unsupported size")?)
                .map_err(|_| "Subsets: unsupported negative size".into())
        };
        let (lo, hi) = match rest {
            [] => (0, n),
            [spec] if spec.is("List") => match spec.args() {
                [v] => {
                    let v = size(v)?;
                    (v, v)
                }
                [lo, hi] => (size(lo)?, size(hi)?),
                _ => return Err(unsupported("Subsets", "size specification")),
            },
            [spec] => (0, size(spec)?),
            _ => return Err(unsupported("Subsets", "arguments")),
        };
        let mut out = vec![];
        for k in lo..=hi.min(n) {
            let mut ix: Vec<_> = (0..k).collect();
            loop {
                if out.len() == 100_000 {
                    return Err("Subsets: result size limit".into());
                }
                out.push(self.eval(Value::Call(
                    head.clone(),
                    ix.iter().map(|&i| args[i].clone()).collect(),
                ))?);
                let Some(j) = (0..k).rfind(|&j| ix[j] < n - k + j) else {
                    break;
                };
                ix[j] += 1;
                for i in j + 1..k {
                    ix[i] = ix[i - 1] + 1;
                }
            }
        }
        Ok(self.list(out))
    }
}

fn position_indices(v: &Value) -> Result<Vec<i64>> {
    let indices = if v.is("List") {
        v.args()
    } else {
        std::slice::from_ref(v)
    };
    indices
        .iter()
        .map(|x| {
            x.integer()
                .map_err(|_| "MapAt: unsupported position specification".into())
        })
        .collect()
}

fn rule(v: &Value) -> Result<Definition> {
    if (v.is("Rule") || v.is("RuleDelayed"))
        && let [lhs, rhs] = v.args()
    {
        Ok(Definition {
            lhs: lhs.clone(),
            rhs: rhs.clone(),
        })
    } else {
        Err("unsupported rule specification: expected a rule".into())
    }
}

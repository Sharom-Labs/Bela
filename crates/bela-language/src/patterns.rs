//! Documentation-derived language patterns. Native mathematical patterns still
//! use the shared native AC backend; this layer handles held and variable-arity syntax.
use super::*;
type Bindings = HashMap<String, Value>;
impl Session {
    pub(super) fn language_matches(
        &mut self,
        p: &Value,
        v: &Value,
        b: &mut Bindings,
    ) -> Result<bool> {
        let found = self.pattern_options(p, v, b)?;
        if let Some(first) = found.into_iter().next() {
            *b = first;
            Ok(true)
        } else {
            Ok(false)
        }
    }
    fn pattern_options(&mut self, p: &Value, v: &Value, b: &Bindings) -> Result<Vec<Bindings>> {
        self.steps += 1;
        if self.steps > self.step_limit {
            return Err("$IterationLimit::itlim: pattern search limit exceeded".into());
        }
        let a = p.args();
        match p.head().unwrap_or("") {
            "HoldPattern" if a.len() == 1 => return self.pattern_options(&a[0], v, b),
            "Verbatim" if a.len() == 1 => {
                return Ok(if a[0] == *v { vec![b.clone()] } else { vec![] });
            }
            "Alternatives" => {
                let mut out = vec![];
                for q in a {
                    out.extend(self.pattern_options(q, v, b)?);
                }
                return Ok(out);
            }
            "Except" if !a.is_empty() => {
                if !self.pattern_options(&a[0], v, b)?.is_empty() {
                    return Ok(vec![]);
                }
                return if a.len() > 1 {
                    self.pattern_options(&a[1], v, b)
                } else {
                    Ok(vec![b.clone()])
                };
            }
            "Pattern" if a.len() == 2 => {
                let n = a[0].name().ok_or("Pattern requires a symbol")?;
                let mut out = vec![];
                for mut trial in self.pattern_options(&a[1], v, b)? {
                    if trial.get(n).is_none_or(|old| old == v) {
                        trial.insert(n.into(), v.clone());
                        out.push(trial);
                    }
                }
                return Ok(out);
            }
            "PatternTest" | "Condition" if a.len() == 2 => {
                if p.is("Condition") {
                    let mut trial = b.clone();
                    if let Some(result) = self.native_match(&a[0], v, Some(&a[1]), &mut trial)? {
                        return Ok(if result { vec![trial] } else { vec![] });
                    }
                }
                let mut out = vec![];
                for trial in self.pattern_options(&a[0], v, b)? {
                    let tests = if p.is("Condition") {
                        vec![self.substitute(&a[1], &trial)]
                    } else {
                        let xs = if v.is("Sequence") {
                            v.args()
                        } else {
                            std::slice::from_ref(v)
                        };
                        xs.iter()
                            .map(|v| Value::Call(Box::new(a[1].clone()), vec![v.clone()]))
                            .collect()
                    };
                    let mut accepted = true;
                    for test in tests {
                        if self.eval(test).map_err(flow_error)?.name() != Some("True") {
                            accepted = false;
                            break;
                        }
                    }
                    if accepted {
                        out.push(trial);
                    }
                }
                return Ok(out);
            }
            "Blank" => {
                return Ok(if a.is_empty() || a[0].name() == Some(self.value_head(v)) {
                    vec![b.clone()]
                } else {
                    vec![]
                });
            }
            "BlankSequence" | "BlankNullSequence" => {
                let xs = if v.is("Sequence") {
                    v.args()
                } else {
                    std::slice::from_ref(v)
                };
                return Ok(
                    if (p.is("BlankNullSequence") || !xs.is_empty())
                        && xs
                            .iter()
                            .all(|x| a.is_empty() || a[0].name() == Some(self.value_head(x)))
                    {
                        vec![b.clone()]
                    } else {
                        vec![]
                    },
                );
            }
            "Repeated" | "RepeatedNull" => {
                let value = if v.is("Sequence") {
                    v.clone()
                } else {
                    self.call("Sequence", vec![v.clone()])
                };
                return self.repeated_options(p, &value, b);
            }
            "Optional" if !a.is_empty() => return self.pattern_options(&a[0], v, b),
            _ => {}
        }
        // Reuse native AC matching where it is complete for the requested syntax.
        let t = self.term(p);
        let mut extended = false;
        t.walk(&mut |t| {
            if [
                "BlankSequence",
                "BlankNullSequence",
                "Alternatives",
                "Except",
                "PatternTest",
                "Repeated",
                "RepeatedNull",
                "Verbatim",
                "HoldPattern",
            ]
            .iter()
            .any(|h| t.is(h))
            {
                extended = true;
            }
        });
        if !extended && let Value::Expr(_) = v {
            let mut trial = b.clone();
            if let Some(true) = self.native_match(p, v, None, &mut trial)? {
                return Ok(vec![trial]);
            }
        }
        let subject = self.structure(v)?;
        if let Value::Call(ph, pa) = p {
            if let Value::Call(vh, va) = &subject {
                let heads = self.pattern_options(ph, vh, b)?;
                let head = vh.name().unwrap_or("");
                let mut patterns = vec![];
                for q in pa {
                    if self.attr(head, "Flat") && q.head() == Some(head) {
                        patterns.extend_from_slice(q.args());
                    } else {
                        patterns.push(q.clone());
                    }
                }
                let mut out = vec![];
                for trial in heads {
                    out.extend(self.argument_options(
                        head,
                        &patterns,
                        va,
                        &trial,
                        1,
                        patterns.len(),
                    )?);
                }
                return Ok(out);
            }
            let head = ph.name().unwrap_or("");
            if self.attr(head, "OneIdentity") && pa.iter().any(|x| x.is("Optional")) {
                return self.argument_options(head, pa, std::slice::from_ref(v), b, 1, pa.len());
            }
        }
        Ok(if p == v { vec![b.clone()] } else { vec![] })
    }
    fn argument_options(
        &mut self,
        head: &str,
        ps: &[Value],
        vs: &[Value],
        b: &Bindings,
        pos: usize,
        total: usize,
    ) -> Result<Vec<Bindings>> {
        if ps.is_empty() {
            return Ok(if vs.is_empty() {
                vec![b.clone()]
            } else {
                vec![]
            });
        }
        let p = argument_pattern(&ps[0]);
        let mut out = vec![];
        let min = sequence_min(if p.is("Optional") && !p.args().is_empty() {
            &p.args()[0]
        } else {
            p
        });
        let required: usize = ps[1..]
            .iter()
            .map(|p| {
                let p = argument_pattern(p);
                if p.is("Optional") {
                    0
                } else {
                    sequence_min(p).unwrap_or(1)
                }
            })
            .sum();
        let max = vs.len().saturating_sub(required);
        let max = if min.is_some() || self.attr(head, "Flat") {
            max
        } else {
            max.min(1)
        };
        for count in min.unwrap_or(1)..=max {
            if count > vs.len() {
                continue;
            }
            let masks: Vec<Vec<usize>> = if self.attr(head, "Orderless") {
                if vs.len() > 16 {
                    return Err("Orderless pattern search arity limit (16)".into());
                }
                (0..1usize << vs.len())
                    .filter(|m| m.count_ones() as usize == count)
                    .map(|m| (0..vs.len()).filter(|i| m & (1 << i) != 0).collect())
                    .collect()
            } else {
                vec![(0..count).collect()]
            };
            for indices in masks {
                let selected: Vec<_> = indices.iter().map(|i| vs[*i].clone()).collect();
                let remaining: Vec<_> = vs
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !indices.contains(i))
                    .map(|(_, v)| v.clone())
                    .collect();
                let mut core = p;
                if p.is("Optional") {
                    core = &p.args()[0];
                }
                let subject = if min.is_some() {
                    self.call("Sequence", selected)
                } else if count == 1
                    && (!self.attr(head, "Flat")
                        || self.attr(head, "OneIdentity")
                        || !bare_blank(core))
                {
                    selected[0].clone()
                } else {
                    self.call(head, selected)
                };
                let trials = if repeated_core(core).is_some() {
                    self.repeated_options(core, &subject, b)?
                } else {
                    self.pattern_options(core, &subject, b)?
                };
                for trial in trials {
                    out.extend(self.argument_options(
                        head,
                        &ps[1..],
                        &remaining,
                        &trial,
                        pos + 1,
                        total,
                    )?);
                }
            }
        }
        if p.is("Optional") && !p.args().is_empty() {
            let default = if let Some(v) = p.args().get(1) {
                Some(v.clone())
            } else {
                self.default_value(head, pos, total)?
            };
            if let Some(default) = default {
                let default = self.eval(default).map_err(flow_error)?;
                let mut trial = b.clone();
                let mut valid = true;
                let mut names = vec![];
                self.term(&p.args()[0]).walk(&mut |t| {
                    if t.is("Pattern")
                        && let Some(n) = t.args().first().and_then(T::sym)
                    {
                        names.push(n.to_string());
                    }
                });
                for name in names {
                    if trial.get(&name).is_some_and(|v| *v != default) {
                        valid = false;
                        break;
                    }
                    trial.insert(name, default.clone());
                }
                if valid {
                    out.extend(self.argument_options(
                        head,
                        &ps[1..],
                        vs,
                        &trial,
                        pos + 1,
                        total,
                    )?);
                }
            }
        }
        Ok(out)
    }
    fn repeated_options(&mut self, p: &Value, v: &Value, b: &Bindings) -> Result<Vec<Bindings>> {
        if p.is("Pattern") && p.args().len() == 2 {
            let mut out = vec![];
            for mut trial in self.repeated_options(&p.args()[1], v, b)? {
                let name = p.args()[0].name().ok_or("pattern name")?;
                if trial.get(name).is_none_or(|x| x == v) {
                    trial.insert(name.into(), v.clone());
                    out.push(trial);
                }
            }
            return Ok(out);
        }
        let (q, min, max) = repeated_core(p).ok_or("Repeated pattern")?;
        let xs = v.args();
        if xs.len() < min || xs.len() > max {
            return Ok(vec![]);
        }
        let mut trials = vec![b.clone()];
        for x in xs {
            let mut next = vec![];
            for trial in trials {
                next.extend(self.pattern_options(q, x, &trial)?);
            }
            trials = next;
        }
        Ok(trials)
    }
    pub(super) fn default_value(
        &mut self,
        h: &str,
        pos: usize,
        total: usize,
    ) -> Result<Option<Value>> {
        let mut forms = vec![];
        if total > 0 && pos > 0 {
            forms.push((pos, total));
        }
        if pos > 0 {
            forms.push((pos, 0));
        }
        forms.push((0, 0));
        for (p, n) in forms {
            if let Some(v) = self.defaults.get(&(h.into(), p, n)).cloned() {
                return Ok(Some(self.eval(v).map_err(flow_error)?));
            }
            let mut args = vec![self.sym(h)];
            if p > 0 {
                args.push(self.num(p as i64));
            }
            if n > 0 {
                args.push(self.num(n as i64));
            }
            let query = self.call("Default", args);
            for d in self.default_rules.get(h).cloned().unwrap_or_default() {
                if let Some(v) = self.replace(&d, &query).map_err(flow_error)? {
                    return Ok(Some(self.eval(v).map_err(flow_error)?));
                }
            }
        }
        Ok(if h == "Plus" {
            Some(self.num(0))
        } else if h == "Times" || (h == "Power" && pos == 2) {
            Some(self.num(1))
        } else {
            None
        })
    }
    pub(super) fn normalize_pattern(&self, p: &Value) -> Value {
        if p.is("Verbatim") {
            return p.clone();
        }
        if let Value::Call(h, a) = p {
            let head = h.name().unwrap_or("");
            let mut xs = vec![];
            for x in a {
                let x = self.normalize_pattern(x);
                if self.attr(head, "Flat") && x.head() == Some(head) {
                    xs.extend_from_slice(x.args());
                } else {
                    xs.push(x);
                }
            }
            if self.attr(head, "Orderless") {
                xs.sort_by_cached_key(|x| self.full_form(x));
            }
            Value::Call(h.clone(), xs)
        } else {
            p.clone()
        }
    }
}
fn bare_blank(p: &Value) -> bool {
    p.is("Blank") || (p.is("Pattern") && p.args().get(1).is_some_and(|x| x.is("Blank")))
}
fn sequence_min(p: &Value) -> Option<usize> {
    if ["Pattern", "PatternTest", "Condition"].contains(&p.head().unwrap_or("")) {
        return p.args().last().and_then(|_| {
            sequence_min(if p.is("Pattern") {
                &p.args()[1]
            } else {
                &p.args()[0]
            })
        });
    }
    if p.is("BlankSequence") || p.is("Repeated") {
        Some(1)
    } else if p.is("BlankNullSequence") || p.is("RepeatedNull") {
        Some(0)
    } else {
        None
    }
}
fn repeated_core(p: &Value) -> Option<(&Value, usize, usize)> {
    if p.is("Pattern") {
        return repeated_core(p.args().get(1)?);
    }
    if !(p.is("Repeated") || p.is("RepeatedNull")) {
        return None;
    }
    let mut min = if p.is("Repeated") { 1 } else { 0 };
    let mut max = usize::MAX;
    if let Some(bound) = p.args().get(1) {
        if bound.is("List") {
            let a = bound.args();
            min = a.first()?.integer().ok()?.try_into().ok()?;
            max = if a.len() == 1 {
                min
            } else {
                a[1].integer().ok()?.try_into().ok()?
            };
        } else {
            max = bound.integer().ok()?.try_into().ok()?;
        }
    }
    Some((p.args().first()?, min, max))
}
// Only reorder comparable patterns. Incomparable definitions retain insertion
// order, as documented; predicates are never executed merely to rank rules.
pub(super) fn more_specific(a: &Value, b: &Value) -> bool {
    let ca = constraints(a);
    let cb = constraints(b);
    subsumes(b, a) && cb.is_subset(&ca) && (!subsumes(a, b) || ca != cb)
}
fn peel(p: &Value) -> &Value {
    if (p.is("Pattern") && p.args().len() == 2) || (p.is("HoldPattern") && p.args().len() == 1) {
        peel(if p.is("Pattern") {
            &p.args()[1]
        } else {
            &p.args()[0]
        })
    } else {
        p
    }
}
fn subsumes(g: &Value, s: &Value) -> bool {
    let (g, s) = (peel(g), peel(s));
    if g == s {
        return true;
    }
    if s.is("Condition") || s.is("PatternTest") {
        return subsumes(g, &s.args()[0]);
    }
    if g.is("Condition") || g.is("PatternTest") {
        return false;
    }
    if g.is("Optional") {
        return !g.args().is_empty() && subsumes(&g.args()[0], s);
    }
    if g.is("Alternatives") {
        return g.args().iter().any(|g| subsumes(g, s));
    }
    if s.is("Alternatives") {
        return s.args().iter().all(|s| subsumes(g, s));
    }
    if g.is("Blank") {
        if g.args().is_empty() {
            return sequence_min(s).is_none() && !s.is("Optional");
        }
        if s.is("Blank") {
            return g.args() == s.args();
        }
        let head = match s {
            Value::Call(h, _) => h.name().unwrap_or(""),
            Value::Str(_) => "String",
            Value::Expr(e) => match e.node() {
                Node::Symbol(_) => "Symbol",
                Node::Number(_) => {
                    if e.to_string().contains('/') {
                        "Rational"
                    } else if e.to_string().contains('.') {
                        "Real"
                    } else {
                        "Integer"
                    }
                }
                _ => "",
            },
        };
        return g.args()[0].name() == Some(head);
    }
    if let (Value::Call(gh, ga), Value::Call(sh, sa)) = (g, s) {
        if !subsumes(gh, sh) {
            return false;
        }
        if ga.len() == sa.len() && ga.iter().zip(sa).all(|(g, s)| subsumes(g, s)) {
            return true;
        }
        if ga.len() == 1
            && let Some(min) = sequence_min(&ga[0])
        {
            let q = peel(&ga[0]);
            if q.is("BlankSequence") || q.is("BlankNullSequence") {
                let blank = Value::Call(
                    Box::new(Value::Expr(match q {
                        Value::Call(h, _) => match h.as_ref() {
                            Value::Expr(e) => e.clone(),
                            _ => return false,
                        },
                        _ => return false,
                    })),
                    q.args().to_vec(),
                );
                // A sequence of untyped blanks contains every fixed argument list.
                return sa.len() >= min
                    && (blank.args().is_empty()
                        || sa
                            .iter()
                            .all(|p| peel(p).is("Blank") && peel(p).args() == q.args()));
            }
        }
    }
    false
}

fn argument_pattern(p: &Value) -> &Value {
    if p.is("HoldPattern") && p.args().len() == 1 {
        argument_pattern(&p.args()[0])
    } else {
        p
    }
}

fn constraints(p: &Value) -> HashSet<(Vec<usize>, Vec<usize>)> {
    fn collect(
        p: &Value,
        path: &mut Vec<usize>,
        first: &mut HashMap<String, Vec<usize>>,
        out: &mut HashSet<(Vec<usize>, Vec<usize>)>,
    ) {
        if p.is("Verbatim") {
            return;
        }
        if p.is("Pattern") && p.args().len() == 2 {
            if let Some(n) = p.args()[0].name() {
                if let Some(old) = first.get(n) {
                    if old.as_slice() != path.as_slice() {
                        out.insert((old.clone(), path.clone()));
                    }
                } else {
                    first.insert(n.into(), path.clone());
                }
            }
            collect(&p.args()[1], path, first, out);
            return;
        }
        if p.is("Condition") || p.is("PatternTest") || p.is("HoldPattern") {
            if let Some(p) = p.args().first() {
                collect(p, path, first, out);
            }
            return;
        }
        if let Value::Call(h, a) = p {
            path.push(0);
            collect(h, path, first, out);
            path.pop();
            for (i, x) in a.iter().enumerate() {
                path.push(i + 1);
                collect(x, path, first, out);
                path.pop();
            }
        }
    }
    let mut out = HashSet::new();
    collect(p, &mut vec![], &mut HashMap::new(), &mut out);
    out
}
pub(super) fn alpha_pattern(t: &T) -> T {
    fn names(t: &T, b: &mut HashMap<String, String>) {
        if t.is("Verbatim") {
            return;
        }
        if t.is("Pattern")
            && let Some(n) = t.args().first().and_then(T::sym)
        {
            let i = b.len();
            b.entry(n.into()).or_insert_with(|| format!("$#{i}"));
        }
        if let T::App(h, a) = t {
            names(h, b);
            for x in a {
                names(x, b);
            }
        }
    }
    fn norm(t: &T, b: &HashMap<String, String>) -> T {
        if t.is("Verbatim") {
            return t.clone();
        }
        if t.is("HoldPattern") && t.args().len() == 1 {
            return norm(&t.args()[0], b);
        }
        match t {
            T::Sym(n) => T::Sym(b.get(n).cloned().unwrap_or_else(|| n.clone())),
            T::App(h, a) => T::App(Box::new(norm(h, b)), a.iter().map(|x| norm(x, b)).collect()),
            _ => t.clone(),
        }
    }
    let mut b = HashMap::new();
    names(t, &mut b);
    norm(t, &b)
}

//! Alpha-renaming and lexical substitution. Initializers are outside a local
//! binder; nested binders shadow an incoming substitution rather than capturing it.
use super::*;
impl Session {
    pub(super) fn fresh_name(&self, name: &str) -> String {
        let n = self.serial.get() + 1;
        self.serial.set(n);
        let fresh = format!("{name}${n}");
        self.symbols.borrow_mut().insert(fresh.clone());
        fresh
    }
    pub(super) fn substitute(&self, v: &Value, b: &HashMap<String, Value>) -> Value {
        if b.is_empty() {
            return v.clone();
        }
        let Value::Call(h, a) = v else {
            return self.raw_substitute(v, b);
        };
        let kind = h.name().unwrap_or("");
        let lexical = [
            "Function",
            "Module",
            "With",
            "Rule",
            "RuleDelayed",
            "SetDelayed",
        ]
        .contains(&kind);
        if !lexical || a.len() < 2 {
            return Value::Call(
                Box::new(self.substitute(h, b)),
                a.iter().map(|v| self.substitute(v, b)).collect(),
            );
        }
        let names = if ["Rule", "RuleDelayed", "SetDelayed"].contains(&kind) {
            pattern_names(&a[0])
        } else {
            local_names(&a[0])
        };
        let mut masked = b.clone();
        for n in &names {
            masked.remove(n);
        }
        let mut free = HashSet::new();
        for replacement in masked.values() {
            free_names(replacement, &mut free);
        }
        let mut rename = HashMap::new();
        for n in &names {
            if free.contains(n) {
                rename.insert(n.clone(), self.sym(&self.fresh_name(n)));
            }
        }
        let mut lhs = a[0].clone();
        if ["Module", "With"].contains(&kind) {
            if let Value::Call(lh, ls) = lhs {
                lhs = Value::Call(
                    lh,
                    ls.into_iter()
                        .map(|x| {
                            if (x.is("Set") || x.is("SetDelayed")) && x.args().len() == 2 {
                                self.call(
                                    "Set",
                                    vec![
                                        self.raw_substitute(&x.args()[0], &rename),
                                        self.substitute(&x.args()[1], b),
                                    ],
                                )
                            } else {
                                self.raw_substitute(&x, &rename)
                            }
                        })
                        .collect(),
                );
            }
        } else {
            lhs = self.raw_substitute(&lhs, &rename);
            if ["Rule", "RuleDelayed", "SetDelayed"].contains(&kind) {
                lhs = self.raw_substitute(&lhs, &masked);
            }
        }
        let mut out = vec![lhs];
        for body in &a[1..] {
            let renamed = self.substitute(body, &rename);
            out.push(self.substitute(&renamed, &masked));
        }
        Value::Call(h.clone(), out)
    }
}
fn local_names(v: &Value) -> Vec<String> {
    let vs = if v.is("List") {
        v.args()
    } else {
        std::slice::from_ref(v)
    };
    vs.iter()
        .filter_map(|v| {
            if v.is("Set") || v.is("SetDelayed") {
                v.args().first().and_then(Value::name)
            } else {
                v.name()
            }
        })
        .map(str::to_owned)
        .collect()
}
pub(super) fn pattern_names(v: &Value) -> Vec<String> {
    let mut out = vec![];
    fn visit(v: &Value, out: &mut Vec<String>) {
        if v.is("Verbatim") {
            return;
        }
        if v.is("Pattern")
            && let Some(n) = v.args().first().and_then(Value::name)
        {
            out.push(n.into());
        }
        if let Value::Call(_, a) = v {
            for x in a {
                visit(x, out);
            }
        }
    }
    visit(v, &mut out);
    out
}
fn free_names(v: &Value, out: &mut HashSet<String>) {
    if let Some(n) = v.name() {
        out.insert(n.into());
        return;
    }
    if let Value::Call(h, a) = v {
        let mut inside = HashSet::new();
        for x in a {
            free_names(x, &mut inside);
        }
        if a.len() >= 2
            && [
                "Function",
                "Module",
                "With",
                "Rule",
                "RuleDelayed",
                "SetDelayed",
            ]
            .contains(&h.name().unwrap_or(""))
        {
            let names = if h.name() == Some("Function")
                || h.name() == Some("Module")
                || h.name() == Some("With")
            {
                local_names(&a[0])
            } else {
                pattern_names(&a[0])
            };
            for n in names {
                inside.remove(&n);
            }
        }
        out.extend(inside);
    } else if let Value::Expr(e) = v {
        fn symbols(e: &Expr, out: &mut HashSet<String>) {
            if let Node::Symbol(s) = e.node() {
                out.insert(s.name().into());
            }
            for x in e.args() {
                symbols(x, out);
            }
        }
        symbols(e, out);
    }
}

impl Session {
    // Session-owned definition edges do not by themselves keep Temporary
    // symbols alive. Non-temporary definitions and returned native expressions do.
    pub(super) fn collect_temporary(&mut self) {
        if self.temporary_symbols.is_empty() {
            return;
        }
        let mut counts: HashMap<String, usize> = self
            .temporary_symbols
            .keys()
            .map(|n| (n.clone(), 1))
            .collect();
        let mut nodes = HashSet::new();
        fn expr(e: &Expr, counts: &mut HashMap<String, usize>, nodes: &mut HashSet<Expr>) {
            if let Node::Symbol(s) = e.node() {
                if let Some(n) = counts.get_mut(s.name()) {
                    *n += 1;
                }
            }
            if nodes.insert(e.clone()) {
                for child in e.args() {
                    expr(child, counts, nodes);
                }
            }
        }
        fn value(v: &Value, counts: &mut HashMap<String, usize>, nodes: &mut HashSet<Expr>) {
            match v {
                Value::Expr(e) => expr(e, counts, nodes),
                Value::Call(h, a) => {
                    value(h, counts, nodes);
                    for x in a {
                        value(x, counts, nodes);
                    }
                }
                _ => {}
            }
        }
        let mut live = HashSet::new();
        for (name, v) in &self.own {
            value(v, &mut counts, &mut nodes);
            if !self.temporary_symbols.contains_key(name) {
                free_names(v, &mut live);
            }
        }
        for table in [&self.down, &self.up] {
            for (name, defs) in table {
                for d in defs {
                    value(&d.lhs, &mut counts, &mut nodes);
                    value(&d.rhs, &mut counts, &mut nodes);
                    if !self.temporary_symbols.contains_key(name) {
                        free_names(&d.lhs, &mut live);
                        free_names(&d.rhs, &mut live);
                    }
                }
            }
        }
        for v in self.defaults.values() {
            value(v, &mut counts, &mut nodes);
            free_names(v, &mut live);
        }
        for defs in self.default_rules.values() {
            for d in defs {
                value(&d.lhs, &mut counts, &mut nodes);
                value(&d.rhs, &mut counts, &mut nodes);
                free_names(&d.rhs, &mut live);
            }
        }
        drop(nodes);
        for (n, e) in &self.temporary_symbols {
            if e.strong_count() > counts[n] {
                live.insert(n.clone());
            }
        }
        loop {
            let before = live.len();
            for n in live.clone() {
                if let Some(v) = self.own.get(&n) {
                    free_names(v, &mut live);
                }
                for table in [&self.down, &self.up] {
                    if let Some(ds) = table.get(&n) {
                        for d in ds {
                            free_names(&d.rhs, &mut live);
                        }
                    }
                }
            }
            if before == live.len() {
                break;
            }
        }
        let dead: Vec<_> = self
            .temporary_symbols
            .keys()
            .filter(|n| !live.contains(*n))
            .cloned()
            .collect();
        for n in dead {
            self.temporary_symbols.remove(&n);
            self.own.remove(&n);
            self.down.remove(&n);
            self.up.remove(&n);
            self.attrs.remove(&n);
            self.symbols.borrow_mut().remove(&n);
        }
    }
}

//! Tier-one language builtins. All execution and state live here, not in Python.
use super::*;
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, Zero};
const BUILTINS: &[&str] = &[
    "Identity",
    "Head",
    "FullForm",
    "InputForm",
    "Not",
    "Equal",
    "Unequal",
    "Less",
    "Greater",
    "LessEqual",
    "GreaterEqual",
    "Return",
    "Break",
    "Continue",
    "Slot",
    "SlotSequence",
    "Positive",
    "Negative",
    "NonNegative",
    "NonPositive",
    "ListQ",
    "AtomQ",
    "Definition",
    "Protect",
    "Unprotect",
    "Sequence",
    "Unevaluated",
    "Evaluate",
    "HoldAllComplete",
    "Default",
    "Message",
    "MessageName",
    "ClearAll",
    "Remove",
    "Begin",
    "End",
    "Context",
    "Contexts",
    "Names",
    "StringJoin",
    "StringLength",
    "StringReplace",
    "ToString",
    "ToExpression",
    "Sort",
    "SortBy",
    "Union",
    "Tally",
    "Partition",
    "Flatten",
    "Transpose",
    "Position",
    "Cases",
    "DeleteCases",
    "Count",
    "Total",
    "Accumulate",
    "MapIndexed",
    "Thread",
    "Outer",
    "Inner",
    "NestList",
    "FixedPoint",
    "FixedPointList",
    "SameQ",
    "UnsameQ",
    "TrueQ",
    "MatchQ",
    "FreeQ",
    "MemberQ",
    "Mod",
    "Quotient",
    "GCD",
    "LCM",
    "PrimeQ",
    "Prime",
    "FactorInteger",
    "Floor",
    "Ceiling",
    "Round",
    "IntegerDigits",
    "Except",
    "Alternatives",
    "PatternTest",
    "Repeated",
    "RepeatedNull",
    "Blank",
    "BlankSequence",
    "BlankNullSequence",
    "Optional",
    "Verbatim",
    "True",
    "False",
    "Null",
    "Pi",
    "E",
    "I",
    "Infinity",
    "Integer",
    "Symbol",
    "Real",
    "String",
    "Rational",
    "List",
    "Pattern",
    "Rule",
    "RuleDelayed",
    "Function",
    "Module",
    "With",
    "Block",
    "$Context",
    "$ContextPath",
    "$IterationLimit",
    "$RecursionLimit",
    "General",
    "NumericQ",
    "NumberQ",
    "IntegerQ",
    "OddQ",
    "EvenQ",
    "All",
    "Automatic",
];
impl Session {
    pub(super) fn install_tier1(&mut self) {
        self.system_symbols.extend(self.attrs.keys().cloned());
        self.system_symbols
            .extend(BUILTINS.iter().map(|s| s.to_string()));
        self.system_symbols.extend(
            [
                "Flat",
                "Orderless",
                "OneIdentity",
                "Listable",
                "HoldAll",
                "HoldFirst",
                "HoldRest",
                "HoldAllComplete",
                "SequenceHold",
                "NHoldAll",
                "NHoldFirst",
                "NHoldRest",
                "Locked",
                "ReadProtected",
                "Temporary",
                "Protected",
                "NumericFunction",
            ]
            .into_iter()
            .map(str::to_string),
        );
        self.attrs
            .entry("List".into())
            .or_default()
            .insert("Locked".into());
        for h in ["And", "Or"] {
            self.attrs.entry(h.into()).or_default().extend(
                ["Flat", "HoldAll", "OneIdentity", "Protected"]
                    .into_iter()
                    .map(str::to_owned),
            );
        }
        for h in BUILTINS {
            self.symbols.borrow_mut().insert((*h).into());
        }
        for h in [
            "Definition",
            "Protect",
            "Unprotect",
            "Verbatim",
            "ClearAll",
            "Remove",
            "Message",
            "MessageName",
            "Default",
            "Begin",
            "End",
            "Context",
            "N",
        ] {
            self.attrs
                .entry(h.into())
                .or_default()
                .insert("HoldAll".into());
        }
        for h in [
            "Rule",
            "RuleDelayed",
            "Set",
            "SetDelayed",
            "UpSet",
            "UpSetDelayed",
        ] {
            self.attrs
                .entry(h.into())
                .or_default()
                .insert("SequenceHold".into());
        }
        self.attrs.insert(
            "HoldComplete".into(),
            ["HoldAllComplete", "Protected"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        );
        for h in BUILTINS {
            self.attrs
                .entry((*h).into())
                .or_default()
                .insert("Protected".into());
        }
        for h in [
            "Mod",
            "Quotient",
            "Floor",
            "Ceiling",
            "Round",
            "PrimeQ",
            "Prime",
            "IntegerDigits",
        ] {
            self.attrs
                .entry(h.into())
                .or_default()
                .insert("Listable".into());
        }
    }
    pub(super) fn resolve_name(&self, n: &str) -> String {
        let resolved = if let Some(short) = n.strip_prefix("Global`") {
            if self.system_symbols.contains(short) {
                n.into()
            } else {
                short.into()
            }
        } else if let Some(short) = n.strip_prefix("System`") {
            if self.system_symbols.contains(short) {
                short.into()
            } else {
                n.into()
            }
        } else if n.contains('`')
            || self.current_context == "Global`"
            || self.system_symbols.contains(n)
            || self.symbols.borrow().contains(n)
        {
            n.into()
        } else {
            format!("{}{n}", self.current_context)
        };
        self.symbols.borrow_mut().insert(resolved.clone());
        self.reborn.get(&resolved).cloned().unwrap_or(resolved)
    }
    pub fn definitions(&self) -> Value {
        let mut names: Vec<_> = self
            .own
            .keys()
            .chain(self.down.keys())
            .chain(self.up.keys())
            .chain(
                self.attrs
                    .keys()
                    .filter(|n| !self.system_symbols.contains(*n)),
            )
            .cloned()
            .collect();
        names.extend(
            self.definition_sources
                .iter()
                .flat_map(|s| s.down_values.keys())
                .cloned(),
        );
        names.extend(self.default_rules.keys().cloned());
        names.extend(self.defaults.keys().map(|(n, _, _)| n.clone()));
        names.extend(self.message_text.keys().map(|(n, _)| n.clone()));
        names.sort();
        names.dedup();
        self.call(
            "List",
            names
                .into_iter()
                .map(|n| {
                    let mut ds = vec![];
                    if let Some(attrs) = self.attrs.get(&n) {
                        let mut attrs: Vec<_> = attrs.iter().collect();
                        attrs.sort();
                        ds.push(self.call(
                            "Rule",
                            vec![
                                self.call("Attributes", vec![self.sym(&n)]),
                                self.call("List", attrs.into_iter().map(|s| self.sym(s)).collect()),
                            ],
                        ));
                    }
                    if !self.attr(&n, "ReadProtected") {
                        if let Some(v) = self.own.get(&n) {
                            ds.push(self.call(
                                "RuleDelayed",
                                vec![self.call("HoldPattern", vec![self.sym(&n)]), v.clone()],
                            ));
                        }
                        for table in [&self.down, &self.up] {
                            if let Some(vs) = table.get(&n) {
                                for d in vs {
                                    ds.push(self.call(
                                        "RuleDelayed",
                                        vec![
                                            self.call("HoldPattern", vec![d.lhs.clone()]),
                                            d.rhs.clone(),
                                        ],
                                    ));
                                }
                            }
                        }
                        ds.extend(self.lower_source_down_values(&n).filter_map(Result::ok));
                        for d in self.default_rules.get(&n).into_iter().flatten() {
                            ds.push(self.call("RuleDelayed", vec![d.lhs.clone(), d.rhs.clone()]));
                        }
                        let mut defaults: Vec<_> = self
                            .defaults
                            .iter()
                            .filter(|((head, _, _), _)| head == &n)
                            .collect();
                        defaults.sort_by_key(|((_, p, t), _)| (*p, *t));
                        for ((_, p, t), v) in defaults {
                            let mut args = vec![self.sym(&n)];
                            if *p > 0 {
                                args.push(self.num(*p as i64));
                            }
                            if *t > 0 {
                                args.push(self.num(*t as i64));
                            }
                            ds.push(self.call("Rule", vec![self.call("Default", args), v.clone()]));
                        }
                        let mut messages: Vec<_> = self
                            .message_text
                            .iter()
                            .filter(|((head, _), _)| head == &n)
                            .collect();
                        messages.sort_by_key(|((_, tag), _)| tag.as_str());
                        for ((_, tag), text) in messages {
                            ds.push(self.call(
                                "RuleDelayed",
                                vec![
                                    self.call(
                                        "MessageName",
                                        vec![self.sym(&n), Value::Str(tag.clone())],
                                    ),
                                    Value::Str(text.clone()),
                                ],
                            ));
                        }
                    }
                    self.call("Rule", vec![self.sym(&n), self.call("List", ds)])
                })
                .collect(),
        )
    }
    pub(super) fn message_key(&self, v: &Value) -> Result<(String, String)> {
        let a = v.args();
        if !v.is("MessageName") || a.len() != 2 {
            return Err("Message::name: message name expected".into());
        }
        let name = a[0].name().ok_or("Message name requires symbol")?.into();
        let tag = match &a[1] {
            Value::Str(s) => s.clone(),
            v => v.name().ok_or("message tag")?.into(),
        };
        Ok((name, tag))
    }
    fn text_message(&mut self, key: (String, String), args: &[Value]) -> Value {
        let mut text = self.message_text.get(&key).cloned().unwrap_or_else(|| {
            match (key.0.as_str(), key.1.as_str()) {
                ("General", "argx") => {
                    "`1` called with `2` arguments; 1 argument is expected.".into()
                }
                ("General", "stop") => {
                    "Further output of `1` will be suppressed during this calculation.".into()
                }
                (_, "argx") => "`1` called with `2` arguments; 1 argument is expected.".into(),
                _ => "Message text not found.".into(),
            }
        });
        for (i, v) in args.iter().enumerate() {
            let v = if let Value::Str(s) = v {
                s.clone()
            } else {
                self.input_form(v)
            };
            text = text.replace(&format!("`{}`", i + 1), &v);
        }
        self.messages
            .push(format!("{}::{}: {}", key.0, key.1, text));
        self.null()
    }
    fn boolean(&self, b: bool) -> Value {
        self.sym(if b { "True" } else { "False" })
    }
    pub(super) fn invoke(&mut self, f: &Value, a: Vec<Value>) -> Eval {
        self.eval(Value::Call(Box::new(f.clone()), a))
    }
    pub(super) fn list(&self, a: Vec<Value>) -> Value {
        self.call("List", a)
    }
    pub(super) fn tier1(
        &mut self,
        h: &str,
        a: &[Value],
    ) -> std::result::Result<Option<Value>, Flow> {
        let need = |n: usize| -> std::result::Result<(), Flow> {
            if a.len() < n {
                Err(format!(
                    "{h}::argx: {h} called with {} arguments; {n} arguments are expected.",
                    a.len()
                )
                .into())
            } else {
                Ok(())
            }
        };
        let v = match h {
            "Evaluate" => {
                if a.len() == 1 {
                    self.eval(a[0].clone())?
                } else {
                    let mut xs = vec![];
                    for x in a {
                        xs.push(self.eval(x.clone())?);
                    }
                    self.call("Sequence", xs)
                }
            }
            "Unevaluated" => return Ok(None),
            "Definition" => {
                need(1)?;
                let name = a[0].name().ok_or("Definition::ssym: Symbol expected.")?;
                let display = if self.attr(name, "ReadProtected") {
                    let attrs = self.eval(self.call("Attributes", vec![a[0].clone()]))?;
                    self.full_form(&attrs)
                } else {
                    let defs = self.definitions();
                    let selected = self.list(
                        defs.args()
                            .iter()
                            .filter(|r| r.args().first().and_then(Value::name) == Some(name))
                            .cloned()
                            .collect(),
                    );
                    self.full_form(&selected)
                };
                self.printed.push(display);
                self.null()
            }
            "Protect" | "Unprotect" => {
                let mut out = vec![];
                for x in a {
                    let n = x.name().ok_or("Symbol expected")?;
                    if self.attr(n, "Locked") {
                        return Err(format!("{h}::locked: Symbol {n} is Locked.").into());
                    }
                    let attrs = self.attrs.entry(n.into()).or_default();
                    if h == "Protect" {
                        attrs.insert("Protected".into());
                    } else {
                        attrs.remove("Protected");
                    }
                    out.push(Value::Str(n.into()));
                }
                self.list(out)
            }
            "Default" => {
                need(1)?;
                let name = a[0].name().ok_or("Default head")?;
                let p = a.get(1).map(Value::integer).transpose()?.unwrap_or(0) as usize;
                let n = a.get(2).map(Value::integer).transpose()?.unwrap_or(0) as usize;
                if let Some(v) = self.default_value(name, p, n)? {
                    v
                } else {
                    return Ok(None);
                }
            }
            "Begin" => {
                need(1)?;
                let Value::Str(context) = self.eval(a[0].clone())? else {
                    return Err("Begin::cxls: Context must be a string.".to_string().into());
                };
                if !context.ends_with('`') {
                    return Err("Begin::cxls: Context must end with a backquote."
                        .to_string()
                        .into());
                }
                self.context_stack.push(self.current_context.clone());
                self.current_context = if let Some(suffix) = context.strip_prefix('`') {
                    format!("{}{}", self.current_context, suffix)
                } else {
                    context
                };
                Value::Str(self.current_context.clone())
            }
            "End" => {
                let old = self.current_context.clone();
                if let Some(previous) = self.context_stack.pop() {
                    self.current_context = previous;
                } else {
                    self.messages
                        .push("End::noctx: No previous context defined.".into());
                }
                Value::Str(old)
            }
            "Context" => {
                need(1)?;
                let raw = a[0].name().ok_or("Context::normal: Symbol expected.")?;
                let n = self.aliases.get(raw).map(String::as_str).unwrap_or(raw);
                Value::Str(if let Some((c, _)) = n.rsplit_once('`') {
                    format!("{c}`")
                } else if self.system_symbols.contains(n)
                    || self
                        .attrs
                        .get(n)
                        .is_some_and(|_| !self.symbols.borrow().contains(n))
                {
                    "System`".into()
                } else {
                    "Global`".into()
                })
            }
            "Clear" | "ClearAll" | "Remove" => {
                let mut names = vec![];
                for x in a {
                    match x {
                        Value::Str(pattern) => {
                            names.extend(
                                self.symbols
                                    .borrow()
                                    .iter()
                                    .filter(|n| {
                                        let context = if let Some((context, _)) = n.rsplit_once('`')
                                        {
                                            format!("{context}`")
                                        } else if self.system_symbols.contains(*n) {
                                            "System`".into()
                                        } else {
                                            "Global`".into()
                                        };
                                        let full = if n.contains('`') {
                                            (*n).clone()
                                        } else {
                                            format!("{context}{n}")
                                        };
                                        if pattern.contains('`') {
                                            glob(pattern, &full)
                                        } else {
                                            context == self.current_context && glob(pattern, n)
                                        }
                                    })
                                    .map(|n| {
                                        self.reborn.get(n).cloned().unwrap_or_else(|| n.clone())
                                    }),
                            );
                        }
                        v => {
                            if let Some(n) = v.name() {
                                names.push(n.into());
                            } else {
                                return Err(format!("{h}::ssym: Symbol or string expected.").into());
                            }
                        }
                    }
                }
                for n in names {
                    if self.attr(&n, "Protected") {
                        return Err(format!("{h}::wrsym: Symbol {n} is Protected.").into());
                    }
                    if h != "Clear" && self.attr(&n, "Locked") {
                        return Err(format!("{h}::locked: Symbol {n} is Locked.").into());
                    }
                    self.own.remove(&n);
                    self.down.remove(&n);
                    self.up.remove(&n);
                    if h != "Clear" {
                        self.defaults.retain(|(head, _, _), _| head != &n);
                        self.default_rules.remove(&n);
                        self.message_text.retain(|(head, _), _| head != &n);
                    }
                    if h != "Clear" {
                        self.temporary_symbols.remove(&n);
                        self.attrs.remove(&n);
                    }
                    if h == "Remove" {
                        let canonical = self.aliases.get(&n).cloned().unwrap_or_else(|| n.clone());
                        self.symbols.borrow_mut().remove(&canonical);
                        self.removed_names.insert(n.clone(), canonical.clone());
                        let fresh = self.fresh_name(&format!("{canonical}$removed"));
                        self.symbols.borrow_mut().remove(&fresh);
                        self.aliases.insert(fresh.clone(), canonical.clone());
                        self.reborn.insert(canonical, fresh);
                    }
                }
                self.null()
            }
            "MessageName" => {
                let key = self.message_key(&self.call(h, a.to_vec()))?;
                if let Some(text) = self.message_text.get(&key) {
                    Value::Str(text.clone())
                } else {
                    return Ok(None);
                }
            }
            "Message" => {
                need(1)?;
                let key = self.message_key(&a[0])?;
                let mut xs = vec![];
                for x in &a[1..] {
                    xs.push(self.eval(x.clone())?);
                }
                self.text_message(key, &xs)
            }
            "StringJoin" => {
                let mut out = String::new();
                for x in a {
                    match x {
                        Value::Str(s) => out.push_str(s),
                        v if v.is("List") => {
                            for x in v.args() {
                                if let Value::Str(s) = x {
                                    out.push_str(s)
                                } else {
                                    return Err("StringJoin::string: String expected."
                                        .to_string()
                                        .into());
                                }
                            }
                        }
                        _ => return Err("StringJoin::string: String expected.".to_string().into()),
                    }
                }
                Value::Str(out)
            }
            "StringLength" => {
                need(1)?;
                let Value::Str(s) = &a[0] else {
                    return Err("StringLength::string: String expected.".to_string().into());
                };
                self.num(s.chars().count() as i64)
            }
            "StringReplace" => {
                need(2)?;
                let Value::Str(s) = &a[0] else {
                    return Err("StringReplace::strse: String expected.".to_string().into());
                };
                let rs = if a[1].is("List") {
                    a[1].args()
                } else {
                    &a[1..2]
                };
                let mut rules = vec![];
                for r in rs {
                    if !(r.is("Rule") || r.is("RuleDelayed")) || r.args().len() != 2 {
                        return Err("StringReplace::reps: Rules expected.".to_string().into());
                    }
                    let (Value::Str(from), Value::Str(to)) = (&r.args()[0], &r.args()[1]) else {
                        return Err("StringReplace::reps: Literal string rules expected."
                            .to_string()
                            .into());
                    };
                    if from.is_empty() {
                        return Err("StringReplace::reps: Empty literal pattern."
                            .to_string()
                            .into());
                    }
                    rules.push((from, to));
                }
                let mut out = String::new();
                let mut rest = s.as_str();
                while !rest.is_empty() {
                    if let Some((from, to)) = rules
                        .iter()
                        .find(|(from, _)| rest.starts_with(from.as_str()))
                    {
                        out.push_str(to);
                        rest = &rest[from.len()..];
                    } else {
                        let ch = rest.chars().next().unwrap();
                        out.push(ch);
                        rest = &rest[ch.len_utf8()..];
                    }
                }
                Value::Str(out)
            }
            "ToString" => {
                need(1)?;
                Value::Str(if a.get(1).and_then(Value::name) == Some("FullForm") {
                    self.full_form(&a[0])
                } else if let Value::Str(s) = &a[0] {
                    s.clone()
                } else {
                    self.input_form(&a[0])
                })
            }
            "ToExpression" => {
                need(1)?;
                let Value::Str(s) = &a[0] else {
                    return Err("ToExpression::notstrbox: String expected."
                        .to_string()
                        .into());
                };
                let parsed = parser::parse(s)?;
                let mut value = self.lower_term(&parsed)?;
                if let Some(head) = a.get(2) {
                    value = Value::Call(Box::new(head.clone()), vec![value]);
                }
                self.eval(value)?
            }
            "Sort" | "SortBy" | "Union" => {
                need(1)?;
                let data = if h == "Union" {
                    let mut xs = vec![];
                    for x in a {
                        xs.extend_from_slice(self.structure(x)?.args());
                    }
                    self.list(xs)
                } else {
                    self.structure(&a[0])?
                };
                let Value::Call(head, mut xs) = data else {
                    return Err(format!("{h}::normal: Nonatomic expression expected.").into());
                };
                if h == "SortBy" {
                    need(2)?;
                    let mut keys = vec![];
                    for (i, x) in xs.iter().enumerate() {
                        let key = self.invoke(&a[1], vec![x.clone()])?;
                        keys.push((key, i));
                    }
                    keys.sort_by(|(a, _), (b, _)| canonical_cmp(self, a, b));
                    xs = keys.into_iter().map(|(_, i)| xs[i].clone()).collect();
                } else if h == "Sort" && a.len() > 1 {
                    for i in 1..xs.len() {
                        let mut j = i;
                        while j > 0
                            && self
                                .invoke(&a[1], vec![xs[j].clone(), xs[j - 1].clone()])?
                                .name()
                                == Some("True")
                        {
                            xs.swap(j, j - 1);
                            j -= 1;
                        }
                    }
                } else {
                    xs.sort_by(|a, b| canonical_cmp(self, a, b));
                }
                if h == "Union" {
                    xs.dedup();
                }
                Value::Call(head, xs)
            }
            "Tally" => {
                need(1)?;
                let s = self.structure(&a[0])?;
                let mut groups: Vec<(Value, i64)> = vec![];
                for x in s.args() {
                    let mut found = None;
                    for (i, (value, _)) in groups.iter().enumerate() {
                        let equal = if let Some(test) = a.get(1) {
                            self.invoke(test, vec![value.clone(), x.clone()])?.name()
                                == Some("True")
                        } else {
                            value == x
                        };
                        if equal {
                            found = Some(i);
                            break;
                        }
                    }
                    if let Some(i) = found {
                        groups[i].1 += 1;
                    } else {
                        groups.push((x.clone(), 1));
                    }
                }
                self.list(
                    groups
                        .into_iter()
                        .map(|(x, n)| self.list(vec![x, self.num(n)]))
                        .collect(),
                )
            }
            "Partition" => {
                need(2)?;
                let n = a[1].integer()?;
                let step = a.get(2).map(Value::integer).transpose()?.unwrap_or(n);
                if n <= 0 || step <= 0 {
                    return Err("Partition::ilsmp: Positive integer sizes expected."
                        .to_string()
                        .into());
                }
                let data = self.structure(&a[0])?;
                let xs = data.args();
                let mut out = vec![];
                let mut i = 0;
                while i + n as usize <= xs.len() {
                    out.push(self.list(xs[i..i + n as usize].to_vec()));
                    i += step as usize;
                }
                self.list(out)
            }
            "Flatten" => {
                need(1)?;
                let n = a
                    .get(1)
                    .map(|n| {
                        if n.name() == Some("Infinity") {
                            Ok(usize::MAX)
                        } else {
                            n.integer().and_then(|n| {
                                usize::try_from(n).map_err(|_| "Flatten level".into())
                            })
                        }
                    })
                    .transpose()?
                    .unwrap_or(usize::MAX);
                let data = self.structure(&a[0])?;
                let target = a
                    .get(2)
                    .and_then(Value::name)
                    .or(data.head())
                    .unwrap_or("List");
                let mut xs = vec![];
                flatten(&data, target, n.saturating_add(1), &mut xs);
                Value::Call(Box::new(self.sym(data.head().unwrap_or("List"))), xs)
            }
            "Transpose" => {
                need(1)?;
                let rows = a[0].args();
                if rows.is_empty() {
                    self.list(vec![])
                } else {
                    let n = rows[0].args().len();
                    if rows.iter().any(|r| !r.is("List") || r.args().len() != n) {
                        return Err("Transpose::nmtx: Rectangular array expected."
                            .to_string()
                            .into());
                    }
                    self.list(
                        (0..n)
                            .map(|j| self.list(rows.iter().map(|r| r.args()[j].clone()).collect()))
                            .collect(),
                    )
                }
            }
            "MatchQ" => {
                need(2)?;
                let b = self.matches(&a[1], &a[0], &mut HashMap::new())?;
                self.boolean(b)
            }
            "IntegerQ" | "EvenQ" | "OddQ" => {
                need(1)?;
                let n = a[0]
                    .expr()
                    .ok()
                    .and_then(|e| e.to_string().parse::<BigInt>().ok());
                self.boolean(n.is_some_and(|n| {
                    h == "IntegerQ" || (h == "EvenQ" && n.is_even()) || (h == "OddQ" && n.is_odd())
                }))
            }
            "NumberQ" => {
                need(1)?;
                fn literal(e: &Expr) -> bool {
                    match e.node() {
                        Node::Number(_) | Node::Special(bela_core::Special::ImaginaryUnit) => true,
                        Node::Add(xs) | Node::Mul(xs) => xs.iter().all(literal),
                        _ => false,
                    }
                }
                let value = self.native(&a[0]).ok();
                self.boolean(value.as_ref().is_some_and(literal))
            }
            "Positive" | "Negative" | "NonNegative" | "NonPositive" => {
                need(1)?;
                self.eval(self.call(
                    match h {
                        "Positive" => "Greater",
                        "Negative" => "Less",
                        "NonNegative" => "GreaterEqual",
                        _ => "LessEqual",
                    },
                    vec![a[0].clone(), self.num(0)],
                ))?
            }
            "ListQ" => {
                need(1)?;
                self.boolean(a[0].is("List"))
            }
            "AtomQ" => {
                need(1)?;
                self.boolean(match &a[0] {
                    Value::Str(_) => true,
                    Value::Expr(e) => matches!(
                        e.node(),
                        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
                    ),
                    _ => false,
                })
            }
            "TrueQ" => {
                need(1)?;
                self.boolean(a[0].name() == Some("True"))
            }
            "SameQ" | "UnsameQ" => self.boolean(
                a.windows(2).all(|p| {
                    if h == "SameQ" {
                        p[0] == p[1]
                    } else {
                        p[0] != p[1]
                    }
                }) && (h != "UnsameQ"
                    || a.iter().enumerate().all(|(i, x)| !a[i + 1..].contains(x))),
            ),
            "Equal" | "Unequal" | "Less" | "Greater" | "LessEqual" | "GreaterEqual"
                if a.len() != 2 =>
            {
                if a.len() < 2 {
                    self.boolean(true)
                } else {
                    let mut unknown = false;
                    for i in 0..a.len() - 1 {
                        let js: Vec<usize> = if h == "Unequal" {
                            (i + 1..a.len()).collect()
                        } else {
                            vec![i + 1]
                        };
                        for j in js {
                            let r = self.eval(self.call(h, vec![a[i].clone(), a[j].clone()]))?;
                            if r.name() == Some("False") {
                                return Ok(Some(self.boolean(false)));
                            }
                            if r.name() != Some("True") {
                                unknown = true;
                            }
                        }
                    }
                    if unknown {
                        return Ok(None);
                    }
                    self.boolean(true)
                }
            }
            "Total" | "Accumulate" => {
                need(1)?;
                let data = self.structure(&a[0])?;
                let mut sum = self.num(0);
                let mut out = vec![];
                for x in data.args() {
                    sum = self.eval(self.call("Plus", vec![sum, x.clone()]))?;
                    out.push(sum.clone());
                }
                if h == "Total" { sum } else { self.list(out) }
            }
            "Thread" => {
                need(1)?;
                let Value::Call(head, xs) = self.structure(&a[0])? else {
                    return Ok(Some(a[0].clone()));
                };
                let target = a.get(1).and_then(Value::name).unwrap_or("List");
                if let Some(first) = xs.iter().find(|x| x.head() == Some(target)) {
                    let n = first.args().len();
                    if xs
                        .iter()
                        .any(|x| x.head() == Some(target) && x.args().len() != n)
                    {
                        return Err(
                            "Thread::tdlen: Objects of unequal length cannot be combined."
                                .to_string()
                                .into(),
                        );
                    }
                    let mut out = vec![];
                    for i in 0..n {
                        out.push(
                            self.eval(Value::Call(
                                head.clone(),
                                xs.iter()
                                    .map(|x| {
                                        if x.head() == Some(target) {
                                            x.args()[i].clone()
                                        } else {
                                            x.clone()
                                        }
                                    })
                                    .collect(),
                            ))?,
                        );
                    }
                    self.call(target, out)
                } else {
                    Value::Call(head, xs)
                }
            }
            "Outer" => {
                need(2)?;
                self.outer(&a[0], &a[1..], &mut vec![])?
            }
            "Inner" => {
                need(3)?;
                let combine = a.get(3).cloned().unwrap_or_else(|| self.sym("Plus"));
                self.inner(&a[0], &a[1], &a[2], &combine)?
            }
            "NestList" => {
                need(3)?;
                let n = a[2].integer()?;
                if !(0..=100000).contains(&n) {
                    return Err("NestList::intnm: Nonnegative integer expected."
                        .to_string()
                        .into());
                }
                let mut v = a[1].clone();
                let mut xs = vec![v.clone()];
                for _ in 0..n {
                    v = self.invoke(&a[0], vec![v])?;
                    xs.push(v.clone());
                }
                self.list(xs)
            }
            "FixedPoint" | "FixedPointList" => {
                need(2)?;
                let max = a
                    .get(2)
                    .map(|v| {
                        if v.name() == Some("Infinity") {
                            Ok(self.step_limit)
                        } else {
                            v.integer().and_then(|n| {
                                usize::try_from(n).map_err(|_| "FixedPoint count".into())
                            })
                        }
                    })
                    .transpose()?
                    .unwrap_or(self.step_limit);
                let mut v = a[1].clone();
                let mut xs = vec![v.clone()];
                for _ in 0..max {
                    let next = self.invoke(&a[0], vec![v.clone()])?;
                    xs.push(next.clone());
                    if next == v {
                        v = next;
                        break;
                    }
                    v = next;
                }
                if h == "FixedPoint" { v } else { self.list(xs) }
            }
            "N" => {
                need(1)?;
                let value = self.eval(a[0].clone())?;
                if let Some(p) = a.get(1) {
                    let spec = self.eval(p.clone())?;
                    self.numeric_targets(value, &spec)?
                } else {
                    self.numeric_hold(value, 15)?
                }
            }
            "Mod" | "Quotient" | "GCD" | "LCM" | "PrimeQ" | "Prime" | "FactorInteger" | "Floor"
            | "Ceiling" | "Round" | "IntegerDigits" => return self.numbers(h, a),
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
    fn numeric_targets(&mut self, v: Value, spec: &Value) -> Eval {
        if spec.name() == Some("Infinity")
            || (spec.is("List")
                && spec.args().len() == 2
                && spec.args().iter().all(|v| v.name() == Some("Infinity")))
        {
            return Ok(v);
        }
        match v {
            Value::Call(h, a) => {
                let name = h.name().unwrap_or("");
                let mut out = vec![];
                for (i, x) in a.into_iter().enumerate() {
                    let hold = self.attr(name, "NHoldAll")
                        || (i == 0 && self.attr(name, "NHoldFirst"))
                        || (i > 0 && self.attr(name, "NHoldRest"));
                    out.push(if hold {
                        x
                    } else {
                        self.numeric_targets(x, spec)?
                    });
                }
                self.eval(Value::Call(h, out))
            }
            Value::Expr(e) => {
                let value = Value::Expr(e);
                let (p, zero) = self.precision_spec(spec, &value)?;
                if zero {
                    let bits = ((f64::from(p) + 1.) * std::f64::consts::LOG2_10).round() as i64;
                    let f = bela_core::Float::from_mpf(bela_core::bela_mp::Mpf::zero(), bits)
                        .ok_or("invalid zero accuracy")?;
                    Ok(Value::Expr(
                        self.context.number(bela_core::Number::Float(f)),
                    ))
                } else {
                    self.numeric_hold(value, p)
                }
            }
            v => Ok(v),
        }
    }
    fn numeric_hold(&mut self, v: Value, p: u32) -> Eval {
        match v {
            Value::Expr(e) => {
                let e = self.native(&Value::Expr(e))?;
                Ok(Value::Expr(
                    self.context
                        .evalf(&e, i64::from(p), &Default::default())
                        .map_err(|e| format!("{e:?}"))?,
                ))
            }
            Value::Call(h, a) => {
                let name = h.name().unwrap_or("");
                let mut out = vec![];
                for (i, x) in a.into_iter().enumerate() {
                    let hold = self.attr(name, "NHoldAll")
                        || (i == 0 && self.attr(name, "NHoldFirst"))
                        || (i > 0 && self.attr(name, "NHoldRest"));
                    out.push(if hold { x } else { self.numeric_hold(x, p)? });
                }
                self.eval(Value::Call(h, out))
            }
            v => Ok(v),
        }
    }
    pub(super) fn delete_paths(
        &mut self,
        v: &Value,
        paths: &HashSet<Vec<usize>>,
        path: &mut Vec<usize>,
    ) -> Eval {
        let s = self.structure(v)?;
        if let Value::Call(h, a) = s {
            let mut out = vec![];
            for (i, x) in a.iter().enumerate() {
                path.push(i + 1);
                if !paths.contains(path) {
                    out.push(self.delete_paths(x, paths, path)?);
                }
                path.pop();
            }
            self.eval(Value::Call(h, out))
        } else {
            Ok(v.clone())
        }
    }
    fn outer(&mut self, f: &Value, lists: &[Value], args: &mut Vec<Value>) -> Eval {
        if lists.is_empty() {
            return self.invoke(f, args.clone());
        }
        let s = self.structure(&lists[0])?;
        if !s.is("List") {
            return Err("Outer::normal: Lists expected.".to_string().into());
        }
        let mut out = vec![];
        for x in s.args() {
            args.push(x.clone());
            out.push(self.outer(f, &lists[1..], args)?);
            args.pop();
        }
        Ok(self.list(out))
    }
    fn inner(&mut self, f: &Value, x: &Value, y: &Value, g: &Value) -> Eval {
        if !x.is("List") || !y.is("List") {
            return Err("Inner::normal: Lists expected.".to_string().into());
        }
        if x.args().iter().any(|x| x.is("List")) {
            let mut out = vec![];
            for row in x.args() {
                out.push(self.inner(f, row, y, g)?);
            }
            return Ok(self.list(out));
        }
        if y.args().iter().any(|x| x.is("List")) {
            let rows = y.args();
            let width = rows.first().map(|x| x.args().len()).unwrap_or(0);
            if rows.iter().any(|r| r.args().len() != width) {
                return Err("Inner::incom: Rectangular array expected."
                    .to_string()
                    .into());
            }
            let mut out = vec![];
            for i in 0..width {
                let col = self.list(rows.iter().map(|r| r.args()[i].clone()).collect());
                out.push(self.inner(f, x, &col, g)?);
            }
            return Ok(self.list(out));
        }
        if x.args().len() != y.args().len() {
            return Err("Inner::incom: Incommensurate arrays.".to_string().into());
        }
        let mut out = vec![];
        for (a, b) in x.args().iter().zip(y.args()) {
            out.push(self.invoke(f, vec![a.clone(), b.clone()])?);
        }
        self.invoke(g, out)
    }
    fn numbers(&mut self, h: &str, a: &[Value]) -> std::result::Result<Option<Value>, Flow> {
        if a.is_empty() && !["GCD", "LCM"].contains(&h) {
            return Err(format!("{h}::argx: Argument expected.").into());
        }
        let ints: Option<Vec<BigInt>> = a
            .iter()
            .map(|v| v.expr().ok()?.to_string().parse().ok())
            .collect();
        if ["Floor", "Ceiling", "Round"].contains(&h) {
            let x = self.native(&a[0])?;
            let step = if let Some(s) = a.get(1) {
                self.native(s)?
            } else {
                self.context.one()
            };
            let scaled = self.context.div(&x, &step)?;
            if h == "Round" && !Self::native_numeric(&scaled) {
                return Ok(None);
            }
            if h == "Round" {
                let (real, imag) = self.context.as_real_imag_pub(&scaled)?;
                if !imag.is_zero()
                    && !matches!(
                        imag.node(),
                        Node::Special(
                            bela_core::Special::NaN
                                | bela_core::Special::ComplexInfinity
                                | bela_core::Special::Infinity
                                | bela_core::Special::NegativeInfinity
                        )
                    )
                {
                    let real = self
                        .numbers("Round", &[Value::Expr(real)])?
                        .ok_or("Round::nnum: Numeric value expected.")?
                        .expr()?;
                    let imag = self
                        .numbers("Round", &[Value::Expr(imag)])?
                        .ok_or("Round::nnum: Numeric value expected.")?
                        .expr()?;
                    let term = self.context.mul(vec![
                        self.context.special(bela_core::Special::ImaginaryUnit),
                        imag,
                    ])?;
                    let rounded = self.context.add(vec![real, term])?;
                    return Ok(Some(Value::Expr(self.context.mul(vec![step, rounded])?)));
                }
            }
            let rounded = if h == "Round" {
                let half = self.context.rational(1, 2)?;
                let lower = self
                    .context
                    .func(bela_core::Func::Floor, std::slice::from_ref(&scaled))?;
                let frac = self.context.sub(&scaled, &lower)?;
                let midpoint = self
                    .eval(self.call("Equal", vec![Value::Expr(frac), Value::Expr(half.clone())]))?
                    .name()
                    == Some("True");
                let even = lower
                    .to_string()
                    .parse::<BigInt>()
                    .ok()
                    .is_some_and(|n| n.is_even());
                if midpoint && even {
                    lower
                } else {
                    let y = self.context.add(vec![scaled, half])?;
                    self.context.func(bela_core::Func::Floor, &[y])?
                }
            } else {
                self.context.func(
                    if h == "Floor" {
                        bela_core::Func::Floor
                    } else {
                        bela_core::Func::Ceiling
                    },
                    &[scaled],
                )?
            };
            return Ok(Some(Value::Expr(self.context.mul(vec![step, rounded])?)));
        }
        if ints.is_none() && ["GCD", "LCM"].contains(&h) {
            let fractions: Option<Vec<(BigInt, BigInt)>> = a
                .iter()
                .map(|v| {
                    let s = v.expr().ok()?.to_string();
                    let (n, d) = s.split_once('/').unwrap_or((&s, "1"));
                    Some((n.parse().ok()?, d.parse().ok()?))
                })
                .collect();
            if let Some(fs) = fractions {
                let (mut n, mut d) = if h == "GCD" {
                    (BigInt::zero(), BigInt::one())
                } else {
                    (BigInt::one(), BigInt::zero())
                };
                for (a, b) in fs {
                    if h == "GCD" {
                        n = n.gcd(&a);
                        d = d.lcm(&b);
                    } else {
                        n = n.lcm(&a);
                        d = d.gcd(&b);
                    }
                }
                return Ok(Some(Value::Expr(self.context.rational(
                    bela_core::Integer::from(n),
                    bela_core::Integer::from(d),
                )?)));
            }
        }
        if ints.is_none() && ["Mod", "Quotient"].contains(&h) && a.len() >= 2 {
            let xs: Option<Vec<_>> = a.iter().map(|v| self.native(v).ok()).collect();
            if let Some(xs) = xs
                && xs.iter().all(Expr::is_number)
            {
                if xs[1].is_zero() {
                    return Err(format!("{h}::divz: The argument 0 should be nonzero.").into());
                }
                let offset = xs.get(2).cloned().unwrap_or_else(|| self.context.zero());
                let shifted = self.context.sub(&xs[0], &offset)?;
                let ratio = self.context.div(&shifted, &xs[1])?;
                let q = self.context.func(bela_core::Func::Floor, &[ratio])?;
                return Ok(Some(Value::Expr(if h == "Quotient" {
                    q
                } else {
                    let multiple = self.context.mul(vec![q, xs[1].clone()])?;
                    self.context.sub(&xs[0], &multiple)?
                })));
            }
        }
        let Some(xs) = ints else {
            return Ok(None);
        };
        let make = |n: BigInt| Value::Expr(self.context.integer(bela_core::Integer::from(n)));
        let v = match h {
            "Mod" | "Quotient" => {
                if xs.len() < 2 {
                    return Err(format!("{h}::argx: Two arguments expected.").into());
                }
                if xs[1].is_zero() {
                    return Err(format!("{h}::divz: The argument 0 should be nonzero.").into());
                }
                if h == "Mod" {
                    let d = xs.get(2).cloned().unwrap_or_default();
                    make((&xs[0] - &d).mod_floor(&xs[1]) + d)
                } else {
                    let d = xs.get(2).cloned().unwrap_or_default();
                    make((&xs[0] - d).div_floor(&xs[1]))
                }
            }
            "GCD" => make(xs.iter().fold(BigInt::zero(), |r, n| r.gcd(n))),
            "LCM" => make(xs.iter().fold(BigInt::one(), |r, n| r.lcm(n))),
            "PrimeQ" => self.boolean(bela_ntheory::primetest::isprime(&xs[0])),
            "Prime" => {
                let n = a[0].integer()?;
                if n <= 0 {
                    return Err("Prime::intpp: Positive integer expected."
                        .to_string()
                        .into());
                }
                let p = bela_ntheory::generate::prime(n as u64).map_err(|e| format!("{e:?}"))?;
                make(p)
            }
            "FactorInteger" => {
                let fs = bela_ntheory::factor::factorint(&xs[0]);
                self.list(
                    fs.into_iter()
                        .map(|(p, n)| self.list(vec![make(p), self.num(n as i64)]))
                        .collect(),
                )
            }
            "IntegerDigits" => {
                let base = xs.get(1).cloned().unwrap_or_else(|| BigInt::from(10));
                if base < BigInt::from(2) {
                    return Err(
                        "IntegerDigits::ibase: Base must be an integer greater than 1."
                            .to_string()
                            .into(),
                    );
                }
                let mut n = xs[0].abs();
                let mut out = vec![];
                if n.is_zero() {
                    out.push(self.num(0));
                }
                while !n.is_zero() {
                    let (q, r) = n.div_rem(&base);
                    out.push(make(r));
                    n = q;
                }
                out.reverse();
                if let Some(length) = a.get(2) {
                    let len = length.integer()?;
                    if !(0..=100000).contains(&len) {
                        return Err("IntegerDigits::intnm: Nonnegative length expected."
                            .to_string()
                            .into());
                    }
                    if len as usize > out.len() {
                        let mut pad = vec![self.num(0); len as usize - out.len()];
                        pad.extend(out);
                        out = pad;
                    } else {
                        out = out[out.len() - len as usize..].to_vec();
                    }
                }
                self.list(out)
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
}
fn glob(p: &str, n: &str) -> bool {
    if let Some((a, b)) = p.split_once('*') {
        n.starts_with(a) && n.ends_with(b)
    } else {
        p == n
    }
}
fn flatten(v: &Value, h: &str, n: usize, out: &mut Vec<Value>) {
    if n > 0 && v.head() == Some(h) {
        for x in v.args() {
            flatten(x, h, n.saturating_sub(1), out);
        }
    } else {
        out.push(v.clone());
    }
}
fn sort_key(s: &Session, v: &Value) -> (u8, String) {
    if let Ok(n) = v.integer() {
        return (0, format!("{:020}", (n as i128) - (i64::MIN as i128)));
    }
    (if v.name().is_some() { 1 } else { 2 }, s.full_form(v))
}
fn canonical_cmp(s: &Session, a: &Value, b: &Value) -> std::cmp::Ordering {
    if let (Value::Expr(a), Value::Expr(b)) = (a, b) {
        if matches!(a.node(), Node::Number(_)) && matches!(b.node(), Node::Number(_)) {
            if let Ok(r) = s
                .context
                .relational(bela_core::Compound::StrictLessThan, a, b)
            {
                match r.node() {
                    Node::Special(bela_core::Special::True) => return std::cmp::Ordering::Less,
                    Node::Special(bela_core::Special::False) => {
                        return if a == b {
                            std::cmp::Ordering::Equal
                        } else {
                            std::cmp::Ordering::Greater
                        };
                    }
                    _ => {}
                }
            }
        }
    }
    sort_key(s, a).cmp(&sort_key(s, b))
}

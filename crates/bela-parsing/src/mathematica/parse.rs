//! Tokens to SymPy's "full form list": enclosures by a stack, then each
//! precedence level of `_mathematica_op_precedence` applied from the
//! tightest binding, as `_parse_after_braces`.
use super::tokens::{close_index, is_open, number_len, open_at};
use super::{Fail, Group, IdentifierVersion, Kind, OPS, Op, Special, Tok};

fn s(v: &str) -> Tok {
    Tok::S(v.into())
}
fn l(v: Vec<Tok>) -> Tok {
    Tok::L(v)
}

/// `_is_op`: not a list, not a literal and not a (signed) number.
pub fn is_op(t: &Tok) -> bool {
    is_op_version(t, IdentifierVersion::default())
}

pub fn is_op_version(t: &Tok, version: IdentifierVersion) -> bool {
    match t {
        Tok::L(_) => false,
        Tok::S(v) => {
            let c: Vec<char> = v.chars().collect();
            if version.prefix_len(&c) > 0 {
                return false;
            }
            let body = if c.first() == Some(&'-') {
                &c[1..]
            } else {
                &c[..]
            };
            number_len(body) == 0
        }
    }
}

// Operator recognition accepts the union of supported identifier sets.
// Lexing and leaf conversion enforce the explicitly selected version;
// recognizing a newer letter here must not turn a valid token into an op.
fn is_operator(t: &Tok) -> bool {
    is_op_version(t, IdentifierVersion::Unicode17)
}

fn is_symbol(t: &Tok) -> bool {
    matches!(t, Tok::S(name) if IdentifierVersion::Unicode17.is_literal(name))
}

fn valid_star1(t: &Tok) -> bool {
    t.is(")") || t.is("}") || !is_operator(t)
}
fn valid_star2(t: &Tok) -> bool {
    t.is("(") || t.is("{") || !is_operator(t)
}

/// `_get_neg`.
pub fn neg(x: Tok) -> Tok {
    if let Tok::S(v) = &x {
        let c: Vec<char> = v.chars().collect();
        if number_len(&c) > 0 {
            return Tok::S(format!("-{v}"));
        }
    }
    l(vec![s("Times"), s("-1"), x])
}
/// `_get_inv`.
pub fn inv(x: Tok) -> Tok {
    l(vec![s("Power"), x, s("-1")])
}

/// A prime differentiates a function head; consecutive primes raise its order.
fn derivative(x: Tok) -> Tok {
    if let Tok::L(v) = &x
        && let [Tok::L(spec), fname] = v.as_slice()
        && let [head, Tok::S(n)] = spec.as_slice()
        && head.is("Derivative")
        && let Ok(n) = n.parse::<bela_core::Integer>()
    {
        return l(vec![
            l(vec![
                s("Derivative"),
                s(&n.add(&bela_core::Integer::from(1)).to_string()),
            ]),
            fname.clone(),
        ]);
    }
    l(vec![l(vec![s("Derivative"), s("1")]), x])
}

/// `_check_op_compatible` (a list operand is unhashable in SymPy's sets).
fn op_compatible(op1: &Tok, op2: &str) -> Result<bool, Fail> {
    let Tok::S(a) = op1 else {
        return Err(Fail::Type("unhashable type: 'list'".into()));
    };
    if a == op2 {
        return Ok(true);
    }
    let muldiv = ["*", "/"];
    let addsub = ["+", "-"];
    Ok((muldiv.contains(&a.as_str()) && muldiv.contains(&op2))
        || (addsub.contains(&a.as_str()) && addsub.contains(&op2)))
}

/// Python's `x[0]`/`x[-1]` on a token: a string's first/last character.
fn index(t: &Tok, last: bool) -> Result<Tok, Fail> {
    let out = match t {
        Tok::S(v) => {
            let c = if last {
                v.chars().last()
            } else {
                v.chars().next()
            };
            c.map(|c| Tok::S(c.to_string()))
        }
        Tok::L(v) => {
            if last {
                v.last().cloned()
            } else {
                v.first().cloned()
            }
        }
    };
    out.ok_or_else(|| {
        Fail::Index(match t {
            Tok::S(_) => "string index out of range".into(),
            Tok::L(_) => "list index out of range".into(),
        })
    })
}
fn tok_len(t: &Tok) -> usize {
    match t {
        Tok::S(v) => v.chars().count(),
        Tok::L(v) => v.len(),
    }
}
/// `*x`: a list's items, a string's characters.
fn splat(t: Tok) -> Vec<Tok> {
    match t {
        Tok::L(v) => v,
        Tok::S(v) => v.chars().map(|c| Tok::S(c.to_string())).collect(),
    }
}

/// A callable operator applied to its collected operands.
fn call(special: Special, mut args: Vec<Tok>) -> Result<Tok, Fail> {
    let arity = |n: usize| -> Result<(), Fail> {
        if args.len() == n {
            Ok(())
        } else {
            Err(Fail::Type(format!(
                "<lambda>() takes {n} positional argument{} but {} were given",
                if n == 1 { "" } else { "s" },
                args.len()
            )))
        }
    };
    match special {
        Special::CompoundNull => {
            arity(1)?;
            let x = args.remove(0);
            if let Tok::L(v) = &x {
                if v.first().is_some_and(|h| h.is("CompoundExpression")) {
                    let mut v = v.clone();
                    v.push(s("Null"));
                    return Ok(l(v));
                }
            }
            Ok(l(vec![s("CompoundExpression"), x, s("Null")]))
        }
        Special::Derivative => {
            arity(1)?;
            Ok(derivative(args.remove(0)))
        }
        Special::PrefixApply => {
            arity(2)?;
            Ok(l(args))
        }
        Special::PostfixApply => {
            arity(2)?;
            args.reverse();
            Ok(l(args))
        }
        Special::Neg => {
            arity(1)?;
            Ok(neg(args.remove(0)))
        }
        Special::UnaryPlus => {
            arity(1)?;
            Ok(l(vec![s("Plus"), args.remove(0)]))
        }
        Special::MessageName => {
            let mut values = vec![s("MessageName")];
            for (i, arg) in args.into_iter().enumerate() {
                values.push(if i > 0 && matches!(arg, Tok::S(_)) {
                    l(vec![s("_Str"), arg])
                } else {
                    arg
                });
            }
            Ok(l(values))
        }
        Special::ApplyLevel1 => {
            arity(2)?;
            let mut v = vec![s("Apply")];
            v.extend(args);
            v.push(l(vec![s("List"), s("1")]));
            Ok(l(v))
        }
        Special::Call => {
            arity(2)?;
            let y = args.pop().unwrap();
            let mut v = args;
            v.extend(splat(y));
            Ok(l(v))
        }
        Special::Part => {
            arity(2)?;
            let y = args.pop().unwrap();
            let mut v = vec![s("Part")];
            v.extend(args);
            v.extend(splat(y));
            Ok(l(v))
        }
        Special::List | Special::AngleBracket => {
            arity(1)?;
            let head = if matches!(special, Special::List) {
                "List"
            } else {
                "AngleBracket"
            };
            let mut v = vec![s(head)];
            v.extend(splat(args.remove(0)));
            Ok(l(v))
        }
        Special::Paren => {
            arity(1)?;
            index(&args[0], false)
        }
        Special::Blank(b) => {
            arity(1)?;
            Ok(l(vec![s("Pattern"), args.remove(0), l(vec![s(b)])]))
        }
        Special::OptionalBlank => {
            arity(1)?;
            let p = l(vec![s("Pattern"), args.remove(0), l(vec![s("Blank")])]);
            Ok(l(vec![s("Optional"), p]))
        }
        Special::PatternOrOptional => {
            arity(2)?;
            let head = if is_symbol(&args[0]) {
                "Pattern"
            } else {
                "Optional"
            };
            let mut values = vec![s(head)];
            values.extend(args);
            Ok(l(values))
        }
    }
}

fn missing_default(token: &str) -> Result<Tok, Fail> {
    match token {
        "#" => Ok(l(vec![s("Slot"), s("1")])),
        "##" => Ok(l(vec![s("SlotSequence"), s("1")])),
        "_" => Ok(l(vec![s("Blank")])),
        "__" => Ok(l(vec![s("BlankSequence")])),
        "___" => Ok(l(vec![s("BlankNullSequence")])),
        "_." => Ok(l(vec![s("Optional"), l(vec![s("Blank")])])),
        _ => Err(Fail::Key(format!("'{token}'"))),
    }
}

/// `_util_remove_newlines`.
fn remove_newlines(lines: &mut Vec<Tok>, tokens: &mut Vec<Tok>, inside: bool) -> Result<(), Fail> {
    let mut pointer = 0;
    while pointer < tokens.len() {
        if tokens[pointer].is("\n") {
            if inside || pointer == 0 {
                tokens.remove(pointer);
                continue;
            }
            let prev = if pointer > 1 {
                let mut head = tokens[..pointer].to_vec();
                match parse_after_braces(&mut head, inside) {
                    Ok(p) => p,
                    Err(Fail::Syntax(_)) => {
                        tokens.remove(pointer);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            } else {
                tokens[0].clone()
            };
            match &prev {
                Tok::L(v) if v.first().is_some_and(|h| h.is("CompoundExpression")) => {
                    lines.extend(v[1..].iter().cloned());
                }
                _ => lines.push(prev),
            }
            tokens.drain(..pointer);
            pointer = 0;
            continue;
        }
        pointer += 1;
    }
    Ok(())
}

/// `_util_add_missing_asterisks`.
fn add_missing_asterisks(tokens: &mut Vec<Tok>) -> Result<(), Fail> {
    let mut pointer = 0;
    while pointer < tokens.len() {
        if pointer > 0 && valid_star1(&tokens[pointer - 1]) && valid_star2(&tokens[pointer]) {
            if tokens[pointer].is("(") {
                tokens[pointer] = s("*");
                let next = tokens
                    .get(pointer + 1)
                    .ok_or_else(|| Fail::Index("list index out of range".into()))?;
                tokens[pointer + 1] = index(next, false)?;
            } else {
                tokens.insert(pointer, s("*"));
                pointer += 1;
            }
        }
        pointer += 1;
    }
    Ok(())
}

/// Positional operators consume a completed left operand, not the raw
/// enclosure argument list or the tail of a still-pending application.
fn complete_left_operand(tokens: &mut Vec<Tok>, mut pointer: usize) -> Result<usize, Fail> {
    let before = pointer;
    while pointer > 0 {
        if tokens[pointer - 1].is("'") {
            let mut start = pointer - 1;
            while start > 0 && tokens[start - 1].is("'") {
                start -= 1;
            }
            let removed = complete_left_operand(tokens, start)?;
            if removed > 0 {
                pointer -= removed;
                continue;
            }
            if start == 0 || is_operator(&tokens[start - 1]) {
                break;
            }
            let tighter = OPS
                .iter()
                .rev()
                .take_while(|(_, _, ops)| !ops.iter().any(|(name, _)| *name == "'"))
                .any(|(kind, _, ops)| {
                    (matches!(kind, Kind::Infix)
                        || (*kind == Kind::Prefix && ops.iter().any(|(name, _)| *name == "--")))
                        && ops.iter().any(|(name, _)| {
                            !matches!(*name, "[" | "[[") && start > 1 && tokens[start - 2].is(name)
                        })
                });
            if tighter {
                break;
            }
            let mut head = tokens[start - 1].clone();
            for _ in start..pointer {
                head = derivative(head);
            }
            tokens.splice(start - 1..pointer, [head]);
            pointer = start;
        } else if pointer > 1 && (tokens[pointer - 2].is("[") || tokens[pointer - 2].is("[[")) {
            let removed = complete_left_operand(tokens, pointer - 2)?;
            if removed > 0 {
                pointer -= removed;
                continue;
            }
            if pointer < 3 || is_operator(&tokens[pointer - 3]) {
                break;
            }
            let build = if tokens[pointer - 2].is("[") {
                Special::Call
            } else {
                Special::Part
            };
            let node = call(
                build,
                vec![tokens[pointer - 3].clone(), tokens[pointer - 1].clone()],
            )?;
            tokens.splice(pointer - 3..pointer, [node]);
            pointer -= 2;
        } else if pointer > 1 {
            let build = if tokens[pointer - 2].is("(") {
                Special::Paren
            } else if tokens[pointer - 2].is("{") {
                Special::List
            } else if tokens[pointer - 2].is("\u{2329}") {
                Special::AngleBracket
            } else {
                break;
            };
            let node = call(build, vec![tokens[pointer - 1].clone()])?;
            tokens.splice(pointer - 2..pointer, [node]);
            pointer -= 1;
        } else {
            break;
        }
    }
    Ok(before - pointer)
}

/// Whether the preceding primary/postfix chain can supply a left operand.
/// Prefix decrement must not steal a postfix decrement from a pending base.
fn can_end_operand(tokens: &[Tok], mut pointer: usize) -> bool {
    while pointer > 0 {
        pointer -= 1;
        let token = &tokens[pointer];
        if !is_operator(token)
            || matches!(token, Tok::S(name) if matches!(name.as_str(), "#" | "##" | "_" | "__" | "___" | "_."))
        {
            return true;
        }
        if !OPS.iter().any(|(kind, _, ops)| {
            *kind == Kind::Postfix && ops.iter().any(|(name, _)| token.is(name))
        }) {
            return false;
        }
    }
    false
}

/// One precedence sweep. Returning progress rather than recursively restarting
/// keeps newline statements owned by the outer parsing frame.
fn apply_operator_levels(tokens: &mut Vec<Tok>) -> Result<bool, Fail> {
    // New prefix decrement must bind as soon as its operand is completed,
    // before a lower-precedence operator can capture that operand. Existing
    // syntax without prefix decrement retains the original batched sweep.
    let prefix_decrement_pending = tokens
        .iter()
        .enumerate()
        .any(|(i, token)| token.is("--") && !can_end_operand(tokens, i));
    let mut changed = false;
    for (kind, group, ops) in OPS.iter().rev() {
        if ops.iter().any(|(k, _)| *k == "*") {
            add_missing_asterisks(tokens)?;
        }
        let mut pointer = 0;
        while pointer < tokens.len() {
            let Tok::S(token) = &tokens[pointer] else {
                pointer += 1;
                continue;
            };
            let token = token.clone();
            let Some((_, op)) = ops.iter().find(|(k, _)| *k == token) else {
                pointer += 1;
                continue;
            };
            if matches!(kind, Kind::Infix | Kind::Postfix) {
                let removed = complete_left_operand(tokens, pointer)?;
                pointer -= removed;
                changed |= removed > 0;
            }
            let size = tokens.len();
            // A derivative's head may still await prefix decrement. Its raw
            // argument group is not yet a complete left operand for a suffix.
            if prefix_decrement_pending
                && matches!(kind, Kind::Infix | Kind::Postfix)
                && pointer > 1
                && (tokens[pointer - 2].is("[") || tokens[pointer - 2].is("[["))
            {
                pointer += 1;
                continue;
            }
            if token == "--" && *kind == Kind::Prefix && can_end_operand(tokens, pointer) {
                pointer += 1;
                continue;
            }
            if (token == "+" || token == "-")
                && *kind == Kind::Prefix
                && pointer > 0
                && !is_operator(&tokens[pointer - 1])
            {
                pointer += 1;
                continue;
            }
            // A unary plus heads a real Plus node except when it heads a
            // term in an addition chain. A subtraction keeps the inner Plus.
            if token == "+"
                && *kind == Kind::Prefix
                && ((pointer > 1
                    && tokens[pointer - 1].is("+")
                    && !is_operator(&tokens[pointer - 2]))
                    || (pointer == 0 && size > 2 && (tokens[2].is("+") || tokens[2].is("-"))))
            {
                tokens.remove(pointer);
                changed = true;
                continue;
            }
            // Typed blanks may be anonymous. A completed compound operand
            // on the left multiplies the blank; only a symbol names it.
            if *kind == Kind::Infix && matches!(token.as_str(), "_" | "__" | "___") {
                if pointer + 1 == size || is_operator(&tokens[pointer + 1]) {
                    pointer += 1;
                    continue;
                }
                let Op::Head(head) = op else { unreachable!() };
                let blank = l(vec![s(head), tokens.remove(pointer + 1)]);
                if pointer > 0 && is_symbol(&tokens[pointer - 1]) {
                    let name = tokens.remove(pointer - 1);
                    pointer -= 1;
                    tokens[pointer] = l(vec![s("Pattern"), name, blank]);
                } else {
                    tokens[pointer] = blank;
                }
                changed = true;
                pointer += 1;
                continue;
            }
            if *kind == Kind::Infix
                && (pointer == 0
                    || pointer == size - 1
                    || is_operator(&tokens[pointer - 1])
                    || is_operator(&tokens[pointer + 1]))
            {
                pointer += 1;
                continue;
            }
            // A right chain must be complete before any link is reduced;
            // otherwise a pending prefix on a later operand would turn the
            // first completed link into the next assignment's left operand.
            if *kind == Kind::Infix && *group == Group::Right {
                let mut next = pointer + 2;
                let mut pending = false;
                while let Some(Tok::S(alias)) = tokens.get(next) {
                    if !ops.iter().any(|(key, _)| *key == alias.as_str()) {
                        break;
                    }
                    if tokens.get(next + 1).is_none_or(is_operator) {
                        pending = true;
                        break;
                    }
                    next += 2;
                }
                if pending {
                    pointer += 1;
                    continue;
                }
            }
            // Prefix/postfix operators must wait for their operand. In
            // particular a leading ! is Not, not a factorial with a missing
            // left argument. Nested operators may need a later parsing pass.
            if !matches!(token.as_str(), "#" | "##" | "_" | "__" | "___" | "_.")
                && ((*kind == Kind::Postfix && (pointer == 0 || is_operator(&tokens[pointer - 1])))
                    || (*kind == Kind::Prefix
                        && (pointer + 1 == size || is_operator(&tokens[pointer + 1]))))
            {
                pointer += 1;
                continue;
            }
            changed = true;
            let mut node: Vec<Tok> = match op {
                Op::Head(h) => vec![s(h)],
                Op::Fn(_) => vec![],
            };
            let first_index = node.len();
            let mut replaced = None;
            match kind {
                Kind::Infix => {
                    let arg1 = tokens.remove(pointer - 1);
                    pointer -= 1;
                    let mut arg2 = tokens.remove(pointer + 1);
                    if token == "/" {
                        arg2 = inv(arg2);
                    } else if token == "-" {
                        arg2 = neg(arg2);
                    }
                    node.push(arg1);
                    match group {
                        Group::Flat => {
                            while pointer + 2 < tokens.len()
                                && op_compatible(&tokens[pointer + 1], &token)?
                            {
                                node.push(arg2);
                                let other = tokens.remove(pointer + 1);
                                arg2 = tokens.remove(pointer + 1);
                                if other.is("/") {
                                    arg2 = inv(arg2);
                                } else if other.is("-") {
                                    arg2 = neg(arg2);
                                }
                            }
                            node.push(arg2);
                        }
                        Group::Right => {
                            let mut chain = vec![];
                            while pointer + 2 < tokens.len() {
                                let Tok::S(alias) = &tokens[pointer + 1] else {
                                    break;
                                };
                                let Some((_, link)) =
                                    ops.iter().find(|(key, _)| *key == alias.as_str())
                                else {
                                    break;
                                };
                                chain.push((*link, arg2));
                                tokens.remove(pointer + 1);
                                arg2 = tokens.remove(pointer + 1);
                            }
                            // Keep each link's head, including callable heads:
                            // mixed a op b next c is op[a, next[b, c]].
                            for (link, left) in chain.into_iter().rev() {
                                arg2 = match link {
                                    Op::Head(head) => l(vec![s(head), left, arg2]),
                                    Op::Fn(function) => call(function, vec![left, arg2])?,
                                };
                            }
                            node.push(arg2);
                        }
                        Group::Left => {
                            while pointer + 1 < tokens.len() && tokens[pointer + 1].is(&token) {
                                let prev = node[first_index].clone();
                                node[first_index] = match op {
                                    Op::Head(h) => l(vec![s(h), prev, arg2]),
                                    Op::Fn(f) => call(*f, vec![prev, arg2])?,
                                };
                                tokens.remove(pointer + 1);
                                arg2 = tokens.remove(pointer + 1);
                            }
                            node.push(arg2);
                        }
                        Group::None => node.push(arg2),
                    }
                }
                Kind::Prefix => {
                    let numeric = matches!(token.as_str(), "#" | "##")
                        && tokens.get(pointer + 1).is_some_and(|t| {
                            if let Tok::S(v) = t {
                                let chars: Vec<char> = v.chars().collect();
                                !chars.is_empty() && number_len(&chars) == chars.len()
                            } else {
                                false
                            }
                        });
                    if pointer == size - 1
                        || is_operator(&tokens[pointer + 1])
                        || (token == "##" && !numeric)
                    {
                        replaced = Some(missing_default(&token)?);
                    } else {
                        let arg = tokens.remove(pointer + 1);
                        node.push(if token == "#" && !numeric {
                            l(vec![s("_Str"), arg])
                        } else {
                            arg
                        });
                    }
                }
                Kind::Postfix => {
                    if pointer == 0
                        || is_operator(&tokens[pointer - 1])
                        || (matches!(token.as_str(), "_" | "__" | "___" | "_.")
                            && !is_symbol(&tokens[pointer - 1]))
                    {
                        replaced = Some(missing_default(&token)?);
                    } else {
                        node.push(tokens.remove(pointer - 1));
                        pointer -= 1;
                    }
                }
            }
            tokens[pointer] = match (replaced, op) {
                (Some(r), _) => r,
                (None, Op::Head(_)) => l(node),
                (None, Op::Fn(f)) => call(*f, node)?,
            };
            if prefix_decrement_pending {
                return Ok(true);
            }
            pointer += 1;
        }
    }
    Ok(changed)
}

/// `_parse_after_braces`.
pub fn parse_after_braces(tokens: &mut Vec<Tok>, inside: bool) -> Result<Tok, Fail> {
    let mut lines = vec![];
    remove_newlines(&mut lines, tokens, inside)?;
    loop {
        let changed = apply_operator_levels(tokens)?;
        if tokens.len() <= 1 && (!lines.is_empty() || !tokens.is_empty()) {
            break;
        }
        if !changed {
            return Err(Fail::Syntax(
                "unable to create a single AST for the expression".into(),
            ));
        }
    }
    if !lines.is_empty() {
        let first = tokens
            .first()
            .ok_or_else(|| Fail::Index("list index out of range".into()))?;
        let mut rest = vec![first.clone()];
        if tok_len(first) > 0 && index(first, false)?.is("CompoundExpression") {
            rest = match first {
                Tok::L(v) => v[1..].to_vec(),
                Tok::S(v) => v.chars().skip(1).map(|c| Tok::S(c.to_string())).collect(),
            };
        }
        let mut out = vec![s("CompoundExpression")];
        out.extend(lines);
        out.extend(rest);
        return Ok(l(out));
    }
    Ok(tokens.remove(0))
}

fn top(stack: &mut [Tok]) -> Result<&mut Vec<Tok>, Fail> {
    match stack.last_mut() {
        Some(Tok::L(v)) => Ok(v),
        _ => Err(Fail::Type("'str' object has no attribute 'append'".into())),
    }
}

/// `_from_tokens_to_fullformlist`.
pub fn fullformlist(mut tokens: Vec<Tok>) -> Result<Tok, Fail> {
    let mut stack: Vec<Tok> = vec![l(vec![])];
    let mut open_seq: Vec<String> = vec![];
    let idx = || Fail::Index("list index out of range".into());
    let mut pointer = 0;
    while pointer < tokens.len() {
        let token = tokens[pointer].clone();
        let name = match &token {
            Tok::S(v) => Some(v.clone()),
            Tok::L(_) => None,
        };
        let name = name.as_deref();
        if name.is_some_and(is_open) {
            let name = name.unwrap().to_string();
            top(&mut stack)?.push(token);
            open_seq.push(name);
            stack.push(l(vec![]));
        } else if name == Some(",") {
            let n = stack.len();
            if tok_len(&stack[n - 1]) == 0 {
                let prev = stack.get(n.wrapping_sub(2)).ok_or_else(idx)?;
                let open = open_seq.last().ok_or_else(idx)?;
                if index(prev, true)?.is(open) {
                    return Err(Fail::Syntax(format!(
                        "{open} cannot be followed by comma ,"
                    )));
                }
            }
            let mut last = std::mem::take(top(&mut stack)?);
            let parsed = parse_after_braces(&mut last, false)?;
            *stack.last_mut().unwrap() = parsed;
            stack.push(l(vec![]));
        } else if let Some(ind) = name.and_then(close_index) {
            let open = open_seq.last().ok_or_else(idx)?.clone();
            if open_at(ind) != open {
                let unmatched = Fail::Syntax("unmatched enclosure".into());
                if name == Some("]]") && open == "[" {
                    let before = open_seq.len().checked_sub(2).map(|i| open_seq[i].clone());
                    match before.as_deref() {
                        Some("[") => tokens.insert(pointer + 1, s("]")),
                        Some("[[") => {
                            let next = tokens.get(pointer + 1).ok_or_else(idx)?.clone();
                            if next.is("]") {
                                tokens[pointer + 1] = s("]]");
                            } else if next.is("]]") {
                                tokens[pointer + 1] = s("]]");
                                tokens.insert(pointer + 2, s("]"));
                            } else {
                                return Err(unmatched);
                            }
                        }
                        None => return Err(idx()),
                        _ => {}
                    }
                } else {
                    return Err(unmatched);
                }
            }
            let n = stack.len();
            if tok_len(&stack[n - 1]) == 0 {
                let prev = stack.get(n.wrapping_sub(2)).ok_or_else(idx)?;
                if index(prev, true)?.is("(") {
                    return Err(Fail::Syntax("( ) not valid syntax".into()));
                }
            }
            let mut last = std::mem::take(top(&mut stack)?);
            let parsed = parse_after_braces(&mut last, true)?;
            *stack.last_mut().unwrap() = parsed;
            let mut element = vec![];
            while !index(stack.last().ok_or_else(idx)?, true)?.is(&open) {
                element.push(stack.pop().unwrap());
            }
            element.reverse();
            if open == "(" && element.len() != 1 {
                return Err(Fail::Syntax(format!(
                    "( must be followed by one expression, {} detected",
                    element.len()
                )));
            }
            top(&mut stack)?.push(l(element));
            open_seq.pop();
        } else {
            top(&mut stack)?.push(token);
        }
        pointer += 1;
    }
    if stack.len() != 1 {
        return Err(Fail::Runtime("Stack should have only one element".into()));
    }
    let mut last = match stack.pop().unwrap() {
        Tok::L(v) => v,
        other => vec![other],
    };
    parse_after_braces(&mut last, false)
}

#[cfg(test)]
#[path = "parse/predecrement_tests.rs"]
mod predecrement_tests;

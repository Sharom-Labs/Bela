//! strings object-protocol tests.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::tests::*;

#[test]
fn builtin_string_format_returns_native_text_and_uses_shared_binding() {
    let c = Context::new();
    let text = Value::Str("a🙂\u{301}\0".into());
    assert!(
        matches!(method(&c, &text, "__format__", &[Value::Str(".2s".into())], &[]).unwrap(), Value::Str(s) if s == "a🙂")
    );
    assert!(
        matches!(method(&c, &text, "__format__", &[Value::Str(".4s".into())], &[]).unwrap(), Value::Str(s) if s == "a🙂\u{301}\0")
    );
    assert!(matches!(
        method(&c, &text, "__format__", &[Value::None], &[]),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(&c, &text, "__format__", &[], &[]),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(
            &c,
            &text,
            "__format__",
            &[Value::Str("s".into())],
            &[("bad".into(), Value::Int(1))]
        ),
        Err(Error::Type(_))
    ));
}

#[test]
fn native_string_slots_index_unicode_scalars_and_preserve_nul() {
    let c = Context::new();
    let text = Value::Str("a🙂\u{301}\0b".into());
    assert!(matches!(
        method(&c, &text, "__len__", &[], &[]).unwrap(),
        Value::Int(5)
    ));
    assert!(
        matches!(method(&c, &text, "__getitem__", &[Value::Int(1)], &[]).unwrap(), Value::Str(s) if s == "🙂")
    );
    assert!(
        matches!(method(&c, &text, "__getitem__", &[Value::Int(-2)], &[]).unwrap(), Value::Str(s) if s == "\0")
    );
    let reverse = Value::Slice(Box::new([Value::None, Value::None, Value::Int(-1)]));
    assert!(
        matches!(method(&c, &text, "__getitem__", &[reverse], &[]).unwrap(), Value::Str(s) if s == "b\0\u{301}🙂a")
    );
    assert!(matches!(
        method(&c, &text, "__contains__", &[Value::Str("\0b".into())], &[]).unwrap(),
        Value::Bool(true)
    ));
    let huge = Value::integer(num_bigint::BigInt::from(10).pow(100));
    assert_eq!(
        method(&c, &text, "__getitem__", &[huge], &[]).unwrap_err(),
        Error::Index("cannot fit 'int' into an index-sized integer".into())
    );
}

#[test]
fn native_string_comparison_is_direct_and_does_not_sympify_operands() {
    let c = Context::new();
    let text = Value::Str("é".into());
    assert!(matches!(
        method(&c, &text, "__gt__", &[Value::Str("e\u{301}".into())], &[]).unwrap(),
        Value::Bool(true)
    ));
    for name in ["__eq__", "__ne__", "__lt__", "__le__", "__gt__", "__ge__"] {
        assert!(matches!(
            method(&c, &text, name, &[Value::Expr(c.symbol("é"))], &[]).unwrap(),
            Value::NotImplemented
        ));
    }
    assert!(
        matches!(method(&c, &text, "__add__", &[Value::Str("🙂".into())], &[]).unwrap(), Value::Str(s) if s == "é🙂")
    );
    assert!(matches!(
        method(&c, &text, "__contains__", &[Value::Int(1)], &[]),
        Err(Error::Type(_))
    ));
    assert!(matches!(
        method(&c, &text, "__add__", &[Value::Int(1)], &[]),
        Err(Error::Type(_))
    ));
}

#[test]
fn string_repr_and_keyerror_use_the_same_unicode_kernel() {
    let c = Context::new();
    let text = Value::Str("\u{200d}\u{e000}\u{10ffff}".into());
    assert!(
        matches!(method(&c, &text, "__str__", &[], &[]).unwrap(), Value::Str(s) if s == "\u{200d}\u{e000}\u{10ffff}")
    );
    assert!(
        matches!(method(&c, &text, "__repr__", &[], &[]).unwrap(), Value::Str(s) if s == "'\\u200d\\ue000\\U0010ffff'")
    );
    assert_eq!(
        indexing::repr(&text).unwrap(),
        "'\\u200d\\ue000\\U0010ffff'"
    );
    assert!(matches!(
        method(&c, &text, "__repr__", &[Value::Int(1)], &[]),
        Err(Error::Type(_))
    ));
}

#[test]
fn string_search_returns_scalar_offsets_and_nonoverlapping_counts() {
    let c = Context::new();
    let text = Value::Str("a🙂\u{301}\0b🙂".into());
    for (name, needle, expected) in [
        ("find", "🙂", 1),
        ("rfind", "🙂", 5),
        ("index", "\u{301}", 2),
        ("rindex", "\0", 3),
        ("count", "🙂", 2),
        ("count", "", 7),
    ] {
        assert!(
            matches!(method(&c, &text, name, &[Value::Str(needle.into())], &[]).unwrap(), Value::Int(n) if n == expected)
        );
    }
    assert!(matches!(
        method(
            &c,
            &Value::Str("aaaaa".into()),
            "count",
            &[Value::Str("aa".into())],
            &[]
        )
        .unwrap(),
        Value::Int(2)
    ));
    assert_eq!(
        method(&c, &text, "index", &[Value::Str("missing".into())], &[]).unwrap_err(),
        Error::InvalidArgument("substring not found".into())
    );
}

#[test]
fn string_search_empty_bounds_and_prefix_tuple_short_circuit_are_distinct() {
    let c = Context::new();
    let text = Value::Str("abc".into());
    for (name, expected) in [("find", -1), ("rfind", -1), ("count", 0)] {
        assert!(
            matches!(method(&c, &text, name, &[Value::Str("".into()), Value::Int(4)], &[]).unwrap(), Value::Int(n) if n == expected)
        );
    }
    let prefixes = Value::Tuple(vec![Value::Str("a".into()), Value::Int(1)]);
    assert!(matches!(
        method(&c, &text, "startswith", &[prefixes], &[]).unwrap(),
        Value::Bool(true)
    ));
    let prefixes = Value::Tuple(vec![Value::Str("z".into()), Value::Int(1)]);
    assert_eq!(
        method(&c, &text, "startswith", &[prefixes], &[]).unwrap_err(),
        Error::Type("tuple for startswith must only contain str, not int".into())
    );
    let bad = [Value::None, Value::Str("bad".into())];
    assert_eq!(
        method(&c, &text, "find", &bad, &[]).unwrap_err(),
        Error::Type("find() argument 1 must be str, not None".into())
    );
    assert_eq!(
        method(&c, &text, "startswith", &bad, &[]).unwrap_err(),
        Error::Type("slice indices must be integers or None or have an __index__ method".into())
    );
}

#[test]
fn string_partition_results_are_primitive_and_choose_first_or_last_match() {
    let c = Context::new();
    let text = Value::Str("a🙂b🙂".into());
    for (name, expected) in [
        ("partition", ["a", "🙂", "b🙂"]),
        ("rpartition", ["a🙂b", "🙂", ""]),
    ] {
        let Value::Tuple(parts) = method(&c, &text, name, &[Value::Str("🙂".into())], &[]).unwrap()
        else {
            panic!("primitive tuple required")
        };
        assert_eq!(parts.len(), 3);
        assert!(
            parts
                .iter()
                .zip(expected)
                .all(|(p, s)| matches!(p, Value::Str(value) if value == s))
        );
    }
    assert_eq!(
        method(&c, &text, "partition", &[Value::Str("".into())], &[]).unwrap_err(),
        Error::InvalidArgument("empty separator".into())
    );
}

#[test]
fn string_affix_removal_is_literal_without_normalization_or_repetition() {
    let c = Context::new();
    for (text, name, part, expected) in [
        ("é", "removeprefix", "e\u{301}", "é"),
        ("aaaa", "removeprefix", "aa", "aa"),
        ("a\0🙂", "removesuffix", "\0🙂", "a"),
        ("🙂", "removesuffix", "", "🙂"),
    ] {
        assert!(
            matches!(method(&c, &Value::Str(text.into()), name, &[Value::Str(part.into())], &[]).unwrap(), Value::Str(value) if value == expected)
        );
    }
    assert_eq!(
        method(
            &c,
            &Value::Str("".into()),
            "removeprefix",
            &[Value::None],
            &[]
        )
        .unwrap_err(),
        Error::Type("removeprefix() argument must be str, not None".into())
    );
    assert_eq!(
        method(&c, &Value::Str("".into()), "partition", &[Value::None], &[]).unwrap_err(),
        Error::Type("must be str, not NoneType".into())
    );
}

#[test]
fn string_trim_uses_python_whitespace_and_literal_character_sets() {
    let c = Context::new();
    for (text, name, args, expected) in [
        (
            "\u{1c}\u{3000}a\u{200b}\u{85}",
            "strip",
            vec![],
            "a\u{200b}",
        ),
        ("  a  ", "lstrip", vec![], "a  "),
        ("  a  ", "rstrip", vec![], "  a"),
        ("abab🙂aba", "strip", vec![Value::Str("ab".into())], "🙂"),
        (" a ", "strip", vec![Value::Str("".into())], " a "),
    ] {
        assert!(
            matches!(method(&c, &Value::Str(text.into()), name, &args, &[]).unwrap(), Value::Str(result) if result == expected)
        );
    }
}

#[test]
fn string_split_keeps_directional_remainders_and_primitive_list_cells() {
    let c = Context::new();
    for (text, name, sep, count, expected) in [
        ("  a  b  ", "split", Value::None, 0, vec!["a  b  "]),
        ("  a  b  ", "rsplit", Value::None, 0, vec!["  a  b"]),
        ("  a  b  ", "split", Value::None, 1, vec!["a", "b  "]),
        ("  a  b  ", "rsplit", Value::None, 1, vec!["  a", "b"]),
        (
            "a\0b\0",
            "split",
            Value::Str("\0".into()),
            -1,
            vec!["a", "b", ""],
        ),
        (
            "aaaaa",
            "rsplit",
            Value::Str("aa".into()),
            1,
            vec!["aaa", ""],
        ),
        (" \u{1f}\u{85}", "split", Value::None, 0, vec![]),
    ] {
        let Value::List(parts) = method(
            &c,
            &Value::Str(text.into()),
            name,
            &[sep, Value::Int(count)],
            &[],
        )
        .unwrap() else {
            panic!("primitive list required")
        };
        assert_eq!(parts.len(), expected.len());
        assert!(
            parts
                .iter()
                .zip(expected)
                .all(|(v, expected)| matches!(v, Value::Str(s) if s == expected))
        );
    }
}

#[test]
fn string_split_checks_limit_before_separator_and_rejects_duplicate_binding() {
    let c = Context::new();
    let text = Value::Str("abc".into());
    assert_eq!(
        method(
            &c,
            &text,
            "split",
            &[Value::Int(1), Value::Str("bad".into())],
            &[]
        )
        .unwrap_err(),
        Error::Type("'str' object cannot be interpreted as an integer".into())
    );
    assert_eq!(
        method(
            &c,
            &text,
            "split",
            &[Value::Str("".into()), Value::Int(0)],
            &[]
        )
        .unwrap_err(),
        Error::InvalidArgument("empty separator".into())
    );
    assert_eq!(
        method(
            &c,
            &text,
            "rsplit",
            &[Value::None],
            &[("sep".into(), Value::None)]
        )
        .unwrap_err(),
        Error::Type("argument for rsplit() given by name ('sep') and position (1)".into())
    );
}

#[test]
fn string_join_preserves_scalar_iteration_and_owned_nul_payloads() {
    let c = Context::new();
    let separator = Value::Str("|\0".into());
    let source = Value::Tuple(vec![
        Value::Str("a\0b".into()),
        Value::Str("🙂".into()),
        Value::Str("".into()),
    ]);
    assert!(
        matches!(method(&c, &separator, "join", &[source], &[]).unwrap(), Value::Str(s) if s == "a\0b|\0🙂|\0")
    );
    let source = Value::Str("e\u{301}🙂".into());
    assert!(
        matches!(method(&c, &Value::Str("|".into()), "join", &[source], &[]).unwrap(), Value::Str(s) if s == "e|\u{301}|🙂")
    );
}

#[test]
fn string_join_exhausts_shared_cursor_on_element_failure_but_not_binding_failure() {
    let c = Context::new();
    let source = Value::List(vec![
        Value::Str("a".into()),
        Value::Int(1),
        Value::Str("b".into()),
    ]);
    let iterator = iter_value(&c, &source).unwrap();
    let alias = iterator.clone();
    let separator = Value::Str(" ".into());
    assert!(
        method(
            &c,
            &separator,
            "join",
            &[iterator.clone(), Value::None],
            &[]
        )
        .is_err()
    );
    assert!(
        method(
            &c,
            &separator,
            "join",
            &[],
            &[("iterable".into(), iterator.clone())]
        )
        .is_err()
    );
    assert!(matches!(next_value(&c, &alias).unwrap(), Some(Value::Str(s)) if s == "a"));
    assert_eq!(
        method(&c, &separator, "join", &[iterator], &[]).unwrap_err(),
        Error::Type("sequence item 0: expected str instance, int found".into())
    );
    assert!(next_value(&c, &alias).unwrap().is_none());
    assert!(
        matches!(method(&c, &separator, "join", &[alias], &[]).unwrap(), Value::Str(s) if s.is_empty())
    );
}

#[test]
fn failed_join_releases_collected_cells_after_unlocking_exhausted_builtin_cursor() {
    use std::sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    };
    #[derive(Debug)]
    struct Observer {
        iterator: Weak<IteratorValue>,
        drops: Arc<AtomicUsize>,
    }
    impl NativeCallable for Observer {
        fn invoke(&self, _: &Context, _: &[Value], _: &[(String, Value)]) -> Result<Value> {
            Ok(Value::None)
        }
    }
    impl Drop for Observer {
        fn drop(&mut self) {
            let iterator = self.iterator.upgrade().unwrap();
            let state = iterator
                .state
                .try_lock()
                .expect("join destructor may reenter exhausted cursor");
            assert!(state.done && matches!(state.source, Value::None));
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }
    let c = Context::new();
    let value = Value::iterator(Value::None, "list_iterator", c.zero(), None);
    let Value::Iterator(iterator) = &value else {
        unreachable!()
    };
    let drops = Arc::new(AtomicUsize::new(0));
    let callback = Value::callable(
        &c,
        Observer {
            iterator: Arc::downgrade(iterator),
            drops: drops.clone(),
        },
    );
    iterator.lock().unwrap().source = Value::List(vec![callback]);
    assert!(
        method(
            &c,
            &Value::Str("".into()),
            "join",
            std::slice::from_ref(&value),
            &[]
        )
        .is_err()
    );
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert!(next_value(&c, &value).unwrap().is_none());
    assert_eq!(drops.load(Ordering::SeqCst), 1);
}

#[test]
fn string_replace_uses_nonoverlapping_matches_and_scalar_empty_boundaries() {
    let c = Context::new();
    for (text, old, new, count, expected) in [
        ("🙂\0", "", "|", -1, "|🙂|\0|"),
        ("🙂\0", "", "|", 1, "|🙂\0"),
        ("aaaaa", "aa", "X", -1, "XXa"),
        ("aaaaa", "aa", "X", 1, "Xaaa"),
        ("e\u{301}é", "é", "x", -1, "e\u{301}x"),
        ("abc", "", "x", 0, "abc"),
    ] {
        let args = [
            Value::Str(old.into()),
            Value::Str(new.into()),
            Value::Int(count),
        ];
        assert!(
            matches!(method(&c, &Value::Str(text.into()), "replace", &args, &[]).unwrap(), Value::Str(s) if s == expected)
        );
    }
}

#[test]
fn string_replace_keyword_count_and_positional_only_binding_are_distinct() {
    let c = Context::new();
    let text = Value::Str("aaa".into());
    assert!(
        matches!(method(&c, &text, "replace", &[Value::Str("a".into()), Value::Str("b".into())], &[("count".into(), Value::Int(1))]).unwrap(), Value::Str(s) if s == "baa")
    );
    assert_eq!(
        method(
            &c,
            &text,
            "replace",
            &[],
            &[
                ("old".into(), Value::Str("a".into())),
                ("new".into(), Value::Str("b".into()))
            ]
        )
        .unwrap_err(),
        Error::Type("replace() takes at least 2 positional arguments (0 given)".into())
    );
    assert_eq!(
        method(
            &c,
            &text,
            "replace",
            &[Value::None, Value::None],
            &[("bad".into(), Value::Int(1))]
        )
        .unwrap_err(),
        Error::Type("replace() got an unexpected keyword argument 'bad'".into())
    );
}

#[test]
fn string_replace_converts_count_even_for_empty_noop_and_checks_strings_first() {
    let c = Context::new();
    let text = Value::Str("".into());
    let huge = Value::integer(num_bigint::BigInt::from(1) << 200usize);
    assert_eq!(
        method(
            &c,
            &text,
            "replace",
            &[Value::Str("".into()), Value::Str("".into()), huge],
            &[]
        )
        .unwrap_err(),
        Error::Overflow("Python int too large to convert to C ssize_t".into())
    );
    assert_eq!(
        method(
            &c,
            &text,
            "replace",
            &[Value::Str("".into()), Value::None, Value::Str("bad".into())],
            &[]
        )
        .unwrap_err(),
        Error::Type("replace() argument 2 must be str, not None".into())
    );
}

#[test]
fn splitlines_preserves_python_boundaries_crlf_and_terminal_empty_rules() {
    let c = Context::new();
    for (text, keep, expected) in [
        (
            "a\r\nb\u{1f}c\u{1c}d\u{85}",
            false,
            vec!["a", "b\u{1f}c", "d"],
        ),
        ("a\r\n🙂\u{2028}", true, vec!["a\r\n", "🙂\u{2028}"]),
        ("\r\r\n", false, vec!["", ""]),
        ("", true, vec![]),
    ] {
        let Value::List(parts) = method(
            &c,
            &Value::Str(text.into()),
            "splitlines",
            &[Value::Bool(keep)],
            &[],
        )
        .unwrap() else {
            panic!("primitive list required")
        };
        assert_eq!(parts.len(), expected.len());
        assert!(
            parts
                .iter()
                .zip(expected)
                .all(|(v, expected)| matches!(v, Value::Str(s) if s == expected))
        );
    }
}

#[test]
fn string_classifiers_preserve_distinct_empty_ascii_space_and_printable_rules() {
    let c = Context::new();
    for (text, ascii, space, printable) in [
        ("", true, false, true),
        ("\0", true, false, false),
        ("\u{1c}", true, true, false),
        (" ", true, true, true),
        ("\u{a0}", false, true, false),
        ("\u{2000}\u{3000}", false, true, false),
        ("\u{301}", false, false, true),
        ("\u{200d}", false, false, false),
        ("漢字🙂", false, false, true),
        ("\u{e000}\u{10ffff}", false, false, false),
    ] {
        for (name, expected) in [
            ("isascii", ascii),
            ("isspace", space),
            ("isprintable", printable),
        ] {
            assert!(
                matches!(method(&c, &Value::Str(text.into()), name, &[], &[]).unwrap(), Value::Bool(b) if b == expected)
            );
        }
    }
}

#[test]
fn string_classifiers_share_pinned_printable_data_and_no_argument_binding() {
    let c = Context::new();
    assert!(!crate::display::is_printable_character('\u{1ccd6}', 13));
    assert!(crate::display::is_printable_character('\u{1ccd6}', 14));
    assert!(!crate::display::is_printable_character('\u{2ebf0}', 12));
    assert!(crate::display::is_printable_character('\u{2ebf0}', 13));
    let text = Value::Str("".into());
    assert_eq!(
        method(&c, &text, "isascii", &[Value::Int(1)], &[]).unwrap_err(),
        Error::Type("str.isascii() takes no arguments (1 given)".into())
    );
    assert_eq!(
        method(
            &c,
            &text,
            "isspace",
            &[Value::Int(1)],
            &[("bad".into(), Value::None)]
        )
        .unwrap_err(),
        Error::Type("str.isspace() takes no keyword arguments".into())
    );
}

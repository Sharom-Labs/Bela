use super::*;

fn context() -> Context {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    Context::new()
}

// Automatic Dummy numbering is process-wide. A fresh Context alone
// cannot isolate the memo's insertion guard from other libtest cases.
fn in_isolated_process(name: &str) -> bool {
    const CHILD: &str = "BELA_TR8_MEMO_TEST_CHILD";
    if std::env::var(CHILD).as_deref() == Ok(name) {
        return true;
    }
    let module = module_path!().split_once("::").unwrap().1;
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{module}::{name}")])
        .env(CHILD, name)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed; 0 failed"),
        "isolated test did not pass: {stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    false
}

#[test]
fn tr8_memo_matches_the_original_walk_and_preserves_existing_dummies() {
    if !in_isolated_process(stringify!(
        tr8_memo_matches_the_original_walk_and_preserves_existing_dummies
    )) {
        return;
    }
    let c = context();
    let x = c.dummy(Some("user"), &[], Some(17)).unwrap();
    let y = c.symbol("y");
    let angle = c.fa(&x, &y);
    let a = c.ff(Func::Sin, &angle);
    let b = c.ff(Func::Cos, &angle);
    let e = c.fa(&c.fm(&a, &b), &c.fm(&a, &c.ff(Func::Cos, &y)));
    for first in [false, true] {
        let old = tr8_walk(&c, &e, first, &mut Tr8Memo::default()).unwrap();
        let mut memo = Tr8Memo {
            enabled: true,
            ..Default::default()
        };
        let new = tr8_walk(&c, &e, first, &mut memo).unwrap();
        assert_eq!(old, new);
        // Mathematical equality alone can ignore presentation metadata.
        assert_eq!(crate::display::srepr(&old), crate::display::srepr(&new));
        assert!(c.free_symbols(&new).contains(&x));
        let before = memo.hits;
        assert_eq!(tr8_walk(&c, &e, first, &mut memo).unwrap().id(), new.id());
        assert!(memo.hits > before);
    }
}

#[test]
fn tr8_memo_separates_first_modes_and_the_disabled_path_keeps_no_images() {
    if !in_isolated_process(stringify!(
        tr8_memo_separates_first_modes_and_the_disabled_path_keeps_no_images
    )) {
        return;
    }
    let c = context();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let e = c.div_(&c.one(), &c.fm(&c.ff(Func::Cos, &x), &c.ff(Func::Cos, &y)));
    let mut memo = Tr8Memo {
        enabled: true,
        ..Default::default()
    };
    let mut original = Tr8Memo::default();
    let mut images = vec![];
    for first in [false, true] {
        let old = tr8_walk(&c, &e, first, &mut original).unwrap();
        let new = tr8_walk(&c, &e, first, &mut memo).unwrap();
        assert_eq!(crate::display::srepr(&old), crate::display::srepr(&new));
        assert!(memo.modes[usize::from(first)].contains_key(&e.id()));
        images.push(new);
    }
    assert_ne!(images[0], images[1]);
    assert!(original.modes.iter().all(|m| m.is_empty()));
}

#[test]
fn traversal_memo_matches_independent_calls_and_resets_for_other_contexts() {
    if !in_isolated_process(stringify!(
        traversal_memo_matches_independent_calls_and_resets_for_other_contexts
    )) {
        return;
    }
    let c = context();
    let x = c.dummy(Some("user"), &[], Some(71)).unwrap();
    let y = c.symbol("y");
    let shared = c.fm(&c.ff(Func::Sin, &x), &c.ff(Func::Cos, &y));
    let mut memo = Tr8Memo::for_traversal(&shared);
    for k in 1..20 {
        let e = c.fa(&shared, &c.fm(&c.fi(k), &shared));
        for first in [true, false] {
            let old = c.tr8(&e, first).unwrap();
            let dummies = crate::expr::dummy_count();
            let new = c.tr8_shared(&e, first, &mut memo).unwrap();
            assert_eq!(crate::expr::dummy_count(), dummies);
            assert_eq!(crate::display::srepr(&old), crate::display::srepr(&new));
        }
    }
    let hits = memo.hits;
    c.tr8_shared(&shared, true, &mut memo).unwrap();
    c.tr8_shared(&shared, true, &mut memo).unwrap();
    assert!(memo.hits > hits);
    let setting = memo.shared_setting.clone();
    let other = context();
    let z = other.symbol("z");
    let e = other.fm(&other.ff(Func::Sin, &z), &other.ff(Func::Cos, &z));
    let old = other.tr8(&e, true).unwrap();
    let new = other.tr8_shared(&e, true, &mut memo).unwrap();
    assert_eq!(crate::display::srepr(&old), crate::display::srepr(&new));
    assert!(setting != memo.shared_setting);
    let mut disabled = Tr8Memo::default();
    let new = other.tr8_shared(&e, true, &mut disabled).unwrap();
    assert_eq!(crate::display::srepr(&old), crate::display::srepr(&new));
    assert!(disabled.modes.iter().all(|m| m.is_empty()));
}

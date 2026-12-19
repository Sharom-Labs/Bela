"""N19 negative fixtures exercise every dependency kind and source escape."""

import json
import tomllib
from copy import deepcopy
from pathlib import Path

import pytest

from just.architecture import native_base as guard

ROOT = Path(__file__).resolve().parents[3]
BASE = tomllib.loads((ROOT / "crates/bela-native-base/Cargo.toml").read_text())
WORKSPACE = tomllib.loads((ROOT / "Cargo.toml").read_text())


@pytest.mark.parametrize(
    "kind", ["dependencies", "dev-dependencies", "build-dependencies"]
)
@pytest.mark.parametrize("target", [False, True])
@pytest.mark.parametrize("optional", [False, True])
def test_dependency_ratchet_includes_targets_kinds_and_features(kind, target, optional):
    base = deepcopy(BASE)
    container = (
        base.setdefault("target", {}).setdefault("cfg(unix)", {}) if target else base
    )
    container.setdefault(kind, {})["hidden"] = {
        "package": "bela-physics",
        "version": "0.1",
        "optional": optional,
    }
    base.setdefault("features", {})["escape"] = ["dep:hidden"] if optional else []
    assert any("bela-physics" in e for e in guard.audit_manifest(base, WORKSPACE))


def test_workspace_and_numeric_aliases_cannot_hide_engines():
    workspace = deepcopy(WORKSPACE)
    workspace["workspace"]["dependencies"]["innocent"] = {
        "package": "bela-printing",
        "path": "crates/bela-printing",
    }
    base = deepcopy(BASE)
    base["dependencies"]["innocent"] = {"workspace": True}
    assert guard.audit_manifest(base, workspace)
    base = deepcopy(BASE)
    base["dependencies"]["num-bigint"] = {"path": "../bela-physics"}
    assert guard.audit_manifest(base, WORKSPACE)
    base = deepcopy(BASE)
    base["dependencies"]["hidden_core"] = {
        "package": "bela-core",
        "path": "../bela-core",
    }
    assert guard.audit_manifest(base, WORKSPACE)


@pytest.mark.parametrize(
    "source",
    [
        "use bela_physics::quantum::QArg as Hidden;",
        "use bela_printing::prelude::*;",
        "extern crate bela_geometry as hidden;",
        "type Hidden = bela_ntheory::rng::PyRandom;",
        "fn typed(x: &bela_matrix::Matrix) {}",
        "use bela_core::geometry as hidden;",
        "type Hidden = bela_core::PolyElement;",
        "use crate::{Host, physics_data};",
        '#[cfg(feature="hidden")] use bela_simplify::prelude::*;',
        "use bela_core::{geometry as hidden};",
        "use bela_core as hidden;",
        "use ::bela_core as hidden;",
        "use {bela_core as hidden};",
        "extern crate bela_core as hidden;",
        "use bela_core::*;",
        "use bela_core::prelude::*;",
        "use bela_core::build::memo::profile::*;",
        "use bela_core::build::memo::profile::{self, Profile};",
        "use bela_core::build::memo::profile::native_extra;",
        "use bela_core::function::*;",
        "crate::ops::polys::FACTOR.run(c, a);",
        "use crate::ops::{matrix_cache9 as hidden};",
        "fn typed(x: QArg) {}",
        "type Hidden = PySet<Key>;",
        "crate::register_ops! { DUMMY, }",
        '#[path = "../../bela-physics/src/lib.rs"] mod hidden;',
        'include!("../../bela-physics/src/math.rs");',
    ],
)
def test_source_alias_prelude_signature_and_area_escapes_are_rejected(source):
    assert guard.audit_source("src/candidate.rs", source)


def test_comments_strings_and_runtime_hooks_are_not_area_dependencies():
    source = """
    // use bela_physics::prelude::*;
    // #[path = "../../bela-physics/src/lib.rs"] mod hidden;
    /* outer /* nested bela_sets::PySet */ comment */
    const DOC: &str = r##"bela_geometry::GArg"##;
    fn hook<'a>(name: &'a str) {
        let _ = crate::ops::find(name);
        let _ = crate::ops::methods_of(name);
    }
    use crate::ops::{TABLE as OPS, find, methods_of};
    use std::ops::Deref;
    use bela_core::{Context, Expr, Hints, number::Number};
    use bela_core::function::FunctionHead;
    use bela_core::build::memo::profile::Profile;
    use bela_core::build::memo::profile::current as current_profile;
    fn profile_guard() { let _scope = bela_core::build::memo::profile::native(); }
    """
    assert not guard.audit_source("src/neutral.rs", source)


@pytest.mark.parametrize("extra", [None, "hidden-area", "runtime-generator"])
def test_resolved_graph_uses_all_features_and_rejects_hidden_edges(monkeypatch, extra):
    packages = [
        {
            "id": "base",
            "name": "bela-native-base",
            "dependencies": [
                {"name": "bela-core", "kind": None},
                {"name": "bela-native-build", "kind": "build"},
            ],
        },
        {"id": "core", "name": "bela-core"},
        {"id": "generator", "name": "bela-native-build", "dependencies": []},
        {"id": "hidden", "name": "bela-physics"},
    ]
    graph = {
        "packages": packages,
        "workspace_members": [p["id"] for p in packages],
        "resolve": {
            "nodes": [
                {
                    "id": "base",
                    "deps": [
                        {"pkg": "core", "dep_kinds": [{"kind": None}]},
                        {"pkg": "generator", "dep_kinds": [{"kind": "build"}]},
                    ],
                }
            ]
        },
    }
    deps = graph["resolve"]["nodes"][0]["deps"]
    if extra == "hidden-area":
        deps.append({"pkg": "hidden", "dep_kinds": [{"kind": None}]})
    elif extra == "runtime-generator":
        deps[1]["dep_kinds"].append({"kind": None})
    calls = []

    def metadata(command, **kwargs):
        calls.append(command)
        return json.dumps(graph)

    monkeypatch.setattr(guard.subprocess, "check_output", metadata)
    errors, _ = guard.resolved_graph(ROOT)
    assert bool(errors) is (extra is not None)
    assert "--all-features" in calls[0]
    assert "--locked" in calls[0]
    assert "--offline" in calls[0]

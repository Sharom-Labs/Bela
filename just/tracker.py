# /// script
# requires-python = ">=3.12"
# ///
"""In-repo issue tracker: one Markdown file per issue under tracker/.

Format and rules: tracker/README.md. Subcommands: new, list, show, note,
status, close, check. Standard library only.

IDs are allocated under an exclusive lock in the git common directory, so
worktrees of one repository (which share that directory) never hand out the
same ID. The next ID is one more than the largest of: the counter file next
to the lock, every T-id committed under tracker/ on any local branch, and the
working tree. `check` is the backstop for duplicates that slip through (for
example from another clone).
"""

from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import subprocess
import sys
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path

TRACKER_DIR = "tracker"
LOCK_NAME = "bela-tracker.lock"
COUNTER_NAME = "bela-tracker-counter"

STATUSES = ("open", "in-progress", "blocked", "closed")
LANES = ("A", "B", "C", "D", "none")
KEYS = (
    "id",
    "title",
    "status",
    "lane",
    "labels",
    "created",
    "updated",
    "gitlab",
    "design",
    "depends_on",
    "closed_by",
)
SECTIONS = ("## Problem", "## Acceptance", "## Log")

ID_RE = re.compile(r"T\d{4}")
FILE_RE = re.compile(r"(T\d{4})-[a-z0-9]+(?:-[a-z0-9]+)*\.md")
FILE_ID_RE = re.compile(r"(T\d{4})-")
BARE_RE = re.compile(r"[A-Za-z0-9._/#:-]+")
LABEL_RE = re.compile(r"[a-z0-9][a-z0-9:._-]*")
DESIGN_RE = re.compile(r"[^\s#]+\.md#[a-z0-9]+(?:-[a-z0-9]+)*")
LOG_RE = re.compile(r"- (\d{4}-\d{2}-\d{2}): \S")


class TrackerError(Exception):
    pass


# ---------------------------------------------------------------- format


@dataclass
class Issue:
    meta: dict
    body: str
    path: Path


def _parse_value(raw: str):
    """A value is a JSON string, integer or null, a bare token, or a flow
    list of bare tokens such as `[T0003, T0004]`."""
    if raw.startswith("[") and raw.endswith("]"):
        items = [item.strip() for item in raw[1:-1].split(",")]
        if items == [""]:
            return []
        for item in items:
            if not BARE_RE.fullmatch(item):
                raise TrackerError(f"list item {item!r} must be a bare token")
        return items
    try:
        return json.loads(raw)
    except ValueError:
        if BARE_RE.fullmatch(raw):
            return raw
        raise TrackerError(f"cannot parse value {raw!r}") from None


def parse(text: str, path: Path) -> Issue:
    lines = text.split("\n")
    if lines[0] != "---":
        raise TrackerError("file must start with a '---' front-matter line")
    try:
        end = lines.index("---", 1)
    except ValueError:
        raise TrackerError("front matter has no closing '---' line") from None
    meta = {}
    for n, line in enumerate(lines[1:end], start=2):
        key, sep, raw = line.partition(": ")
        if not sep or not re.fullmatch(r"[a-z_]+", key):
            raise TrackerError(f"line {n}: expected 'key: value', got {line!r}")
        if key in meta:
            raise TrackerError(f"line {n}: duplicate key {key!r}")
        try:
            meta[key] = _parse_value(raw.strip())
        except TrackerError as e:
            raise TrackerError(f"line {n}: {e}") from None
    return Issue(meta, "\n".join(lines[end + 1 :]), path)


def _format_value(key: str, value) -> str:
    if value is None:
        return "null"
    if key in ("title", "closed_by"):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, list):
        return "[" + ", ".join(value) + "]"
    return str(value)


def render(issue: Issue) -> str:
    head = [f"{k}: {_format_value(k, issue.meta.get(k))}" for k in KEYS]
    return "---\n" + "\n".join(head) + "\n---\n" + issue.body.rstrip("\n") + "\n"


def read(path: Path) -> Issue:
    return parse(path.read_text(encoding="utf-8"), path)


def write(issue: Issue) -> None:
    with open(issue.path, "w", encoding="utf-8", newline="\n") as f:
        f.write(render(issue))


# -------------------------------------------------------------- validation


def _is_date(value) -> bool:
    if not isinstance(value, str):
        return False
    try:
        datetime.date.fromisoformat(value)
    except ValueError:
        return False
    return re.fullmatch(r"\d{4}-\d{2}-\d{2}", value) is not None


def _is_list_of(value, pattern) -> bool:
    return isinstance(value, list) and all(
        isinstance(v, str) and pattern.fullmatch(v) for v in value
    )


def validate(issue: Issue) -> list[str]:
    """Problems with one issue on its own (no cross-file checks)."""
    m, errors = issue.meta, []
    missing = [k for k in KEYS if k not in m]
    extra = [k for k in m if k not in KEYS]
    if missing:
        errors.append(f"missing keys: {', '.join(missing)}")
    if extra:
        errors.append(f"unknown keys: {', '.join(extra)}")
    if list(m) != [k for k in KEYS if k in m]:
        errors.append(f"keys out of order; expected {', '.join(KEYS)}")
    match = FILE_RE.fullmatch(issue.path.name)
    if not match:
        errors.append("file name must be T<4 digits>-<lowercase-slug>.md")
    if "id" in m:
        if not (isinstance(m["id"], str) and ID_RE.fullmatch(m["id"])):
            errors.append(f"id {m['id']!r} must be T plus 4 digits")
        elif match and match.group(1) != m["id"]:
            errors.append(f"id {m['id']} does not match file name")
    if "title" in m and not (isinstance(m["title"], str) and m["title"].strip()):
        errors.append("title must be a non-empty string")
    if "status" in m and m["status"] not in STATUSES:
        errors.append(f"status {m['status']!r} not one of {', '.join(STATUSES)}")
    if "lane" in m and m["lane"] not in LANES:
        errors.append(f"lane {m['lane']!r} not one of {', '.join(LANES)}")
    if "labels" in m and not _is_list_of(m["labels"], LABEL_RE):
        errors.append("labels must be a list of lowercase labels")
    for key in ("created", "updated"):
        if key in m and not _is_date(m[key]):
            errors.append(f"{key} {m[key]!r} is not a YYYY-MM-DD date")
    dates = m.get("created"), m.get("updated")
    if all(map(_is_date, dates)) and dates[1] < dates[0]:
        errors.append("updated is before created")
    gitlab = m.get("gitlab")
    if gitlab is not None and not (type(gitlab) is int and gitlab > 0):
        errors.append("gitlab must be a positive issue number or null")
    design = m.get("design")
    if design is not None and not (
        isinstance(design, str) and DESIGN_RE.fullmatch(design)
    ):
        errors.append("design must be 'path.md#section-slug' or null")
    if "depends_on" in m and not _is_list_of(m["depends_on"], ID_RE):
        errors.append("depends_on must be a list of T-ids")
    elif m.get("id") in m.get("depends_on", []):
        errors.append("issue depends on itself")
    closed_by = m.get("closed_by")
    if closed_by is not None and not (isinstance(closed_by, str) and closed_by):
        errors.append("closed_by must be a non-empty string or null")
    if m.get("status") == "closed" and not closed_by:
        errors.append("closed issue needs closed_by")
    if m.get("status") in STATUSES[:3] and closed_by:
        errors.append(f"closed_by set on a {m['status']} issue")
    errors.extend(_validate_body(issue.body))
    return errors


def _validate_body(body: str) -> list[str]:
    lines = body.split("\n")
    headings = [line for line in lines if line.startswith("## ")]
    if headings != list(SECTIONS):
        return [f"body sections must be exactly {', '.join(SECTIONS)} in order"]
    errors = []
    log = lines[lines.index("## Log") + 1 :]
    for line in log:
        if not line.strip():
            continue
        match = LOG_RE.match(line)
        if not match:
            errors.append(f"log line not '- YYYY-MM-DD: text': {line!r}")
        elif not _is_date(match.group(1)):
            errors.append(f"log line has an invalid date: {line!r}")
    return errors


def check(root: Path) -> list[str]:
    """Every problem in root/tracker, as 'file: message' lines."""
    directory = root / TRACKER_DIR
    errors, ids = [], {}
    issues = []
    for path in sorted(directory.glob("*.md")):
        if path.name == "README.md":
            continue
        try:
            issue = read(path)
        except (TrackerError, UnicodeDecodeError) as e:
            errors.append(f"{path.name}: {e}")
            continue
        errors.extend(f"{path.name}: {e}" for e in validate(issue))
        issues.append(issue)
        ids.setdefault(issue.meta.get("id"), []).append(path.name)
    for issue_id, names in ids.items():
        if len(names) > 1:
            errors.append(f"duplicate id {issue_id}: {', '.join(names)}")
    for issue in issues:
        for dep in issue.meta.get("depends_on") or []:
            if isinstance(dep, str) and dep not in ids:
                errors.append(f"{issue.path.name}: depends_on {dep} does not exist")
    return errors


# --------------------------------------------------------------- git + ids


def _git(cwd: Path, *args: str, stdin: str | None = None) -> str:
    result = subprocess.run(
        ["git", *args],
        check=False,
        cwd=cwd,
        input=stdin,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if result.returncode:
        raise TrackerError(f"git {' '.join(args)} failed: {result.stderr.strip()}")
    return result.stdout


def repo_root(cwd: Path) -> Path:
    return Path(_git(cwd, "rev-parse", "--show-toplevel").strip())


def common_dir(root: Path) -> Path:
    return Path(
        _git(root, "rev-parse", "--path-format=absolute", "--git-common-dir").strip()
    )


@contextmanager
def exclusive_lock(path: Path):
    with open(path, "a+b") as f:
        if os.name == "nt":
            import msvcrt

            f.seek(0)
            while True:
                try:
                    msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)
                    break
                except OSError:  # LK_LOCK gives up after ~10 s; keep waiting
                    continue
            try:
                yield
            finally:
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
        else:
            import fcntl

            fcntl.flock(f.fileno(), fcntl.LOCK_EX)
            try:
                yield
            finally:
                fcntl.flock(f.fileno(), fcntl.LOCK_UN)


def _ids_in(names) -> set[int]:
    return {int(m.group(1)[1:]) for n in names if (m := FILE_ID_RE.match(n))}


def branch_ids(root: Path) -> set[int]:
    """T-ids committed under tracker/ on every local branch."""
    commits = set(
        _git(root, "for-each-ref", "--format=%(objectname)", "refs/heads").split()
    )
    if not commits:
        return set()
    query = "".join(f"{c}:{TRACKER_DIR}\n" for c in sorted(commits))
    out = _git(
        root, "cat-file", "--batch-check=%(objectname) %(objecttype)", stdin=query
    )
    trees = {line.split()[0] for line in out.splitlines() if line.endswith(" tree")}
    ids = set()
    for tree in trees:
        ids |= _ids_in(_git(root, "ls-tree", "--name-only", tree).splitlines())
    return ids


@contextmanager
def allocated_id(root: Path):
    """Hold the lock, yield the next ID, then record it in the counter.

    The caller writes the issue file inside the block, so the next allocation
    (in any worktree) sees it even if the counter file is lost.
    """
    common = common_dir(root)
    with exclusive_lock(common / LOCK_NAME):
        counter = common / COUNTER_NAME
        try:
            last = int(counter.read_text(encoding="utf-8").strip() or 0)
        except FileNotFoundError:
            last = 0
        seen = branch_ids(root) | _ids_in(
            p.name for p in (root / TRACKER_DIR).glob("T*.md")
        )
        number = max(seen | {last}) + 1
        if number > 9999:
            raise TrackerError("T-ids are exhausted (T9999)")
        yield f"T{number:04d}"
        counter.write_text(f"{number}\n", encoding="utf-8")


# ---------------------------------------------------------------- commands


def today() -> str:
    return datetime.date.today().isoformat()


def slugify(title: str, limit: int = 48) -> str:
    words = re.findall(r"[a-z0-9]+", title.lower())
    slug = ""
    for word in words:
        candidate = f"{slug}-{word}" if slug else word
        if len(candidate) > limit and slug:
            break
        slug = candidate[:limit]
    return slug or "issue"


def find(root: Path, issue_id: str) -> Issue:
    if not ID_RE.fullmatch(issue_id):
        raise TrackerError(f"{issue_id!r} is not a T-id such as T0003")
    paths = sorted((root / TRACKER_DIR).glob(f"{issue_id}-*.md"))
    if not paths:
        raise TrackerError(f"no issue {issue_id} in {TRACKER_DIR}/")
    if len(paths) > 1:
        raise TrackerError(f"several files for {issue_id}; run `just tracker check`")
    return read(paths[0])


def append_log(issue: Issue, text: str) -> None:
    text = " ".join(text.split())
    if not text:
        raise TrackerError("log text is empty")
    date = today()
    issue.body = issue.body.rstrip("\n") + f"\n- {date}: {text}\n"
    issue.meta["updated"] = date


def _all_ids(root: Path) -> set[str]:
    return {
        m.group(1)
        for p in (root / TRACKER_DIR).glob("T*.md")
        if (m := FILE_ID_RE.match(p.name))
    }


def cmd_new(root: Path, args) -> Path:
    for label in args.label:
        if not LABEL_RE.fullmatch(label):
            raise TrackerError(f"label {label!r} must be lowercase (a-z, 0-9, : . _ -)")
    if args.design is not None and not DESIGN_RE.fullmatch(args.design):
        raise TrackerError("--design must look like docs/design/x.md#section-slug")
    known = _all_ids(root)
    for dep in args.depends:
        if dep not in known:
            raise TrackerError(f"--depends {dep}: no such issue")
    if not args.title.strip():
        raise TrackerError("title is empty")
    (root / TRACKER_DIR).mkdir(exist_ok=True)
    with allocated_id(root) as issue_id:
        issue = template(
            root,
            issue_id,
            args.title,
            args.lane,
            args.label,
            args.gitlab,
            args.design,
            args.depends,
        )
        write(issue)
    return issue.path


def template(
    root, issue_id, title, lane="none", labels=(), gitlab=None, design=None, depends=()
) -> Issue:
    """A new open issue with placeholder Problem and Acceptance sections."""
    date = today()
    meta = {
        "id": issue_id,
        "title": " ".join(title.split()),
        "status": "open",
        "lane": lane,
        "labels": list(dict.fromkeys(labels)),
        "created": date,
        "updated": date,
        "gitlab": gitlab,
        "design": design,
        "depends_on": list(dict.fromkeys(depends)),
        "closed_by": None,
    }
    body = (
        "\n## Problem\n\nTODO: what is wrong or missing, and why it matters.\n"
        "\n## Acceptance\n\nTODO: what must be true to close this.\n"
        f"\n## Log\n\n- {date}: created\n"
    )
    return Issue(meta, body, root / TRACKER_DIR / f"{issue_id}-{slugify(title)}.md")


def cmd_list(root: Path, args) -> list[str]:
    rows = []
    for path in sorted((root / TRACKER_DIR).glob("T*.md")):
        try:
            m = read(path).meta
        except TrackerError:
            rows.append((path.name[:5], "?", "?", "", f"(unreadable: {path.name})"))
            continue
        if args.status and m.get("status") != args.status:
            continue
        if args.status is None and not args.all and m.get("status") == "closed":
            continue
        if args.lane and m.get("lane") != args.lane:
            continue
        if args.label and args.label not in (m.get("labels") or []):
            continue
        labels = ",".join(m.get("labels") or [])
        rows.append(
            (m.get("id"), m.get("status"), m.get("lane"), labels, m.get("title"))
        )
    if not rows:
        return []
    header = ("ID", "STATUS", "LANE", "LABELS", "TITLE")
    widths = [max(len(str(r[i])) for r in [header, *rows]) for i in range(4)]
    return [
        "  ".join(str(c).ljust(w) for c, w in zip(r[:4], widths)) + "  " + str(r[4])
        for r in [header, *rows]
    ]


def cmd_status(root: Path, args) -> Issue:
    issue = find(root, args.id)
    old = issue.meta["status"]
    if old == args.status:
        raise TrackerError(f"{args.id} is already {old}")
    issue.meta["status"] = args.status
    issue.meta["closed_by"] = None
    append_log(issue, f"status {old} -> {args.status}")
    write(issue)
    return issue


def cmd_close(root: Path, args) -> Issue:
    issue = find(root, args.id)
    if issue.meta["status"] == "closed":
        raise TrackerError(f"{args.id} is already closed")
    by = " ".join(args.by.split())
    if not by:
        raise TrackerError("--by is empty")
    issue.meta["status"] = "closed"
    issue.meta["closed_by"] = by
    append_log(issue, f"closed by {by}")
    write(issue)
    return issue


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="just tracker", description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="command", required=True)

    new = sub.add_parser("new", help="create an issue and print its path")
    new.add_argument("title")
    new.add_argument("--lane", choices=LANES, default="none")
    new.add_argument("--label", action="append", default=[])
    new.add_argument("--gitlab", type=int)
    new.add_argument("--design", metavar="PATH#SECTION")
    new.add_argument("--depends", action="append", default=[], metavar="TID")

    ls = sub.add_parser(
        "list", help="table of issues (closed ones hidden unless --all)"
    )
    ls.add_argument("--status", choices=STATUSES)
    ls.add_argument("--lane", choices=LANES)
    ls.add_argument("--label")
    ls.add_argument("--all", action="store_true", help="include closed issues")

    show = sub.add_parser("show", help="print an issue")
    show.add_argument("id")

    note = sub.add_parser("note", help="append a dated log line")
    note.add_argument("id")
    note.add_argument("text")

    status = sub.add_parser("status", help="change status (use close to close)")
    status.add_argument("id")
    status.add_argument("status", choices=STATUSES[:3])

    close = sub.add_parser("close", help="close an issue")
    close.add_argument("id")
    close.add_argument("--by", required=True, help='e.g. "batch b125 <sha>"')

    sub.add_parser("check", help="validate every issue file")
    return p


def main(argv: list[str] | None = None, cwd: Path | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        root = repo_root(cwd or Path.cwd())
        if args.command == "new":
            print(cmd_new(root, args).relative_to(root).as_posix())
        elif args.command == "list":
            print("\n".join(cmd_list(root, args)) or "no matching issues")
        elif args.command == "show":
            sys.stdout.write(find(root, args.id).path.read_text(encoding="utf-8"))
        elif args.command == "note":
            issue = find(root, args.id)
            append_log(issue, args.text)
            write(issue)
        elif args.command == "status":
            cmd_status(root, args)
        elif args.command == "close":
            cmd_close(root, args)
        elif args.command == "check":
            errors = check(root)
            for error in errors:
                print(f"{TRACKER_DIR}/{error}", file=sys.stderr)
            if errors:
                print(f"tracker check: {len(errors)} problem(s)", file=sys.stderr)
                return 1
            count = sum(1 for _ in (root / TRACKER_DIR).glob("T*.md"))
            print(f"tracker check: {count} issues OK")
    except TrackerError as e:
        print(f"tracker: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

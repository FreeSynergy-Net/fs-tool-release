#!/usr/bin/env python3
"""Schema check of the workflow files in `workflows/` (Serverless Workflow 1.0 YAML, FS profile).

usage: python3 -I check_workflows.py <folder with the workflow files> [--simulate-missing-yaml]
warnings (`warn  file: step ...`, ADR 0105) never change the exit code.
exit 0 green, 1 red (every problem on its own line `file: reason`), 2 skipped (no PyYAML: nothing was checked).

Per file: parses; `document` has dsl (1.0.x), namespace, name, version; `do` is a non-empty list; every step is one
`name: task` pair with a task type, a unique name, `freesynergy.net:actor` (human | ai | machine), the matching
`freesynergy.net:actor-type` (Person | Application | Service, the ActivityStreams types) and `freesynergy.net:gate` and `freesynergy.net:kind` (objective = repeat until the goal is reached; subjective = change the
state whatever the result, e.g. show images, ask for a verdict). A `then` (task or `switch` case) is continue, exit, end
or the name of a step of the same flow.

States (standard `workflows/STATES.md`): the states belong to the RUN, once: the rule set `workflows/run/rules.toml` (checked by
`check_run_rules.py`). A flow carries no states; it may carry rules only for its own steps (`freesynergy.net:station-rules`: who may, what
happens on entry) and steps with a status command (`timeout`, local origin, no shell). No step may carry the name of a state.
"""
import datetime
import glob
import os
import re
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
import check_run_rules as runrules  # noqa: E402

# ADR 0105 decision 8: an ai step is a Service (bot seat). Application stays accepted during the transition (it only warns, see check_warnings).
ACTORS = {"human": ("Person",), "ai": ("Service", "Application"), "machine": ("Service",)}
TASK_TYPES = {"call", "do", "emit", "for", "fork", "listen", "raise", "run", "set", "switch", "try", "wait"}
KINDS = ("objective", "subjective")
FLOW_WORDS = {"continue", "exit", "end"}
ACTOR, ATYPE, GATE = "freesynergy.net:actor", "freesynergy.net:actor-type", "freesynergy.net:gate"
KIND = "freesynergy.net:kind"
BOTSEAT = "freesynergy.net:bot-seat"
# Optional step metadata of ADR 0105 E1 (role, needs, effort, bot-seat, separate-from, compensate) has no value rules (the ADR states none), so it is not
# checked here: unknown `freesynergy.net:` keys are never an error.
# ADR 0105 decision 2=B: a missing bot-seat is a warning until the date set at the workflow release, from then on an error.
# Set BOTSEAT_ERROR_FROM to that date (ISO `YYYY-MM-DD`, UTC) at the release; None = off (warning only). The environment variable
# FS_BOTSEAT_ERROR_FROM overrides it (used by the self test scripts/test_check_workflows_warn.sh).
BOTSEAT_ERROR_FROM = None


def botseat_is_error(today=None):
    """True from the configured date on (ADR 0105 decision 2=B); never with no date; a malformed date is a configuration error."""
    raw = os.environ.get("FS_BOTSEAT_ERROR_FROM", BOTSEAT_ERROR_FROM)
    if not raw:
        return False
    return (today or datetime.date.today()) >= datetime.date.fromisoformat(raw)


def check_step(item, seen, where, rules=None):
    if not isinstance(item, dict) or len(item) != 1:
        return [f"{where}: a step is exactly one `name: task` pair"]
    ((name, task),) = item.items()
    problems = []
    if name in seen:
        problems.append(f"{where}: duplicate step name {name!r}")
    seen.add(name)
    where = f"{where} step {name!r}"
    if not isinstance(task, dict):
        return problems + [f"{where}: the task is not a mapping"]
    if not TASK_TYPES & set(task):
        problems.append(f"{where}: no task type (one of {', '.join(sorted(TASK_TYPES))})")
    meta = task.get("metadata")
    if not isinstance(meta, dict):
        return problems + [f"{where}: no metadata (actor and gate are required)"]
    problems += runrules.check_status_command(where, task, meta)
    problems += runrules.check_timebox_exempt(where, task, meta, rules)
    actor = meta.get(ACTOR)
    if actor not in ACTORS:
        problems.append(f"{where}: {ACTOR} is {actor!r}, allowed: {', '.join(ACTORS)}")
    elif meta.get(ATYPE) not in ACTORS[actor]:
        problems.append(f"{where}: {ATYPE} must be {' or '.join(ACTORS[actor])} for actor {actor}")
    if not isinstance(meta.get(GATE), str) or not meta[GATE].strip():
        problems.append(f"{where}: {GATE} is missing (a name, or `none`)")
    if meta.get(KIND) not in KINDS:
        problems.append(f"{where}: {KIND} is {meta.get(KIND)!r}, allowed: {', '.join(KINDS)}")
    if not meta.get(BOTSEAT) and actor == "ai" and botseat_is_error():
        problems.append(f"{where}: ADR 0105 E1: {BOTSEAT} is missing (an error since BOTSEAT_ERROR_FROM)")
    return problems


def check_warnings(doc):
    """Warnings (printed as `warn`, never change the exit code): ADR 0105 E1 (bot-seat) and decision 8 (ai = Service)."""
    warns = []
    steps = doc.get("do") if isinstance(doc, dict) else None
    for i, item in enumerate(steps if isinstance(steps, list) else []):
        if not isinstance(item, dict) or len(item) != 1:
            continue
        ((name, task),) = item.items()
        meta = task.get("metadata") if isinstance(task, dict) else None
        if not isinstance(meta, dict) or meta.get(ACTOR) != "ai":
            continue
        where = f"do[{i}] step {name!r}"
        if not meta.get(BOTSEAT) and not botseat_is_error():
            warns.append(f"{where}: ADR 0105 E1: bot-seat fehlt; wird Fehler ab BOTSEAT_ERROR_FROM (Datum zum Workflow-Release, heute aus)")
        if meta.get(ATYPE) == "Application":
            warns.append(f"{where}: ADR 0105 decision 8: actor-type Application for an ai step, Service expected")
    return warns


def check_states(head, step_names, rules):
    """No states in a flow, rules only for its own steps, no step named like a state."""
    problems = runrules.check_station_rules(head.get("metadata") if isinstance(head, dict) else None, step_names, rules)
    for n in step_names:
        if n in (rules or {}).get("states", []):
            problems.append(f"step {n!r} carries the name of a state (own steps are the stations between the states)")
    return problems


def check_doc(doc, rules=None):
    if not isinstance(doc, dict):
        return ["top level is not a mapping"]
    problems = []
    head = doc.get("document")
    if not isinstance(head, dict):
        problems.append("no `document` block")
    else:
        for key in ("dsl", "namespace", "name", "version"):
            if not isinstance(head.get(key), str) or not head[key].strip():
                problems.append(f"document.{key} is missing (a non-empty string)")
        if isinstance(head.get("dsl"), str) and not re.fullmatch(r"1\.0\.\d+", head["dsl"]):
            problems.append(f"document.dsl is {head['dsl']!r}, expected 1.0.x")
    steps = doc.get("do")
    if not isinstance(steps, list) or not steps:
        return problems + ["`do` is not a non-empty list"]
    seen = set()
    for i, item in enumerate(steps):
        problems += check_step(item, seen, f"do[{i}]", rules)
    problems += runrules.check_timebox_exempt("document", {k: v for k, v in doc.items() if k != "do"}, head.get("metadata") if isinstance(head, dict) else None, rules)
    names = [next(iter(i)) for i in steps if isinstance(i, dict) and len(i) == 1]
    return problems + check_states(head, names, rules) + check_then(steps, seen)


def check_then(steps, names):
    """Every flow directive `then` (on a task or in a `switch` case) is continue, exit, end or the name of a step."""
    problems = []
    for item in steps:
        if not isinstance(item, dict) or len(item) != 1:
            continue
        ((name, task),) = item.items()
        if not isinstance(task, dict):
            continue
        targets = [task.get("then")]
        if isinstance(task.get("switch"), list):
            for case in task["switch"]:
                if isinstance(case, dict):
                    targets += [c.get("then") for c in case.values() if isinstance(c, dict)]
        for target in targets:
            if target is not None and target not in FLOW_WORDS and target not in names:
                problems.append(f"step {name!r}: `then` names {target!r}, which is no step of this flow")
    return problems


def event_types(doc):
    """(type, is_emit) of every `emit` step and every `listen` / `schedule.on` event of a flow."""
    found = []

    def walk(node, emit):
        if isinstance(node, dict):
            for key, val in node.items():
                if key == "type" and isinstance(val, str) and val.startswith("net."):
                    found.append((val, emit))
                walk(val, emit or key == "emit")
        elif isinstance(node, list):
            for val in node:
                walk(val, emit)

    walk(doc.get("do"), False)
    walk(doc.get("schedule"), False)
    return found


def check_events(doc, name, readme):
    """Event rules: every type is `net.freesynergy.*` and in the README catalog; the coordinator starts with `red-check`."""
    problems = []
    for typ, _ in event_types(doc):
        if not typ.startswith("net.freesynergy."):
            problems.append(f"event type {typ!r} does not start with net.freesynergy.")
        elif readme is not None and f"`{typ}`" not in readme:
            problems.append(f"event type {typ!r} is not in the event catalog of README.md")
    if name == "coordination-round":
        first = next(iter(doc["do"][0]), None) if doc.get("do") else None
        if first != "red-check":
            problems.append("the first step must be `red-check` (the coordinator acts only on red or at gates)")
    return problems



def is_short_form(path):
    """True for a module's shipped flow in the TOML short form (a top-level `[workflow]` table, no structural marker `form`): the short-form
    reader and the tests of the module that ships it check that file, not this script (the structural form of the tool's own folder is checked here)."""
    if not path.endswith(".toml"):
        return False
    try:
        with open(path, "rb") as f:
            doc = tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError):
        return False
    return isinstance(doc.get("workflow"), dict) and "form" not in doc


def load_flow(path):
    """A flow file as a dict: `.toml` is the structural form (marker `form = "structural"`, removed here), `.yaml` is read as before
    (module repos still ship YAML until their flows move; plan PLAN-toml-only-workflows)."""
    if path.endswith(".toml"):
        with open(path, "rb") as f:
            doc = tomllib.load(f)
        if doc.pop("form", None) != "structural":
            raise ValueError('a TOML flow file must carry `form = "structural"` (the structural form of the TOML-only plan)')
        return doc
    with open(path, encoding="utf-8") as f:
        return yaml.safe_load(f)


def main(argv):
    global yaml
    try:
        if "--simulate-missing-yaml" in argv:
            raise ImportError("simulated")
        import yaml
    except ImportError:
        print("skipped: PyYAML (python3 yaml module) is not installed, the workflow files were NOT checked")
        return 2
    try:
        botseat_is_error()
    except ValueError as e:
        print(f"configuration error: FS_BOTSEAT_ERROR_FROM / BOTSEAT_ERROR_FROM is not an ISO date YYYY-MM-DD ({e})")
        return 2
    folder = argv[1]
    files = sorted(glob.glob(os.path.join(folder, "*.toml")) + glob.glob(os.path.join(folder, "*.yaml")) + glob.glob(os.path.join(folder, "*.yml")))
    if not files:
        print(f"{folder}: no workflow files")
        return 1
    bad = 0
    warned = 0
    # the repo's own `run/rules.toml` when it has one (the tool's own folder has), else the tool's rule set (a module repo ships only flow files)
    rules_path = os.path.join(folder, runrules.RULES_FILE)
    if not os.path.exists(rules_path):
        rules_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "workflows", runrules.RULES_FILE)
    rules = None
    try:
        with open(rules_path, "rb") as f:
            rules = tomllib.load(f)
        rule_problems = runrules.check_rules(rules)
    except (OSError, tomllib.TOMLDecodeError) as e:
        rule_problems = [f"the run rule set is not readable: {e}"]
    if not isinstance(rules, dict):
        rules = None
    for p in rule_problems:
        print(f"{runrules.RULES_FILE}: {p}")
        bad += 1
    readme_path = os.path.join(folder, "README.md")
    readme = open(readme_path, encoding="utf-8").read() if os.path.exists(readme_path) else None
    for path in files:
        rel = os.path.basename(path)
        if is_short_form(path):
            print(f"{rel}: short form, checked by the short-form reader of the module")
            continue
        try:
            doc = load_flow(path)
        except tomllib.TOMLDecodeError as e:
            print(f"{rel}: not TOML ({e})")
            bad += 1
            continue
        except ValueError as e:
            print(f"{rel}: {e}")
            bad += 1
            continue
        except yaml.YAMLError as e:
            mark = getattr(e, "problem_mark", None)
            print(f"{rel}:{mark.line + 1 if mark else 0}: {getattr(e, 'problem', None) or 'not YAML'}")
            bad += 1
            continue
        problems = check_doc(doc, rules)
        if not problems:
            problems = check_events(doc, rel.rsplit(".", 1)[0], readme)
        for p in problems:
            print(f"{rel}: {p}")
            bad += 1
        for w in check_warnings(doc):
            print(f"warn  {rel}: {w}")
            warned += 1
    if warned:
        print(f"{warned} warning(s) (do not change the exit code)")
    if not bad:
        print(f"{len(files)} workflow file(s) ok")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

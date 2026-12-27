"""Reconcile the archived Java version selection with this tree, and prove it without cargo.

    python3 tools/starling-092/preview-java-versions/reconcile_version_select.py

Five claims about the restored selection are checked here, mechanically:

  table      the recognized protocol table and the normal transport admission policy this tree
             states, read out of the adapter sources. Candidates in ALL are not selectable.
  archive    the archived patch set: its checksums, its picker list, and how that list compares
             with the table (what it advertises that cannot be translated, what it omits).
  module     the restored ``version_select`` module: its data registers agree with the table, a
             Python mirror of its ``classify`` reproduces the expectations its Rust tests state, and
             the mirror of its ``verdict`` reproduces the ``VERDICTS`` table in those tests.
  rule       the invariants that make the verdict one rule for the list and the join: no silent
             fallback, and the automatic rule unchanged.
  screen     the multiplayer menu's Server Version page: the mirror of its state layer (the store,
             its precedence over the variable, reset, and the rows it builds), the wording a denial
             takes from each origin, and the source shapes that keep the page reading the same
             geometry and the same one rule as the list. The new strings it asks for are printed.
  harness    what a real proof against a vanilla server would need, and whether this machine has it.

A missing prerequisite is reported as BLOCKED, never as a pass: the mirror is a check of the rules,
not a substitute for joining a server. Exits non-zero when a claim does not hold.
"""

import hashlib
import pathlib
import re
import shutil
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ADAPTER = ROOT / "crates/horizon-protocol/src/adapter.rs"
MODULES = ADAPTER.with_name("adapter")  # the release modules the table points at
CORE = ROOT / "crates/horizon-core/src/version.rs"
MODULE = ROOT / "crates/horizon-client/src/net/version_select.rs"
JOIN = ROOT / "crates/horizon-client/src/net.rs"
LIST = ROOT / "crates/horizon-client/src/multiplayer.rs"
EXTRAS = ROOT / "crates/horizon-client-render/src/extras.rs"
PLAYER_HOOKS = ROOT / "crates/horizon-client/src/game/interface/player_hooks.rs"
ENTRY = ROOT / "crates/horizon-client/src/entry.rs"
PREFS = ROOT / "crates/horizon-cosmetics/src/prefs.rs"
DISCORD = ROOT / "crates/horizon-discord/src/lib.rs"
STORES = ROOT / "crates/horizon-hooks/src/settings.rs"
REGISTER = ROOT / "crates/horizon-client/src/game/interface/cosmetics/mod.rs"
QUOTES = '"([^"]*)"'
CURRENT = 777

failures = []
blocked = []


def check(ok, label, detail=""):
    print(f"  {'ok  ' if ok else 'FAIL'}  {label}{': ' + detail if detail else ''}")
    if not ok:
        failures.append(label)
    return ok


def read(path):
    return path.read_text(encoding="utf-8") if path.is_file() else ""


def const_array(source, name):
    """The declared length and the body of ``const NAME: [T; N] = [...];``."""
    declared = re.search(rf"^const {name}: .+; (\d+)\] = \[", source, re.M)
    body = re.search(rf"^const {name}: [^\n]*? = \[(.*?)\];", source, re.M | re.S)
    assert declared and body, f"no const array named {name}"
    return declared.group(1), body.group(1)


# -------------------------------------------------------------------------------------- table
def protocol_table():
    """``{variant: (protocol, name)}`` as this tree states it, newest first."""
    source = read(ADAPTER)
    block = re.search(r"pub const ALL: \[Self; (\d+)\] = \[(.*?)\];", source, re.S)
    variants = re.findall(r"Self::(\w+),", block.group(2))
    assert len(variants) == int(block.group(1)), "ALL's length disagrees with its entries"
    pinned = re.search(r"pub const PROTOCOL_VERSION: i32 = (\d+);", read(CORE))
    native = re.search(r"pub const VANILLA_VERSION: &str = " + QUOTES + ";", read(CORE))
    borrowed = {
        "crate::PROTOCOL_VERSION": (pinned.group(1), "number"),
        "crate::GAME_VERSION": (native.group(1), "string"),
    }

    def resolve(rhs, kind, where):
        """One table entry: a literal, a borrowed constant, or a release module's own."""
        if rhs in borrowed:
            return borrowed[rhs]
        module = re.search(r"(\w+)::(PROTOCOL|NAME)", rhs)
        if not module:
            return (rhs.strip('"'), kind)
        found = re.search(
            r"pub const " + module.group(2) + r"\w*: [^=]+ = (\d+|" + QUOTES + r");",
            read(MODULES / (module.group(1) + ".rs")),
        )
        assert found, f"{where}: no {module.group(2)} in {module.group(1)}.rs"
        return (found.group(1).strip('"'), kind)

    out = {variant: [None, None] for variant in variants}
    for index, (name, kind) in enumerate((("protocol", "number"), ("name", "string"))):
        body = re.search(rf"pub fn {name}\(self\)[^{{]*\{{(.*?)\n    \}}", source, re.S).group(1)
        for variant, rhs in re.findall('Self::(\\w+) => ("[^"]*"|[\\w:]+),', body):
            value, which = resolve(rhs, kind, f"{name}()")
            assert which == kind, f"{name}() of {variant} is not a {kind}"
            out[variant][index] = int(value) if kind == "number" else value
    for variant in variants:
        assert all(part is not None for part in out[variant]), f"{variant} is unresolved"
    return variants, {variant: tuple(row) for variant, row in out.items()}


def transport_admission(source, variants):
    """Read the explicit Rust match; fail closed on missing, duplicate or unknown variants.

    This intentionally accepts only the current exhaustive, boolean match grammar. If the source
    changes to a different form, the verifier must be updated, not silently infer admission.
    """
    body = fn_body(source, "pub const fn transport_admitted(self) -> bool")
    body = re.sub(r"//[^\n]*", "", body)
    match = re.fullmatch(r"\s*match\s+self\s*\{(.*?)\}\s*", body, re.S)
    assert match, "transport_admitted is not an explicit match self"
    policy = {}
    for arm in match.group(1).strip().rstrip(",").split(","):
        found = re.fullmatch(r"\s*(Self::\w+(?:\s*\|\s*Self::\w+)*)\s*=>\s*(true|false)\s*", arm)
        assert found, f"unparsed transport admission arm: {arm!r}"
        for variant in re.findall(r"Self::(\w+)", found.group(1)):
            assert variant in variants, f"transport admission names unknown variant: {variant}"
            assert variant not in policy, f"duplicate transport admission variant: {variant}"
            policy[variant] = found.group(2) == "true"
    assert set(policy) == set(variants), "transport_admitted does not cover ALL exactly"
    return policy


def section_table():
    print("table: recognized protocols and admitted transport")
    variants, recognized = protocol_table()
    check(len(variants) == 15, "15 recognized variants", ", ".join(variants[:3]) + ", ...")
    check(recognized["Current"] == (CURRENT, "26.3"), "pinned version", str(recognized["Current"]))
    protocols = sorted({at for at, _ in recognized.values()})
    check(protocols == list(range(763, 778)) and len(protocols) == len(variants),
          "one protocol per recognized variant, 763..777", f"{len(protocols)} of {len(variants)}")
    check(all(recognized[a][0] > recognized[b][0] for a, b in zip(variants, variants[1:])),
          "ALL is newest first")
    check(778 not in protocols, "protocol 778 (Java 26.4) has no variant",
          "so nothing here can translate it")
    admission = transport_admission(read(ADAPTER), variants)
    admitted = {variant: recognized[variant] for variant in variants if admission[variant]}
    barred = {variant: recognized[variant] for variant in variants if not admission[variant]}
    check(barred == {"V1_20_1": (763, "1.20.1")},
          "the 1.20.1 candidate is recognized but not admitted", str(barred))
    check(sorted(at for at, _ in admitted.values()) == list(range(764, 778)),
          "only 764..777 are admitted", f"{len(admitted)} of {len(variants)}")
    # The rest of the verifier models selector-visible releases, not the larger internal table.
    # A policy change must fail the fixed assertions above even if the model mirrors it correctly.
    return admitted


# ------------------------------------------------------------------------------------ archive
def archived_picker():
    """The ``(protocol, label)`` list the archived build offered, from its patch."""
    for line in read(HERE / "11-java-versions.patch").splitlines():
        found = re.findall(r"\((\d+),\"([^\"]+)\"\)", line)
        if len(found) >= 3:
            return [(int(at), label) for at, label in found]
    return []


def section_archive(table):
    print("\narchive: the Preview 38/39 patch set as published")
    for directory in (HERE, HERE.parent / "preview-java-264"):
        for line in read(directory / "patches.sha256").splitlines():
            want, _, name = line.partition("  ")
            path = directory / name.strip()
            have = hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else "missing"
            check(have == want, f"{path.name} checksum", want[:12])
    offered = archived_picker()
    check(bool(offered), "the archived picker list was found", f"{len(offered)} releases")
    known = {at for at, _ in table.values()}
    stale = [(at, label) for at, label in offered if at not in known]
    numbers = {at for at, _ in offered}
    omitted = sorted({row for row in table.values() if row[0] not in numbers and row[0] != CURRENT},
                     reverse=True)
    check(stale == [(778, "26.4")], "only 26.4 was offered without a translation", str(stale))
    check(bool(omitted), "the archived list is narrower than this table",
          "omits " + ", ".join(str(at) for at, _ in omitted))
    check("Java 26.4 (beta)" in read(HERE / "README.md"),
          "the archived README advertises 26.4", "which this build must not repeat")
    check("spoke it whatever the server said" in read(MODULE) or "assertion about the server" in
          read(MODULE), "the module says why the archived behaviour was not copied",
          "a selection is now checked, not trusted")
    return offered, stale, omitted


# ------------------------------------------------------------------------------------- module
def rust_registers():
    """The data the restored module keeps, parsed out of its source."""
    source = read(MODULE)
    # Everything but the test module. Splitting on `#[cfg(test)]` would stop at the module's own
    # test-only items (the store lock the screens' tests share) and hide the rule from these greps.
    body = source.split("\nmod tests")[0]

    def one(pattern, flags=0):
        found = re.search(pattern, body, flags)
        assert found, f"version_select.rs has no {pattern}"
        return found

    env = one(r"pub const ENV: &str = " + QUOTES + ";").group(1)
    auto = one(r"const AUTO_WORD: &str = " + QUOTES + ";").group(1)
    words = const_array(body, "NATIVE_WORDS")
    native = re.findall(QUOTES, words[1])
    proven = const_array(body, "TESTED")
    tested = [int(value) for value in re.findall(r"-?\d+", proven[1])]
    refused = const_array(body, "UNSUPPORTED")
    unsupported = [(name, int(at)) for name, at in re.findall(r'"([\d.]+)", (\d+)', refused[1])]
    listed = const_array(body, "RELEASES")
    releases = [(variant, re.findall(QUOTES, names)) for variant, names in
                re.findall(r"\(ServerVersion::(\w+), &\[(.*?)\]\)", listed[1], re.S)]
    check(str(len(native)) == words[0], "NATIVE_WORDS holds what it declares",
          f"{len(native)} words")
    check(str(len(unsupported)) == refused[0], "UNSUPPORTED holds what it declares",
          str(unsupported))
    check(str(len(releases)) == listed[0], "RELEASES holds what it declares",
          f"{len(releases)} variants")
    check(str(len(tested)) == proven[0], "TESTED holds what it declares",
          f"{len(tested)} proven")
    return dict(source=source, body=body, env=env, auto=auto, native=native, tested=tested,
                unsupported=unsupported, releases=releases)


CASES = [
    # (request, kind, protocol) -- the expectations classify() must keep.
    ("26.2", "pin", 776), ("776", "pin", 776), (" 26.2 ", "pin", 776), ("26.2 (beta)", "pin", 776),
    ("26.1", "pin", 775), ("26.1.1", "pin", 775), ("26.1.2", "pin", 775), ("775", "pin", 775),
    ("1.21.11", "pin", 774), ("1.21.9", "pin", 773), ("1.21.10", "pin", 773), ("773", "pin", 773),
    ("1.21.7", "pin", 772), ("1.21.8", "pin", 772), ("772", "pin", 772), ("1.21.6", "pin", 771),
    ("771", "pin", 771), ("1.21.5", "pin", 770), ("1.21.4", "pin", 769), ("1.21.2", "pin", 768),
    ("1.21.3", "pin", 768), ("1.21", "pin", 767), ("1.21.1", "pin", 767), ("767", "pin", 767),
    ("1.20.5", "pin", 766), ("1.20.6", "pin", 766), ("1.20.3", "pin", 765), ("1.20.4", "pin", 765),
    ("1.20.2", "pin", 764), ("764", "pin", 764), ("1.21.11", "pin", 774),
    ("26.3", "native", None), ("777", "native", None), ("native", "native", None),
    ("current", "native", None), ("Off", "native", None), ("NONE", "native", None),
    ("auto", "auto", None), ("AUTO", "auto", None),
    ("26.4", "unsupported", 778), ("26.4 (beta)", "unsupported", 778),
    ("java 26.4", "unsupported", 778), ("778", "unsupported", 778), (" 778 ", "unsupported", 778),
    ("", "blank", None), ("   ", "blank", None), ("\t", "blank", None),
    ("763", "unknown", None), ("1.20.1", "unknown", None), ("1.20", "unknown", None),
    ("779", "unknown", None), ("1.7.10", "unknown", None),
    ("26.30", "unknown", None), ("26.2.0", "unknown", None), ("1.21.99", "unknown", None),
    ("latest", "unknown", None), ("?", "unknown", None), ("26", "unknown", None),
    ("26.2x", "unknown", None),
]

# The Rust test table, translated: an expectation string to the canonical form the mirror returns.
ACTIONS = [
    (r"^Action::Native$", lambda m, d: ("Native",)),
    (r"^Action::Translate\(ServerVersion::(\w+)\)$", lambda m, d: ("Translate", m.group(1))),
    (r"^mismatch\(Some\(ServerVersion::(\w+)\), (\d+)\)$",
     lambda m, d: ("Mismatch", m.group(1), int(m.group(2)))),
    (r"^native_refuses\((\d+)\)$", lambda m, d: ("Mismatch", None, int(m.group(1)))),
    (r"^refused\(Refusal::Blank\)$", lambda m, d: ("Refusal", "Blank")),
    (r"^refused\(UNSUPPORTED_264\)$", lambda m, d: ("Refusal", "Unsupported")),
]


def classify(data, table):
    """Python's copy of ``classify``: the same registers, the same order of checks."""
    current = table["Current"][0]
    by_number = {at: variant for variant, (at, _) in table.items()}

    def run(text):
        word = text.strip()
        if not word:
            return ("blank", None)
        lower = word.lower()
        if lower == data["auto"]:
            return ("auto", None)
        if lower in data["native"]:
            return ("native", None)
        head = re.split(r"[ \(\[=,]", lower, maxsplit=1)[0]
        if head == table["Current"][1].lower():
            return ("native", None)
        for variant, names in data["releases"]:
            if head in names:
                return ("pin", table[variant][0])
        for name, at in data["unsupported"]:
            if name == head or lower == f"java {name}":
                return ("unsupported", at)
        if re.fullmatch(r"[+-]?\d+", head):
            protocol = int(head)
            if protocol == current:
                return ("native", None)
            if protocol in by_number:
                return ("pin", protocol)
            for _, at in data["unsupported"]:
                if at == protocol:
                    return ("unsupported", protocol)
        return ("unknown", None)

    return run


def verdict(data, table):
    """Python's copy of ``verdict``: one rule, read by the list and by the join alike."""
    run = classify(data, table)
    by_number = {at: variant for variant, (at, _) in table.items()}
    current = table["Current"][0]
    refused = {at: name for name, at in data["unsupported"]}

    def decide(request, seen, older_allowed):
        kind, protocol = run(request)
        if kind == "auto":
            if seen is None or seen == current:
                return (True, ("Native",))
            variant = by_number.get(seen)
            if older_allowed and variant and variant != "Current":
                return (True, ("Translate", variant))
            return (False, ("Native",))
        if kind == "blank":
            return (False, ("Refusal", "Blank"))
        if kind in ("unknown", "unsupported"):
            which = "Unsupported" if kind == "unsupported" else "Unknown"
            return (False, ("Refusal", which))
        if kind == "native":
            if seen is None or seen == current:
                return (True, ("Native",))
            return (False, ("Mismatch", None, seen))
        if kind == "pin":
            variant = by_number[protocol]
            if seen is None or seen == protocol:
                return (True, ("Translate", variant))
            return (False, ("Mismatch", variant, seen))
        raise AssertionError(kind)

    return decide


def rust_verdict_table(source):
    """The rows of the module's own ``VERDICTS`` table."""
    block = re.search(r"const VERDICTS: \[\(&str, Option<i32>, bool, bool, Action\); (\d+)\] = \["
                      r"(.*?)\n    \];", source, re.S)
    if not block:
        return None, None
    rows = []
    for line in block.group(2).splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        found = re.match(r'\("(?P<req>[^"]*)", (?P<seen>None|Some\(\d+\)), (?P<older>true|false), '
                         r'(?P<offered>true|false), (?P<action>.+)\),$', line)
        if not found:
            return int(block.group(1)), None
        rows.append((found.group("req"),
                     None if found.group("seen") == "None" else int(found.group("seen")[5:-1]),
                     found.group("older") == "true", found.group("offered") == "true",
                     found.group("action")))
    return int(block.group(1)), rows


def section_module(table):
    print("\nmodule: the restored selection (crates/horizon-client/src/net/version_select.rs)")
    if not MODULE.is_file():
        blocked.append("version_select.rs is not in this tree: apply the patch to check it")
        print("  BLOCKED  not applied")
        return None
    data = rust_registers()
    check(data["env"] == "HORIZON_SERVER_VERSION", "reads HORIZON_SERVER_VERSION", data["env"])
    older = sorted(at for at, _ in table.values() if at != table["Current"][0])
    grouped = sorted(table[variant][0] for variant, _ in data["releases"])
    check(grouped == older, "the release list covers the admitted older table exactly",
          f"{len(grouped)} protocol groups")
    for variant, names in data["releases"]:
        check(table[variant][1] in names, f"{variant} names its own release",
              f"{table[variant][1]} in {names}")
    check(all(at not in {row[0] for row in table.values()} for _, at in data["unsupported"]),
          "unsupported releases are disjoint from the table", str(data["unsupported"]))
    check(all(at in older for at in data["tested"]), "nothing is claimed proven by mistake",
          f"{len(data['tested'])} proven")
    for name in ("the_verdict_table_decides_every_mode", "the_list_and_the_join_read_one_verdict",
                 "an_auto_rule_never_stops_a_connection",
                 "native_allows_this_builds_protocol_only",
                 "a_pin_translates_the_release_it_names_only",
                 "an_unsupported_request_refuses_before_connecting",
                 "a_mismatch_names_both_sides", "a_refusal_is_not_a_fallback",
                 "every_table_release_is_selected_by_name_and_number",
                 "a_shared_protocol_selects_one_translation_whatever_it_is_named",
                 "the_release_names_cover_the_table", "a_release_with_no_translation_is_refused",
                 "an_unrecognized_request_names_nothing", "asking_for_this_build_selects_nothing",
                 "only_proven_releases_are_advertised", "a_refusal_is_reported",
                 # the state layer the multiplayer menu's page is built on (T-0005-R2)
                 "the_page_starts_on_the_rule_this_tree_had",
                 "a_press_remembers_the_choice_without_the_environment",
                 "the_stored_choice_is_the_protocol_the_join_speaks",
                 "reset_hands_the_decision_back_to_the_variable",
                 "the_page_refuses_to_store_a_refusal", "every_row_asks_for_what_it_shows",
                 "the_page_lists_only_releases_the_table_translates",
                 "a_denial_says_which_knob_asked_for_it",
                 # the settings line that saves it (T-0005-R3)
                 "a_saved_line_round_trips_and_names_the_setting",
                 "a_file_with_no_line_keeps_the_old_answers",
                 "a_line_the_rule_refuses_is_not_stored_or_saved",
                 "a_press_over_a_saved_line_is_the_one_that_saves",
                 "reset_takes_the_line_out_and_leaves_other_hands_lines",
                 "the_key_is_this_stores_and_no_other"):
        check(f"fn {name}()" in data["source"], f"test {name}")
    marker = data["body"].find("const RELEASES")
    logic = data["body"][data["body"].index("\n];", marker) + 3:]
    stray = re.findall(r"\b7\d\d\b", logic)
    check(not stray, "no protocol number outside the registers", str(stray[:4]))
    check("pub fn verdict" in data["body"] and "pub offered" in data["body"],
          "one verdict type answers both callers", "offered + action")
    selectable = fn_body(data["body"], "fn selectable_versions()")
    selection = fn_body(data["body"], "fn selectable_protocol(protocol: i32)")
    parser = fn_body(data["body"], "pub fn classify(text: &str)")
    check("ServerVersion::ALL.into_iter().filter(|v| v.transport_admitted())" in selectable
          and "selectable_versions().find(|v| v.protocol() == protocol)" in selection,
          "selector derives its table from transport admission", "one filter for recognition")
    check("version.transport_admitted() && names.iter().any(|name| *name == head)" in parser
          and "match selectable_protocol(protocol)" in parser,
          "named and numeric choices respect admission", "not every recognized variant")
    run = classify(data, table)
    bad = [(text, run(text), (kind, at)) for text, kind, at in CASES if run(text) != (kind, at)]
    for text, got, want in bad:
        print(f"        {text!r}: mirrored {got}, expected {want}")
    check(not bad, f"the mirror agrees with all {len(CASES)} classify expectations",
          f"{len(bad)} differ")
    return data


def section_rule(data, table):
    print("\nrule: one verdict for the list and the join")
    if data is None:
        print("  BLOCKED  no module to check")
        return
    decide = verdict(data, table)
    declared, rows = rust_verdict_table(data["source"])
    check(rows is not None, "the module's VERDICTS table parsed",
          f"{len(rows) if rows else 0} of {declared} rows")
    if rows:
        check(len(rows) == declared, "the table holds what it declares",
              f"{len(rows)} rows, declared {declared}")
        unmatched = []
        for request, seen, older_allowed, offered, action in rows:
            expect = None
            for pattern, build in ACTIONS:
                found = re.match(pattern, action)
                if found:
                    expect = build(found, data)
                    break
            if expect is None:
                unmatched.append(f"{request!r}: unparsed expectation {action}")
                continue
            got_offered, got_action = decide(request, seen, older_allowed)
            if (got_offered, got_action) != (offered, expect):
                unmatched.append(f"{request!r} with {seen} older={older_allowed}: mirrored "
                                 f"{(got_offered, got_action)}, table says {(offered, expect)}")
        for line in unmatched[:6]:
            print(f"        {line}")
        check(not unmatched, f"the mirror reproduces the verdict table", f"{len(unmatched)} rows off")
    # The invariants, over the whole matrix rather than the sampled rows.
    requests = ["", "   ", "auto", "native", "26.2", "776", "1.20.2", "26.4", "778", "junk", "763"]
    seen = [None] + list(range(760, 782))
    auto_bad, split_bad, offered_bad = [], [], []
    for request in requests:
        for number in seen:
            for older_allowed in (False, True):
                got_offered, got_action = decide(request, number, older_allowed)
                aborted = got_action[0] in ("Mismatch", "Refusal")
                if request == "auto" and aborted:
                    auto_bad.append((request, number, older_allowed))
                if aborted and got_offered:
                    offered_bad.append((request, number, older_allowed))
                if request not in ("", "auto") and got_offered != (not aborted):
                    split_bad.append((request, number, older_allowed))
    check(not auto_bad, "the automatic rule never stops a connection", str(auto_bad[:3]))
    check(not offered_bad, "an aborted verdict is never offered", str(offered_bad[:3]))
    check(not split_bad, "a selection offers exactly what it will speak", str(split_bad[:3]))
    # Where the archived design would have connected anyway.
    for request, number, label in [("26.4", CURRENT, "26.4 selected, 26.3 server"),
                                   ("26.4", None, "26.4 selected, no ping answer"),
                                   ("26.2", CURRENT, "26.2 selected, 26.3 server"),
                                   ("native", 776, "native selected, 26.2 server"),
                                   ("junk", CURRENT, "unusable value, 26.3 server")]:
        offered, action = decide(request, number, True)
        check(not offered and action[0] in ("Mismatch", "Refusal"), f"no fallback: {label}",
              str(action))
    # The shape of the rule, asserted on the source: a silent fallback is a deleted guard, and
    # these greps are what notice it before a stand with cargo does.
    body = data["body"]
    check("Decision::Refused(refusal) => stop(Denial::Refusal" in body,
          "a refused request stops", "no arm offers or speaks anything else")
    check("Some(seen) if seen != version.protocol()" in body,
          "a pin is checked against the report", "no translating past a contradiction")
    check("Some(seen) if seen != ServerVersion::Current.protocol()" in body,
          "native is checked against the report", "no negotiating behind the request")
    automatic = fn_body(body, "fn auto(seen: Option<i32>, older_allowed: bool)")
    decisions = fn_body(body, "pub fn verdict(decision: &Decision")
    check("match selectable_protocol(seen)" in automatic and "Some(version) if older_allowed =>" in automatic,
          "the automatic rule still needs its switch and admission", "both gates")
    check("Decision::Pin(version) if selectable_protocol(version.protocol()) != Some(*version)" in decisions
          and "stop(Denial::Refusal(Refusal::Unknown(version.protocol().to_string())))" in decisions,
          "a recognized but barred direct pin is refused", "before a translation is chosen")
    for request in ("763", "1.20.1", "1.20"):
        for number in (None, 763, 764, CURRENT):
            for older_allowed in (False, True):
                offered, action = decide(request, number, older_allowed)
                check(not offered and action == ("Refusal", "Unknown"),
                      f"candidate choice {request!r} refused (seen={number}, older={older_allowed})")
    for older_allowed in (False, True):
        check(decide("auto", 763, older_allowed) == (False, ("Native",)),
              "auto does not offer 763", f"older_allowed={older_allowed}; existing native fallback")
    # The wiring: one function, two callers, and the reason is shown.
    join = read(JOIN)
    listing = read(LIST)
    check("version_select::verdict(" in join and "version_select::verdict(" in listing,
          "both callers ask the same function", "net.rs + multiplayer.rs")
    check("version_select::Action::Abort(denial) => Err((denial, origin))" in join,
          "the join turns a denial into a stop", "Ok/Err, not a silent None")
    check("version_select::selected_with_origin()" in join and
          "pub fn selected_with_origin" in body,
          "the join reads the request and its origin in one step", "no second read to disagree")
    check("denial.reason_for(address, origin)" in join and "Reason::plain" in join,
          "the join shows the refusal, naming the knob that asked",
          "Reason::plain(denial.reason_for(address, origin))")
    check(".offered" in listing, "the list reads only the offered flag")
    check("protocol == i64::from(horizon_protocol::PROTOCOL_VERSION)" not in listing,
          "the list dropped its own copy of the rule", "no OR left beside the verdict")
    check("older_servers_enabled()\n" not in listing.replace(" ", "") or
          "older_servers_enabled()," in listing,
          "the list passes the switch in, rather than OR-ing it", "one input, not two rules")
    for text in ("HORIZON_OLDER_SERVERS", "incompatible", "does not support"):
        check(text in read(ROOT / "docs/native-client.md"), f"docs state {text!r}")
    docs = read(ROOT / "docs/native-client.md")
    for text in ("serverVersion", "horizon-extras.txt", "dropped\nas unreadable"):
        check(text in docs, f"docs name the saved line ({text!r})")



# ------------------------------------------------------------------------------------- screen
def fn_body(source, signature):
    """The text of one function, from its signature to the brace that closes it. String literals
    are emptied first, so a `{}` inside a format string cannot throw the count off. Returns "" when
    the signature is not there."""
    at = source.find(signature)
    if at < 0:
        return ""
    blanked = re.sub(r'"(?:[^"\\]|\\.)*"', '""', source[at:])
    start = blanked.find("{")
    if start < 0:
        return ""
    depth = 0
    for pos in range(start, len(blanked)):
        if blanked[pos] == "{":
            depth += 1
        elif blanked[pos] == "}":
            depth -= 1
            if depth == 0:
                return blanked[start + 1:pos]
    return ""


def parse_screen():
    """The R2 page's own constants, read out of multiplayer.rs rather than assumed."""
    source = read(LIST)
    names = {}
    for name in ("VERSION_ROW_HEIGHT", "VERSION_DONE", "VERSION_RESET", "VERSION_OPEN",
                 "HEADER", "FOOTER", "ROW_WIDTH"):
        found = re.search(rf"(?:const|pub const) {name}: [^\n]*? = ([\d.]+)", source)
        if found:
            names[name] = float(found.group(1))
    return dict(source=source, **names)


def state_layer(data, table):
    """Python's copy of the R2 state layer: the store, its precedence, and the page's rows."""
    older = [variant for variant, _ in data["releases"]]  # RELEASES lists them newest first
    current = table["Current"][0]
    run = classify(data, table)

    def decision_of(text):
        kind, at = run(text)
        if kind == "auto":
            return ("Auto",)
        if kind == "native":
            return ("Native",)
        if kind == "pin":
            return ("Pin", at)
        if kind == "unsupported":
            return ("Refused", "Unsupported", at)
        return ("Refused", kind.capitalize())

    def store(held, text):
        """`set_chosen`: a request that ends in a refusal is not stored."""
        if decision_of(text)[0] == "Refused":
            return held, False
        return text, True

    def pick(held, env_text):
        if held is not None:
            return decision_of(held), ("Menu" if held is not None else "Env")
        if env_text is not None:
            return decision_of(env_text), "Env"
        return ("Auto",), "Env"

    def rows(held, env_text):
        made = [("Auto",), ("Native",)]
        made += [("Release", variant, table[variant][0], table[variant][0] in data["tested"])
                 for variant in older]
        want, _ = pick(held, env_text)
        if want[0] == "Refused":
            made.append(("Refused", want))
        return made

    def agrees(row, want):
        if row[0] == "Auto":
            return want == ("Auto",)
        if row[0] == "Native":
            return want == ("Native",)
        if row[0] == "Release":
            return want == ("Pin", row[2])
        return want == row[1]

    def marked(held, env_text):
        want, _ = pick(held, env_text)
        for at, row in enumerate(rows(held, env_text)):
            if agrees(row, want):
                return at
        return None

    return dict(older=older, current=current, decision_of=decision_of, store=store, pick=pick,
                rows=rows, marked=marked, agrees=agrees)


def section_screen(data, table):
    print("\nscreen: the multiplayer menu's Server Version page")
    if data is None:
        print("  BLOCKED  no module to build a page on")
        return
    page = parse_screen()
    if not page["source"]:
        blocked.append("multiplayer.rs is not in this tree")
        print("  BLOCKED  no server list to check")
        return
    state = state_layer(data, table)
    body, source, join = data["body"], page["source"], read(JOIN)

    # --- the state layer, mirrored
    check(state["pick"](None, None) == (("Auto",), "Env"),
          "nothing set anywhere is the automatic rule", "the default is unchanged")
    check(state["pick"]("auto", "native")[0] == ("Auto",),
          "the menu can restore the default over the variable", "an explicit auto")
    check(state["marked"](None, None) == 0,
          "the page opens marked on its first row", "the rule this tree already had")
    held, ok = state["store"](None, "26.2")
    check(ok and held == "26.2", "a press stores its release", str(held))
    check(state["pick"](held, "native") == (("Pin", 776), "Menu"),
          "the menu's choice outranks the variable", "26.2 over native")
    check(state["pick"](None, "native") == (("Native",), "Env"),
          "reset hands the decision back to the variable", "the stored choice is not sticky")
    refused_texts = [text for text, kind, _ in CASES if kind in ("unsupported", "blank", "unknown")]
    leaked = [text for text in refused_texts if state["store"]("auto", text)[1]]
    check(not leaked, "the page cannot store a request it would refuse", str(leaked[:3]))
    check(all(state["store"](None, text)[0] is None for text in refused_texts),
          "a refused press leaves the choice as it was", "no half-written state")
    rows0 = state["rows"](None, None)
    misplaced = []
    for at, row in enumerate(rows0):
        text = (data["auto"] if row[0] == "Auto" else data["native"][0] if row[0] == "Native"
                else table[row[1]][1])
        held, ok = state["store"](None, text)
        if not ok or state["marked"](held, None) != at:
            misplaced.append((at, row[0], state["marked"](held, None)))
    check(not misplaced, "pressing a row marks that row and only that row", str(misplaced[:3]))
    promises = []
    for row in rows0:
        if row[0] != "Release":
            continue
        text = table[row[1]][1]
        for seen in [None] + list(range(760, 782)):
            for older_allowed in (False, True):
                offered, action = verdict(data, table)(text, seen, older_allowed)
                if action[0] == "Translate" and seen not in (None, row[2]):
                    promises.append((text, seen, "translated for another protocol"))
                elif action[0] in ("Mismatch", "Refusal") and offered:
                    promises.append((text, seen, "offered a connection it stops"))
                elif seen == row[2] and (action[0] != "Translate" or not offered):
                    promises.append((text, seen, "its own protocol was not offered"))
    check(not promises, "a marked row speaks its own protocol, or stops honestly",
          str(promises[:3]))
    rows = rows0
    check(len(rows) == 2 + len(state["older"]),
          "one row per release the table translates, plus the two rules", f"{len(rows)} rows")
    protocols = [row[2] for row in rows if row[0] == "Release"]
    check(all(764 <= at <= 776 for at in protocols), "every row speaks a protocol in the table",
          f"{min(protocols)}..{max(protocols)}")
    check(778 not in protocols and 777 not in protocols,
          "no row for an unsupported release or this build's own", str(sorted(protocols)))
    check(sum(1 for row in rows if row[0] == "Native") == 1,
          "this build's protocol is one row, not two", "Native covers 777")
    unproven = [row[2] for row in rows if row[0] == "Release" and not row[3]]
    check(sorted(unproven) == sorted(at for at in protocols if at not in data["tested"]),
          "a row without a proof is marked unproven, not hidden", f"{len(unproven)} unproven")
    bad_round = []
    for row in rows:
        if row[0] in ("Auto", "Native"):
            text = data["auto"] if row[0] == "Auto" else data["native"][0]
            want = ("Auto",) if row[0] == "Auto" else ("Native",)
        elif row[0] == "Release":
            text, want = table[row[1]][1], ("Pin", row[2])
        else:
            continue
        if state["decision_of"](text) != want:
            bad_round.append((row[0], text, state["decision_of"](text)))
    check(not bad_round, "each row's request classifies back to the row", str(bad_round[:3]))
    with_refusal = state["rows"](None, "26.4")
    check(with_refusal[:len(rows)] == rows, "a refusal is added without moving the other rows",
          f"{len(with_refusal)} rows")
    check(with_refusal[-1][0] == "Refused" and state["marked"](None, "26.4") == len(rows),
          "a refusal is the last row, and it is the one marked", "shown, not selected")
    check(all(not row[3] for row in with_refusal if row[0] == "Release"),
          "no release is offered as proven without a proof", f"{len(data['tested'])} proven")
    check(763 not in protocols, "no selectable row is made for 763", "candidate remains gated")
    for request in ("763", "1.20.1", "1.20"):
        held, accepted = state["store"]("auto", request)
        shown = state["rows"](None, request)
        check(not accepted and held == "auto" and shown[-1][0] == "Refused"
              and state["marked"](None, request) == len(rows),
              f"candidate {request!r} cannot be stored or selected", "only a refusal row is shown")

    # --- the wording a denial takes from its origin
    label = re.search(r"    pub fn label\(&self\) -> &'static str \{(.*?)\n    \}", body, re.S)
    origins = re.findall(r"Self::(Menu|Env|Settings) => ([A-Z]+),", label.group(1)) if label else []
    check(sorted(origins) == [("Env", "ENV"), ("Menu", "MENU"), ("Settings", "SAVED")],
          "an origin names the variable, the page or the file, never two of them", str(origins))
    who = dict(origins).get("Menu")
    named = re.search(rf"pub const MENU: &str = {QUOTES};", body)
    check(named is not None and named.group(1) not in ("", data["env"]),
          "the page has a name of its own to be quoted by", named.group(1) if named else "")
    reason = re.search(r"pub fn reason_for\(&self, address: &str, origin: Origin\) -> String \{(.*?)"
                       r"\n    \}\n", body, re.S)
    check(reason is not None, "the denial builder reads the origin", "reason_for(address, origin)")
    if reason:
        text = reason.group(1)
        arms = re.findall(r'format!\(\s*\n?\s*"{(.*?)}', text)
        check(text.count("format!(") == 4 and text.count("{who}") >= 4,
              "every reason names who asked for it", f"{text.count('{who}')} of 4 arms")
        check(all("incompatible" in line for line in text.split("format!(")[1:]),
              "every reason stays a reason not to retry", "contains incompatible")
        check("HORIZON_SERVER_VERSION" not in text,
              "the wording does not hard-code the variable", "it comes from the origin")
        check('"Clear the setting"' in text and '"Pick Automatic"' in text
              and '"Press Reset"' in text,
              "each origin is told what it can actually do",
              "clear a variable, pick a row, press Reset")
    check("pub fn reason(&self, address: &str) -> String {\n        self.reason_for(address, Origin::Env)"
          in body, "the environment wording is the one R1 tested", "reason delegates")
    report = re.search(r"fn report\(origin: Origin, text: &str, decision: &Decision\) -> Option"
                       r"<String> \{(.*?)\n\}", body, re.S)
    check(report is not None and "origin.label()" in report.group(1),
          "a log line says where a request came from", "no env blamed for a click")

    # --- the page reads the one rule and the one geometry
    variant = re.search(r"    Version \{\n(.*?)\n    \},", source, re.S)
    fields = [line for line in (variant.group(1).splitlines() if variant else []) if line.strip()]
    check(variant is not None and len(fields) == 1
          and "crate::ui::Scroll" in fields[0] and "selected" not in fields[0],
          "the page stores no second copy of the choice",
          f"{len(fields)} field: {fields[0].strip() if fields else 'none'}")
    check('Self::Version { .. } => "server_version"' in source, "the page has its own screen id",
          "a hook's contract")
    check('get("horizon.multiplayer.version.title", "Server Version")' in source,
          "the page narrates itself by name")
    for name in ("buttons", "draw", "click", "confirm", "wheel", "drag", "release", "arrow"):
        found = re.search(rf"^    (?:pub )?fn {name}\(", source, re.M)
        check(found is not None, f"the page handles {name}", "a method of the screen")
    check(source.count("crate::net::version_select::menu()") >= 4,
          "the rows come from the module, not from the screen", f"{source.count('crate::net::version_select::menu()')} calls")
    check(source.count("crate::net::version_select::selected_row(") >= 3,
          "the marked row is read from the request in force", "not remembered by the screen")
    drawn = fn_body(source, "pub fn draw(")
    pressed = fn_body(source, "pub fn click(")
    check("version_row_at(" in drawn and "version_row_at(" in pressed,
          "one geometry for drawing and for hits", "the list's lesson, applied to the page")
    check(drawn.count("version_area(") == 1 and pressed.count("version_area(") <= 1,
          "the page's rows come from one area function", "no second layout")
    check("crate::net::version_select::set_chosen(text)" in source
          and "crate::net::version_select::clear_chosen()" in source,
          "a press stores, Reset forgets", "through the module only")
    # The state layer's own shape: the mirror above says what the code must do, these greps are
    # what notice when the code stops doing it.
    resolver = fn_body(body, "fn request()")
    check("if let Some((origin, text)) = choice()" in resolver
          and resolver.find("choice()") < resolver.find("std::env::var(ENV)")
          and "(origin, Some(text))" in resolver,
          "the remembered choice is read before the variable", "precedence, not a merge")
    setter = fn_body(body, "pub fn set_chosen(text: &str) -> Result<(), Refusal>")
    gate = fn_body(body, "fn remember(origin: Origin, text: &str)")
    check("remember(Origin::Menu, text)" in setter
          and "Decision::Refused(refusal)" in gate and "return Err(refusal)" in gate,
          "a refused request is not stored by either knob", "one gate, two callers")
    eraser = fn_body(body, "pub fn clear_chosen()")
    clears = eraser.find(".take()")
    check(clears >= 0 and "CHOSEN" in eraser[:clears] and "return" not in eraser[:clears],
          "clear_chosen forgets the stored text", "the write happens before any early way out")
    listed = fn_body(body, "pub fn menu() -> Vec<Entry>")
    check(listed.count("rows.push(") == 1
          and "if let Decision::Refused(refusal) = selection()" in listed,
          "a refusal row is added only while one is in force", "no release invented for the page")
    check("selectable_versions()" in listed and "ServerVersion::Current" in listed,
          "the rows are derived from the admitted table", "through the shared transport filter")
    for name in ("known", "advertised"):
        entries = fn_body(body, f"pub fn {name}()")
        check("selectable_versions()" in entries and "ServerVersion::ALL" not in entries,
              f"{name} uses the shared admitted table", "no candidate disclosure as selectable")
    joint = fn_body(body, "pub fn selected_with_origin() -> (Decision, Origin)")
    check(joint.count("request()") == 1 and "report(origin, &text, &decision)" in joint,
          "one read answers the join and its reason", "no second look at the store")
    check("crate::net::version_select::chosen().is_some()" in source,
          "Reset is offered only when there is a choice to undo")
    page_code = source[source.index("fn version_area("):source.index("/// SelectableEntry's hover areas")]
    stray = re.findall(r"\b7\d\d\b", re.sub(r"^\s*///.*$", "", page_code, flags=re.M))
    check(not stray, "the page names no protocol itself", str(stray[:4]))
    check("all(vec![" not in page_code, "the page lists no release of its own")
    # the invariant the whole task is about: the environment is an input, never an output
    for text, name in ((body, "version_select.rs"), (source, "multiplayer.rs"), (join, "net.rs")):
        code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("//"))
        check("set_var" not in code, f"{name} never writes the environment",
              "state, not a variable")
    check("static CHOSEN: Mutex<Option<(Origin, String)>>" in body,
          "the choice is held behind a lock, with the knob that made it",
          "a render-thread write, a network-thread read")
    # the server list's footer, and the button that opens the page
    check(page.get("VERSION_OPEN") is not None and page.get("VERSION_DONE") is not None
          and page.get("VERSION_RESET") is not None,
          "the page's buttons have their own ids",
          f"open {page.get('VERSION_OPEN')}, done {page.get('VERSION_DONE')}, reset {page.get('VERSION_RESET')}")
    listed = source.index("fn buttons(")
    listed = source.index("Self::List {", listed)
    arm = source[listed:source.index("Self::Edit {", listed)]
    check(arm.count("74.0,") == 8 and "100.0," not in arm,
          "the footer's two rows share one 74-pixel grid",
          f"{arm.count('74.0,')} buttons of 74 wide")
    check("VERSION_OPEN," in arm and "&version_button_label()," in arm,
          "the fourth button of the first row opens the page and names the request")
    for name in ("the_version_page_leaves_and_forgives", "a_press_of_a_version_row_selects_that_protocol",
                 "the_pads_arrows_walk_the_version_rows", "the_version_rows_line_up",
                 "the_server_list_opens_the_version_page_on_its_default"):
        check(f"fn {name}()" in source, f"test {name}")
    for text in ("Server Version", "not tested on a vanilla server"):
        check(text in read(ROOT / "docs/native-client.md"), f"docs state {text!r}")

    # what A10 has to translate: a key and the English it falls back to, however the call is
    # wrapped (get_or, get, or the page's own translation() helper).
    every = dict(re.findall(rf'"(horizon[\w.]{{1,60}})",\s*\n?\s*{QUOTES}', source))
    keys = {key: english for key, english in every.items() if ".version." in key}
    asked = {
        "horizon.multiplayer.version.title", "horizon.multiplayer.version.note",
        "horizon.multiplayer.version.button", "horizon.multiplayer.version.reset",
        "horizon.multiplayer.version.current", "horizon.multiplayer.version.auto",
        "horizon.multiplayer.version.auto.short", "horizon.multiplayer.version.auto.note",
        "horizon.multiplayer.version.native", "horizon.multiplayer.version.native.note",
        "horizon.multiplayer.version.proven.note", "horizon.multiplayer.version.unproven.note",
        "horizon.multiplayer.version.unknown", "horizon.multiplayer.version.refused.short",
        "horizon.multiplayer.version.refused.note",
        "horizon.multiplayer.version.unsupported.note",
    }
    check(set(keys) == asked, "the page asks for its words through the translation layer",
          f"{len(keys)} new keys, {len(set(keys) ^ asked)} differing")
    check(not (set(every) - set(keys) - {"horizon.multiplayer.join",
                                         "horizon.multiplayer.join_friend",
                                         "horizon.multiplayer.invite_code",
                                         "horizon.multiplayer.relay",
                                         "horizon.multiplayer.cancel_reconnecting"}),
          "no other new key slipped in", str(sorted(set(every) - set(keys))))
    print("  strings for A10 (key = English):")
    for key in sorted(keys):
        print(f"    {key} = {keys[key]}")
    reused = sorted(set(re.findall(r'"(gui\.done|selectServer[\.\w]*|multiplayer[\.\w]*)"', source))
                    - set(keys))
    print(f"  vanilla keys the page reuses (nothing to add): {', '.join(reused[:6])}")
    for key in keys:
        check(key not in read(ROOT / "assets/minecraft/lang/en_us.json"),
              f"{key} is not in a lang file (A10 adds it)", "untouched here")
    # The reason text is not a lang key: R1 shows it as plain text, and the page's name is what
    # makes it readable, so both wordings are listed for A10 to see.
    reason_text = reason.group(1) if reason else ""
    arms = reason_text.split("format!(")[1:]
    check(len(arms) == 4 and all("{who}" in arm and "incompatible" in arm for arm in arms),
          "the four denial wordings name who asked and why it stops", f"{len(arms)} arms")



# ------------------------------------------------------------------------------------ harness
def section_harness():
    print("\nharness: what a real join would take on this machine")
    java = HERE / "jdk25/bin/java"
    jars = sorted(p.parent.name for p in HERE.glob("*/server.jar"))
    for ok, label in ((java.is_file(), f"{java.relative_to(ROOT)} is present"),
                      ((HERE / "version_manifest.json").is_file(),
                       "version_manifest.json is present"),
                      (bool(jars), "a vanilla server.jar has been fetched")):
        if not ok:
            blocked.append(label)
        print(f"  {'ok  ' if ok else 'absent'}  {label}"
              + (f" ({', '.join(jars)})" if jars and label.endswith("server.jar") else ""))
    print(f"  {'ok  ' if shutil.which('cargo') else 'absent'}  cargo is on PATH")
    if not shutil.which("cargo"):
        blocked.append("cargo: the Rust module cannot be compiled or tested here")
    if blocked:
        print("\nBLOCKED " + "; ".join(dict.fromkeys(blocked)))
    print("\nto reproduce a join once those are in place, from the repo root:")
    print("  python3 tools/starling-092/preview-java-versions/fetch.py 1.20.2 1.21.8 26.1.2 26.2")
    print("  python3 tools/starling-092/preview-java-versions/run_local.py 26.2 "
          "cargo run -p horizon-protocol --example protocol_probe -- 127.0.0.1:@PORT@ 6")
    print("  HORIZON_SERVER_VERSION=26.2 cargo test -p horizon-client version_select")


# ---------------------------------------------------------------------------- compile blockers
NON_COPY = ("decision", "verdict", "denial", "refusal", "shown", "rows", "entry", "made",
            "action", "text", "line", "after", "held", "saved", "said", "menu_said", "env",
            "want", "got")


def blank_strings(text):
    """String literals emptied, so a word inside a message cannot answer for the code."""
    return re.sub(r'"(?:[^"\\\n]|\\.)*"', '""', text)


def section_compile(data):
    """Two errors a real build found on the isolated module (E0425, E0382), grepped for everywhere.

    Neither is a style point: the first does not compile, the second moves a value the test still
    needs. Both are shapes rather than types, so both are checkable statically, and both are checked
    over the whole module and over the page rather than only over the two lines that were fixed.
    """
    print("\ncompile: shapes a real rustc would reject")
    texts = {"version_select.rs": read(MODULE)}
    if LIST.is_file():
        texts["multiplayer.rs"] = read(LIST)
    for name, source in texts.items():
        code = blank_strings(source)

        # E0425: the else block of a let-else cannot name what its own pattern binds.
        bad = []
        # Only a real let-else: an init without braces (`if a { b } else { c }` is an expression)
        # and an else block that diverges, which is what the statement form requires.
        for found in re.finditer(r"let\s+([^\n=]+?)\s*=\s*([^{}\n;]+?)\s+else\s*\{", code):
            bound = set(re.findall(r"\b([a-z_][a-z0-9_]*)\b", found.group(1)))
            bound -= {"let", "mut", "self"}
            depth, at, out = 0, found.end() - 1, []
            while at < len(code):
                out.append(code[at])
                depth += code[at] == "{"
                depth -= code[at] == "}"
                if depth == 0:
                    break
                at += 1
            block = "".join(out)
            if not re.search(r"\b(return|continue|break|panic!)\b", block):
                continue
            hit = sorted(v for v in bound if re.search(rf"\b{re.escape(v)}\b", block))
            if hit:
                bad.append((name, code[:found.start()].count("\n") + 1, hit))
        check(not bad, f"{name}: no let-else reads a binding of its own pattern", str(bad[:2]))
        check("let (origin, Some(" not in code,
              f"{name}: the join reads the pair, then unwraps the text", "two steps")

        # E0382: a tuple assert consumes a local the test uses again below it.
        moved = []
        for found in re.finditer(r"assert_eq!\(\(\s*([^)]*?)\s*\)\s*,", code):
            for var in (v.strip() for v in found.group(1).split(",")):
                if var not in NON_COPY:
                    continue
                rest = code[found.end():]
                stops = [x for x in (rest.find("\n    }"), rest.find("\n}")) if x >= 0]
                tail = rest[:min(stops)] if stops else rest
                if re.search(rf"\b{re.escape(var)}\b", tail):
                    moved.append((name, code[:found.start()].count("\n") + 1, var))
        check(not moved, f"{name}: no assert moves a value the test still needs", str(moved[:2]))
    module = read(MODULE)
    check("let (origin, text) = request();" in module and "let Some(text) = text else" in module,
          "the fixed reader is the shape the build accepted", "origin first, text second")
    check("assert_eq!((&decision, origin), (&Decision::Native, Origin::Menu));" in module,
          "the fixed assert compares by reference", "decision stays the test's own")


# ----------------------------------------------------------------------------------- settings
def parse_store():
    """The R3 store's constants and method bodies, read out of the module rather than assumed."""
    source = read(MODULE)
    names = {}
    for name in ("SETTING_FILE", "SETTING_KEY", "SAVED"):
        found = re.search(rf"(?:const|pub const) {name}: &str = {QUOTES};", source)
        names[name] = found.group(1) if found else None
    methods = {}
    at = source.find("impl horizon_hooks::settings::Store for Setting {")
    block = fn_body(source, "impl horizon_hooks::settings::Store for Setting {") if at >= 0 else ""
    for name in ("file", "owns", "load", "save", "is_default"):
        methods[name] = fn_body(block, f"fn {name}(")
    names["source"] = source
    names["impl"] = block
    names["methods"] = methods
    names["remember"] = fn_body(source, "fn remember(origin: Origin, text: &str)")
    names["chosen"] = fn_body(source, "pub fn chosen() -> Option<String>")
    names["cleared"] = fn_body(source, "pub fn clear_chosen()")
    names["set"] = fn_body(source, "pub fn set_chosen(text: &str)")
    names["request"] = fn_body(source, "fn request() -> (Origin, Option<String>)")
    return names


def store_layer(state, names):
    """Python's copy of the store: the one rule on the way in, one line on the way out."""

    def owns(key):
        return key == names["SETTING_KEY"]

    def load(held, line):
        """`Store::load`, as `load_into` routes a file's line to whoever owns its key."""
        if ":" not in line:
            return held
        key, value = (part.strip() for part in line.split(":", 1))
        if not owns(key):
            return held
        stored, ok = state["store"](held, value)
        return stored if ok else held

    def save(held):
        """`Store::save`: the choice, or nothing."""
        return [] if held is None else [(names["SETTING_KEY"], held)]

    def is_default(held):
        return held is None

    def rewrite(existing, held):
        """The engine's rewrite (`Extras::save` then the stores' lines): ours is replaced, and a
        line no store owns is kept."""
        kept = [line for line in existing.splitlines()
                if line.strip() and not owns(line.split(":", 1)[0].strip())]
        kept += [f"{key}:{value}" for key, value in save(held)]
        return "\n".join(kept) + ("\n" if kept else "")

    return dict(owns=owns, load=load, save=save, is_default=is_default, rewrite=rewrite)


def section_settings(data, table):
    print("\nsettings: the choice's line of the player's settings")
    if data is None:
        print("  BLOCKED  no module to save a choice from")
        return
    names = parse_store()
    if not names["impl"]:
        blocked.append("the module has no settings store")
        print("  BLOCKED  no Store impl in version_select.rs")
        return
    state = state_layer(data, table)
    mirror = store_layer(state, names)
    body, methods = names["source"], names["methods"]

    # --- the file and the key are the platform's, not invented
    engine_file = re.search(rf'pub const FILE: &str = {QUOTES};', read(EXTRAS))
    check(names["SETTING_FILE"] is not None
          and engine_file is not None
          and names["SETTING_FILE"] == engine_file.group(1),
          "the line goes in the file the stores share, not one of its own",
          str(names["SETTING_FILE"]))
    check(names["SETTING_FILE"] == "horizon-extras.txt",
          "and that file is the one the engine already reads", names["SETTING_FILE"] or "")
    check(re.fullmatch(r"[a-z][A-Za-z]*", names["SETTING_KEY"] or "") is not None,
          "the key is named like the file's other keys", names["SETTING_KEY"] or "")
    others = set(re.findall(rf'pub const [A-Z_]+: &str = {QUOTES};', read(PREFS)))
    others |= set(re.findall(rf'const KEY: &str = {QUOTES};', read(DISCORD)))
    others |= set(re.findall(rf'^const [A-Z_]+: &str = {QUOTES};', read(EXTRAS), re.M))
    others = {key for key in others if key != names["SETTING_KEY"]}
    check(names["SETTING_KEY"] not in others, "no other store claims the key",
          f"{len(others)} neighbours checked")
    check(not any(key != names["SETTING_KEY"] and mirror["owns"](key) for key in others),
          "and no neighbour falls under it", ", ".join(sorted(others)[:4]))
    check('key == SETTING_KEY' in methods["owns"], "the whole key, not its start",
          "a key that merely begins like ours is not ours")
    check(not (names["SETTING_KEY"] or "").startswith("horizon."),
          "no dotted key in a camelCase file", names["SETTING_KEY"] or "")

    # --- both directions run the one rule
    check("remember(Origin::Settings, value)" in methods["load"],
          "a loaded line goes through the same rule as a press", "remember(Origin::Settings, value)")
    check("CHOSEN" not in methods["load"] and "= Some(" not in methods["load"],
          "the store writes no state of its own", "only through remember")
    check("classify" in names["remember"] and "Decision::Refused" in names["remember"],
          "the one rule is classify, on the way in from either knob", "refused text is not stored")
    code = read(MODULE).split("\nmod tests")[0]
    writers = re.findall(r"CHOSEN\s[\s\S]{0,140}?=\s*Some\(", code)
    inside = "Some((origin" in names["remember"]
    check(len(writers) == 1 and inside, "one writer of the stored choice, for both knobs",
          f"{len(writers)} site, inside remember: {inside}")
    check("remember(Origin::Menu, text)" in names["set"],
          "a press and a line share the writer, not the wording", "set_chosen -> remember")
    check("log::warn!" in methods["load"], "a dropped line is said out loud", "log::warn")
    check("chosen()" in methods["save"] and methods["save"].count("line(") == 1,
          "one line out, and only of the choice that stands",
          f"{methods['save'].count('line(')} call")
    check("chosen().is_none()" in methods["is_default"],
          "is_default means no choice", "no line, no file")
    check("first_player()" in methods["load"] and "first_player()" in methods["save"],
          "one process, one line: the first player's file owns it", "seat 0")
    check("horizon_hooks::seat() == 0" in fn_body(body, "fn first_player()"),
          "the seat guard is the platform's own", "horizon_hooks::seat")
    check("Origin::Settings" in names["request"] or "choice()" in names["request"],
          "the request in force carries the origin it was stored with", "no second guess")

    # --- the round trip, over every text the rule accepts
    line = lambda text: f"{names['SETTING_KEY']}:{text}"
    texts = [data["auto"], data["native"][0]]
    texts += [table[variant][1] for variant in state["older"]]
    bad = [text for text in texts if mirror["rewrite"]("", mirror["load"](None, line(text)))
           != f"{names['SETTING_KEY']}:{text}\n"]
    check(not bad, "each row's request round-trips through the line", str(bad[:3]))
    refused = [name for name, _ in data["unsupported"]] + ["junk", "778", ""]
    leaked = [text for text in refused if mirror["load"](None, line(text)) is not None]
    check(not leaked, "a refused line stores nothing", str(leaked))
    saved = [text for text in refused if mirror["save"](mirror["load"](None, line(text)))]
    check(not saved, "and saves nothing back", str(saved))
    check(mirror["is_default"](mirror["load"](None, line("26.4"))),
          "an unreadable line leaves the file at its defaults", "no file is made")

    # --- reset, and the lines of others
    held = mirror["load"](None, f"{names['SETTING_KEY']}:26.2")
    check(held == "26.2" and not mirror["is_default"](held), "a read line is a choice", str(held))
    after = mirror["rewrite"]("fps:30\ndiscordPresence:false\n", held)
    check(after.startswith("fps:30") and "discordPresence:false" in after
          and f"{names['SETTING_KEY']}:26.2" in after,
          "the rewrite keeps what it does not own and adds ours", after.replace("\n", "|"))
    gone = mirror["rewrite"](after, None)
    check(gone == "fps:30\ndiscordPresence:false\n",
          "reset drops our line and nobody else's", gone.replace("\n", "|"))
    check(mirror["is_default"](None) and mirror["save"](None) == [],
          "with nothing chosen nothing is saved", "an old file stays as it was")
    dropped = mirror["load"](None, line("26.4"))
    check(dropped is None and state["rows"](None, None) == state["rows"](dropped, None),
          "a dropped line changes no row of the page", f"{len(state['rows'](None, None))} rows")

    # --- registration, where the engine still listens
    hooks = read(PLAYER_HOOKS)
    checks = re.findall(r"settings::register\(&crate::net::VERSION_SETTING\)", hooks)
    check(len(checks) == 1, "the store is registered once", f"{len(checks)} calls")
    check("pub use version_select::SETTING as VERSION_SETTING;" in read(JOIN),
          "the reusable client exports only the settings store", "selector stays private")
    register_body = fn_body(hooks, "pub(crate) fn register()")
    check("super::cosmetics::register()" in register_body
          and "settings::register(&crate::net::VERSION_SETTING)" in register_body,
          "beside the client's other store, in the same place", "cosmetics and this")
    entry = read(ENTRY)
    here = entry.find("game::player_hooks::register()")
    seal = entry.find("horizon_hooks::engine::seal()")
    check(0 <= here < seal, "before the registries seal, so a boot can read the line",
          f"register at {here}, seal at {seal}")
    # Every executable starts through entry::start, so every one of them registers the store.
    starts = [read(ROOT / "crates/horizon-client/src/android_lib.rs"),
              read(ROOT / "crates/horizon-mod-host/src/loading.rs")]
    check(all("entry::start(" in text for text in starts) and here >= 0,
          "the desktop, the launcher's build and the Android activity all reach it",
          "entry::start is where they enter the engine")
    check(f"static STORE: Mutex<()> = Mutex::new(())" in code
          and "pub static SETTING: Setting = Setting" in code
          and "static SETTING: Mutex" not in code,
          "the settings store does not shadow the tests' STORE lock", "STORE locks, SETTING saves")
    check(f"settings::register(&settings::STORE)" in read(REGISTER),
          "the pattern is the one cosmetics already uses", "horizon_hooks::settings::register")
    engine = read(STORES)
    check("fn load(&self, key: &str, value: &str)" in engine
          and "fn save(&self, line: &mut dyn FnMut(&str, &str))" in engine,
          "the trait asks for exactly what the store does", "load and save")
    check("s.owns(key)" in engine and "s.file() == file" in engine,
          "the engine routes by file and whole key, as mirrored", "load_into")
    check("pub fn append(file: &str" in engine and "engine::append(FILE, &mut text)" in read(EXTRAS),
          "the engine rewrites the shared file, so a dropped line leaves", "extras::Extras::save")

    # --- what R3 does not touch
    plain = "\n".join(line for line in body.splitlines()
                      if not line.lstrip().startswith("//"))
    check(re.search(r"set_var\s*\(", plain) is None and "std::fs" not in plain
          and "File::open" not in plain,
          "the module writes no environment and opens no file", "the engine does both")
    check(re.search(r"const TESTED: \[i32; 0\] = \[\]", body) is not None,
          "no proof was added while adding persistence", "TESTED stays empty")
    unsupported = re.search(rf'const UNSUPPORTED: \[\(&str, i32\); 1\] = \[\({QUOTES}, (\d+)\)\]',
                            body)
    check(unsupported is not None and unsupported.group(2) == "778",
          "and no release became supported", unsupported.group(1) if unsupported else "")
    labels = {name: names[name] for name in ("SETTING_FILE", "SETTING_KEY", "SAVED")}
    check(len({labels["SAVED"], "Server Version menu", "HORIZON_SERVER_VERSION"}) == 3,
          "three knobs, three names", str(sorted(labels.values())))
    print(f"  settings line: {labels['SETTING_FILE']} -> {labels['SETTING_KEY']}:<text>, "
          f"quoted in a refusal as {labels['SAVED']!r}")
    lang = {key for key, _ in re.findall(rf'"(horizon[\w.]{{1,60}})",\s*\n?\s*{QUOTES}',
                                         read(LIST)) if ".version." in key}
    check(len(lang) == 16, "no new translation key came with the store", f"{len(lang)} keys")


def main():
    table = section_table()
    section_archive(table)
    data = section_module(table)
    section_rule(data, table)
    section_screen(data, table)
    section_compile(data)
    section_settings(data, table)
    section_harness()
    if data is not None:
        print(f"\nselection: {data['env']} unset -> auto; refused: "
              + ", ".join(f"{name} ({at})" for name, at in data["unsupported"])
              + f"; advertised to users: {len(data['tested'])}")
    print(f"\n{len(failures)} failures")
    for label in failures:
        print(f"  - {label}")
    print("RESULT: " + ("FAIL" if failures else "ok"))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())

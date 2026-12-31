"""Offline v1 contract checks. The receipt model exercises ordering, without persistence."""

import json
import unittest
from pathlib import Path


HERE = Path(__file__).resolve().parent


def read(path):
    def unique_keys(pairs):
        obj = dict(pairs)
        if len(obj) != len(pairs):
            raise ValueError(f"{path}: duplicate JSON key")
        return obj

    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_keys)


SCHEMA = read(HERE / "v1/messages.schema.json")
DEFS = SCHEMA["$defs"]
EXAMPLES = {name: read(HERE / f"examples/{name}.json") for name in ("S1", "S2", "S3")}
RIBBONS = ("material", "candidates", "final")
CASES = {name: read(HERE.parent / f"tests/scenarios/{name}.json") for name in EXAMPLES}


def matches(value, rule):
    """Only implement the vocabulary used by this file's schema, including local refs."""
    if "$ref" in rule:
        ref = rule["$ref"]
        if not ref.startswith("#/$defs/") or len(rule) != 1:
            raise ValueError(rule)
        return matches(value, DEFS[ref.split("/")[-1]])
    if "oneOf" in rule and rule.keys() == {"$schema", "$defs", "oneOf"}:
        return sum(matches(value, branch) for branch in rule["oneOf"]) == 1
    if rule.keys() == {"const"}:
        return type(value) is type(rule["const"]) and value == rule["const"]
    if rule.keys() == {"enum"}:
        return value in rule["enum"]
    if rule.keys() == {"type", "minLength"} and rule["type"] == "string":
        return isinstance(value, str) and len(value) >= rule["minLength"]
    if rule.keys() == {"type", "minimum", "maximum"} and rule["type"] == "integer":
        return type(value) is int and rule["minimum"] <= value <= rule["maximum"]
    if rule.keys() == {"type", "items", "uniqueItems"} and rule["type"] == "array":
        return (isinstance(value, list) and all(matches(v, rule["items"]) for v in value)
                and (not rule["uniqueItems"] or len(set(value)) == len(value)))
    if rule.keys() == {"type", "properties", "required", "additionalProperties"} and rule["type"] == "object":
        fields = rule["properties"]
        return (isinstance(value, dict) and value.keys() >= set(rule["required"])
                and (rule["additionalProperties"] or value.keys() <= fields.keys())
                and all(matches(value[k], fields[k]) for k in value.keys() & fields.keys()))
    raise ValueError(f"Unsupported schema rule {rule}")


def apply_move(state, command):
    """A small S1 oracle for project-scoped command receipts."""
    if isinstance(command, dict) and type(command.get("schema")) is int and command["schema"] != 1:
        return {"schema": 1, "error": "unsupported_schema"}
    if not matches(command, DEFS["Move"]):
        return {"schema": 1, "error": "invalid_command"}
    key = command["command_id"]
    if command["project_id"] != state["project_id"] or command["selection_id"] not in state["selections"]:
        return {"schema": 1, "error": "wrong_context", "command_id": key}
    if key in state["receipts"]:
        original, reply = state["receipts"][key]
        if command == original:
            return reply
        return {"schema": 1, "error": "command_id_conflict", "command_id": key}
    if command["expected_revision"] != state["revision"]:
        return {"schema": 1, "error": "revision_conflict", "command_id": key, "revision": state["revision"]}

    selection = state["selections"][command["selection_id"]]
    item = command["item_id"]
    target = command["target_ribbon_id"]
    if item not in selection or target not in RIBBONS:
        return {"schema": 1, "error": "invalid_command", "command_id": key}
    changed = selection[item] != target
    if changed:
        selection[item] = target
        state["revision"] += 1
    reply = {k: command[k] for k in ("schema", "project_id", "selection_id", "command_id")}
    reply.update(revision=state["revision"], affected_ids=[item] if changed else [])
    state["receipts"][key] = (command, reply)
    return reply


def route(event, view):
    if any(event[k] != view[k] for k in ("project_id", "selection_id", "session_id")):
        return "ignore"
    if event["revision"] <= view["revision"]:
        return "ignore"
    return "refresh" if event["revision"] > view["revision"] + 1 else "apply"


class ContractChecks(unittest.TestCase):
    def test_examples(self):
        for name, kind in (("S1", "Move"), ("S2", "StartLocalRun"), ("S3", "ApproveQuote")):
            with self.subTest(scenario=name):
                cmd, reply = EXAMPLES[name]["command"], EXAMPLES[name]["reply"]
                for value, definition in ((cmd, kind), (reply, "Receipt")):
                    self.assertTrue(matches(value, SCHEMA) and matches(value, DEFS[definition]))
                for key in ("schema", "project_id", "selection_id", "command_id"):
                    self.assertEqual(reply[key], cmd[key])
                self.assertEqual(cmd["schema"], CASES[name]["version"])
                self.assertEqual(reply["revision"], cmd["expected_revision"] + 1)
                self.assertEqual("slot_ids" in reply, name == "S2")
                self.assertEqual("reservation" in reply, name == "S3")

    def test_invalid_messages(self):
        for name, example in EXAMPLES.items():
            cmd, reply = example["command"], example["reply"]
            for field in cmd:
                with self.subTest(scenario=name, missing=field):
                    self.assertFalse(matches({k: v for k, v in cmd.items() if k != field}, SCHEMA))
            for patch in ({"schema": 2}, {"schema": True}, {"operation": "other"},
                          {"selection_id": ""}, {"expected_revision": -1},
                          {"expected_revision": 2**53}, {"expected_revision": False}, {"extra": 1}):
                with self.subTest(scenario=name, patch=patch):
                    self.assertFalse(matches({**cmd, **patch}, SCHEMA))
            self.assertFalse(matches(dict(reply, affected_ids=["06", "06"]), SCHEMA))
        for code in ("source_unavailable", "unsupported_schema"):
            self.assertTrue(matches({"schema": 1, "error": code}, SCHEMA))
        self.assertFalse(matches({"schema": 1, "error": "unknown"}, SCHEMA))

    def test_s1_fragments(self):
        a, b = EXAMPLES["S1"]["fragments"]
        self.assertNotEqual(a["id"], b["id"])
        self.assertEqual(len(CASES["S1"]["overlapTest"]), 2)
        for fragment, bounds in zip((a, b), CASES["S1"]["overlapTest"]):
            self.assertTrue(matches(fragment, DEFS["Fragment"]))
            self.assertEqual(fragment["source_id"], CASES["S1"]["interview"]["source"])
            self.assertEqual([fragment["startMs"], fragment["endMs"]], bounds)
        self.assertLess(a["startMs"], b["startMs"])
        self.assertLess(b["startMs"], a["endMs"])
        self.assertLess(a["endMs"], b["endMs"])

    def test_s1_write_replay_conflicts(self):
        case, cmd = CASES["S1"]["interview"], EXAMPLES["S1"]["command"]
        order = [item["id"] for item in case["items"]]
        selections = {name: dict(zip(order, (RIBBONS[i] for i in indices)))
                      for name, indices in case["selections"].items()}
        state = dict(project_id="city", selections=selections, revision=17, receipts={})
        self.assertEqual(cmd["item_id"], case["move"]["id"])
        self.assertEqual(cmd["selection_id"], case["move"]["selection"])
        self.assertEqual(cmd["target_ribbon_id"], RIBBONS[case["move"]["to"]])
        self.assertEqual(apply_move(state, cmd), EXAMPLES["S1"]["reply"])
        self.assertEqual([i for i in order if selections["teaser"][i] == "final"], case["expected"]["final"])
        self.assertEqual(selections["film"]["06"], RIBBONS[case["expected"]["film06"]])

        recovered = json.loads(json.dumps(state))
        unchanged = json.loads(json.dumps(state))
        self.assertEqual(apply_move(recovered, dict(reversed(cmd.items()))), EXAMPLES["S1"]["reply"])
        for patch, error in (({"item_id": "05"}, "command_id_conflict"),
                             ({"selection_id": "film"}, "command_id_conflict"),
                             ({"command_id": "new"}, "revision_conflict"),
                             ({"project_id": "other"}, "wrong_context")):
            result = apply_move(recovered, {**cmd, **patch})
            self.assertTrue(matches(result, DEFS["Rejection"]))
            self.assertEqual(result["error"], error)
        self.assertEqual(recovered, unchanged)

    def test_s1_unknown_targets_and_noop(self):
        cmd = EXAMPLES["S1"]["command"]
        state = dict(project_id="city", selections={"teaser": {"06": "final"}}, revision=17, receipts={})
        original = json.loads(json.dumps(state))
        for field in ("item_id", "target_ribbon_id"):
            result = apply_move(state, {**cmd, field: "unknown"})
            self.assertEqual(result["error"], "invalid_command")
            self.assertEqual(state, original)
        result = apply_move(state, cmd)
        self.assertTrue(matches(result, DEFS["Receipt"]))
        self.assertEqual(result["affected_ids"], [])
        self.assertEqual(result["revision"], 17)
        self.assertEqual(state["revision"], 17)
        self.assertEqual(state["selections"], original["selections"])
        self.assertEqual(apply_move(state, cmd), result)

    def test_event_routing(self):
        event, reply = EXAMPLES["S1"]["event"], EXAMPLES["S1"]["reply"]
        self.assertTrue(matches(event, SCHEMA) and matches(event, DEFS["Change"]))
        for key in ("project_id", "selection_id", "revision", "affected_ids"):
            self.assertEqual(event[key], reply[key])
        view = dict(project_id="city", selection_id="teaser", session_id="view-1", revision=17)
        self.assertEqual(route(event, view), "apply")
        for field in ("project_id", "selection_id", "session_id"):
            self.assertEqual(route({**event, field: "other"}, view), "ignore")
        self.assertEqual(route(dict(event, revision=17), view), "ignore")
        self.assertEqual(route(dict(event, revision=19), view), "refresh")

    def test_s2_local_run(self):
        case, example = CASES["S2"], EXAMPLES["S2"]
        cmd, reply = example["command"], example["reply"]
        run = next(r for r in case["runs"] if r["id"] == cmd["run_id"])
        self.assertEqual([ref["item"] for ref in run["refs"]], ["A2", "B3"])
        self.assertEqual(cmd["selection_id"], case["expected"]["outputSelection"])
        self.assertEqual(reply["affected_ids"], [run["id"]])
        self.assertEqual(reply["slot_ids"], run["expectedSlots"])

    def test_s3_reservation(self):
        case, example = CASES["S3"], EXAMPLES["S3"]
        double = next(c for c in case["independentCases"] if c["id"] == "double-click")
        reply = example["reply"]
        self.assertEqual(reply["affected_ids"], [example["command"]["approval_id"]])
        self.assertEqual(reply["reservation"], {"amount": double["newReserve"], "unit": case["unit"]})
        self.assertFalse(matches(dict(example["command"], amount=1), SCHEMA))


if __name__ == "__main__":
    unittest.main(verbosity=2)

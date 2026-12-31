# 002 · Identity, commands and events

**Scope** — F02. The [v1 schema](../../contracts/v1/messages.schema.json) defines the first
messages shared by clients. Its three commands exercise [S1–S3](../scenarios.md). Run
`python3 Next/contracts/check.py` from the repository root. This checks examples and a
small model of receipt ordering. Durable writes, rendering and job execution have their own
acceptance tests in later milestones.

## Identity and order

IDs are opaque nonempty strings scoped to a project and entity kind. Preserve case and leading
zeros. Do not derive identity from a path, hash or screen position. A reference must resolve
in its own project. A session ID identifies one opening of a view, even on a quick reopen.

| Entity | Data and invariants |
| --- | --- |
| Source | An origin identified by `id`. Availability may change while identity persists. |
| Item | A selectable unit with `id` and `source_id`. A whole item omits both bounds. A fragment has both `startMs` and `endMs`. |
| Sequence | A stable source order of unique item IDs. Source neighbors include hidden items. |
| Selection | One purpose over a sequence. Each participating item belongs to exactly one ribbon here. Membership, notes, focus and undo history are independent across selections. |
| Ribbon | An identified group in a selection. The default order projects the sequence onto its members. An explicit presentation order is a separate permutation of those members. |

Both bounds are integer milliseconds between 0 and 9007199254740991 inclusive. Domain checks
complement the structural schema. Require `startMs < endMs` and check the upper
bound against the source length when known. In [S1](../../contracts/examples/S1.json), fragments
`a` at `[1000,4000)` and `b` at `[3000,5000)` both refer to `interview-01`. They overlap for
one second and can be selected independently. A filter affects visibility only. Moving 06 to
the teaser final gives 02, 06, 09. Presenting 09, 02, 06 leaves the source neighbors 05 and 07
intact. The film selection and original files stay untouched.

## Writing and observing

Use UTF-8 JSON with unique keys. `schema` is the message version, separate from the storage
version. Integer fields use decimal integers from 0 to 9007199254740991 inclusive. Validate at
the receiving boundary. Reject unknown versions with `unsupported_schema`. Reject extra fields,
missing required fields and unknown operations with `invalid_command`. Ignore malformed events
and surface incompatible replies without marking the operation successful. Changes to closed
shapes require a new version with its own examples.

1. Match the command to the open project and a valid selection. Reject `wrong_context` before
   reading any receipt. The revision is project-wide. Undo and redo target one selection.
2. Look up `(project_id, command_id)`. Compare the entire validated body including selection
   and expected revision. Object key order and whitespace are immaterial. Array order matters.
   Return the original receipt on equality, even after restart or later writes. Reusing the
   ID with a different body returns `command_id_conflict`. Keep private copies of both the
   original command and its receipt so callers cannot mutate the record on write or replay.
3. For a fresh ID, check `expected_revision` against the committed revision inside the write
   transaction. On `revision_conflict` return the current revision. Reload before issuing a
   new intent with a new ID. Report `source_unavailable` when required source bytes are missing.
4. For a move, require an existing member and an existing target ribbon. Reject unknown IDs
   with `invalid_command`. Moving to the current ribbon records a receipt with unchanged
   revision and empty `affected_ids`, without history or events.
5. Commit the change, reversible history and receipt atomically. Increment the revision once
   per committed change. At the maximum revision reject changes with `revision_exhausted`
   before any mutation. Replays and unchanged moves remain valid at that boundary.
   Publish the change only after commit. Rejection and replay produce
   no change event. A receipt echoes the command context and lists affected IDs in the
   operation's entity kind. Rejections echo a command ID only when safely decoded.
6. Apply a change notification to the active view only if project, selection and session all
   match. Drop stale or repeated revisions. On a gap refresh the view from committed state.
   Apply the same context checks to delayed replies using the session captured on dispatch.
   A replayed receipt acknowledges the original command and cannot rewind the view.

Validate a receipt against its original command. Project, selection and command IDs must
match. A change advances the expected revision by one. A move lists its item ID unless
unchanged. A local run lists its run ID and requires a nonempty `slot_ids` array. An
approval lists its approval ID and requires a `reservation`. These two extra fields are
exclusive to their respective operations.

## Creative history and jobs

[The S2 command](../../contracts/examples/S2.json) starts local run C from `snapshot-C`,
the frozen request for [fixture run C](../../tests/scenarios/S2.json). The receipt lists
the run and its allocated slots in request order. Each slot can acquire one resulting item.
Slot and item IDs can share the same spelling in fixtures. Keep them typed separately.

- A BriefRevision records intent. A RunSnapshot freezes the revision, exact resolved prompt,
  model, settings, count and ordered references with roles. Track original and transmitted
  byte hashes separately. Keep requested, sent and observed values distinct. A known empty
  prompt differs from an unknown or inaccessible prompt. Editing creates a new revision.
- Preserve `Item → Run` reference edges with roles, `Run → Slot` positions and `Slot → Item`
  results. C references A2 for palette and B3 for composition. Both paths lead to 07.
  Reject cycles, dangling IDs and cross-project references. A pending slot has no result edge.
  Keep committed edges when hiding an item or losing access to its bytes.
- `start_local_run` is offline only. A remote attempt proceeds from `draft` to `transfer_review`.
  Require explicit consent for the exact payload and destination before uploading or requesting
  a quote. A `quoted` attempt still requires separate spending approval.
- In [S3](../../contracts/examples/S3.json), `quote-1` names the simulator's double-click
  case. Resolve the price from the stored quote. Recheck account, destination, payload, model,
  unit, bound and expiry. Reject `approval_invalid` or `over_budget` without spending.
  Atomically consume the single-use approval and reserve the amount. The receipt confirms
  one reservation of 40 test credits. A second command ID cannot spend the same approval.
- A reserved attempt enters `submitting`, then `accepted` and `running`. Results progress
  independently through `downloading` to `ready`. Keep successful slots when others are
  `rejected`, `failed` or `unknown`. A lost acknowledgement leaves an unknown attempt with
  funds held until reconciliation. Never resubmit automatically. A cancellation request alone
  proves neither cancellation nor refund. Restoring a portable copy creates a new instance
  with inert history, no active approvals and no resumable submissions.

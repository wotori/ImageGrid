# Acceptance scenarios

The JSON files contain synthetic examples. Their two-digit IDs are scoped to a dataset.
Each check starts from fresh state. These are acceptance targets for the roadmap.

| ID | Input and operation | Observable result |
| --- | --- | --- |
| [S1](../tests/scenarios/S1.json) | Promote 06 from candidates to final in the teaser and in the print selection. Switch selections. | Teaser 02,06,09. Print 04,06,10. Film and screen unchanged. Source neighbors remain 05 and 07. Undo, restart and redo recover the same order. |
| [S2](../tests/scenarios/S2.json) | Branch two four-slot series from 07 with different brief revisions. Combine A2 palette and B3 composition into C1. | Nine new items, two paths back to 07, exact prompts and zero remote calls. Final delivery contains only C1. The portable copy contains all 21 items. |
| [S3](../tests/scenarios/S3.json) · [Results](qa/M4-mock.md) | Simulate consent, competing quotes, duplicate clicks, timeouts and a partial series with 40 units available. | No unapproved calls. Hold unresolved reserves until reconciliation. No resubmit after lost acknowledgement or restore. |
| S4 | Read a Classic 3.1 snapshot and two pages of synthetic provider responses with 23 placements. | Supported fields match Classic. Originals unchanged. 22 distinct results and one unavailable prompt. Reimport preserves decisions. |
| S5 | Inject storage, migration, target collision and session-switch failures. | Preserve last committed state, input bytes and existing targets. Reject access outside the chosen roots. |
| S6 | Measure 1k, 10k and 100k items in release builds. | At most 60 rows per window and 120 mounted cards. Target warm focus p95 ≤ 100 ms over 1k actions. Compare median process memory in minutes 9–10 vs 4–5 with a budget of the larger of 10% or 32 MiB. |
| S7 | Run packaged builds on macOS arm64, Windows x64 and Linux x64. | Reproduce S1 and S2 offline on each platform. Record OS, WebView, layout, scaling, focus, display tests, package hashes and skips. |

A complete result includes expected and actual output, revision, platform and skipped checks.
Provider tests use a simulator. Live account access and a quoted charge require separate user decisions.

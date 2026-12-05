# Web evidence conventions

The packet schema fixes which evidence kinds a `web` packet must declare and
attach (`browser_events`, `screenshots`, `dom_predicates`, `run_record`,
`environment_identity`, `executable_check`) but leaves each payload's shape to
the caller. These are the shapes a browser harness should write so a judge or
comparator can read packets from different projects the same way. They are
conventions, not schema rules: `validate_complete` checks that each declared
kind is attached with a non-null payload, not what the payload contains.

[`examples/web-run.packet.json`](../examples/web-run.packet.json) is a
complete packet in this shape; `tests/regressions.rs` validates it.

## Steps tie the evidence together

Every item that belongs to a step carries `step`, the 1-based index into the
`run_record` steps. A reader joins screenshots, events, predicates and notes on
that number.

| Kind | Payload |
| --- | --- |
| `run_record` | `{tool, started_at, steps: [{n, name, ok, note?}]}`. `ok` is the harness's own pass for the step. |
| `browser_events` | Array of `{at_ms, step, type, target?}`. `type` is `navigate`, `click`, `key`, `reload`, `viewport` or another verb the harness names. |
| `screenshots` | Array of `{step, path, sha256, viewport: [w, h]}`. Paths are relative to the packet; the packet never inlines image bytes. |
| `dom_predicates` | Array of `{step, name, passed, detail?}`. A predicate is a deterministic check on the live DOM, such as an overlap or a count before and after a reload. |
| `environment_identity` | `{browser, version, build, device_scale_factor?}`, enough to say whether two packets observed the same build in the same engine. |
| `executable_check` | `{argv, exit_status}` of the command that produced the packet. |

## Deterministic before judged

A `dom_predicates` result is evidence; a model's reading of a screenshot is a
note. Put judged findings in `notes` (kind `expectation_gap`, `friction` and
so on). To compare two builds, turn each packet into a
`judge::PacketCandidate` (its steps, predicate results and screenshot paths,
optionally for one step) and call `judge::compare_packets`, which asks the
judge in both orders. Notes are left out of the judge's input so one critic
does not anchor another. Treat `Agreement::Inconsistent` and
`Agreement::Unavailable` as no result.

## Claims

The seven preset `claims` belong to the `output-recovery-room` scenario. A web
run normally sets `claims` to `[]` and names what it tests in
`scenario_claims`, namespaced as `scope:claim`.

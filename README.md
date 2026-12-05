# surfacekit

Surface-neutral observation and evidence packets for agentic testing.

The code is extracted from the terminal harness in [piku](https://github.com/arclabs561/piku) (MIT). It gives terminal, subprocess, and browser evaluators one packet contract, so evidence can move between a product, a judge, a notebook, and a comparator. The PTY observer and the scenario runner are terminal-only; a browser harness writes `web` packets itself (see `docs/web-evidence.md`) and can use the pairwise judge without the terminal stack.

## Install

Default build (contract, PTY observation, scenarios, judge):

```toml
surfacekit = "0.9"
```

Contract only, without PTY, VT100, or judge dependencies:

```toml
surfacekit = { version = "0.9", default-features = false }
```

Contract plus the pairwise judge, still without a PTY:

```toml
surfacekit = { version = "0.9", default-features = false, features = ["pairwise"] }
```

## Validate packets from another language

A harness written in TypeScript, Python or anything else can check its packets
against the Rust contract without writing Rust:

```sh
cargo install surfacekit --no-default-features
surfacekit validate --complete run/packet.json
```

`validate` rejects unknown keys and the schema's shape errors; `--complete`
also requires every evidence kind the surface needs. `--json` prints one line
per packet. Exit status: 0 all valid, 1 an invalid packet, 2 a usage or read
error. `examples/web-run.packet.json` is a complete web packet.

## Layers

| Module | Feature | Role |
| --- | --- | --- |
| `contract` | always | `Surface`, `Observation` (the observing authority), `EvidenceKind`, `Claim`, `Evidence`, `SurfacePacket` and its `validate_shape` check against the JSON schema in `schema/`. |
| `notes` | always | `Notebook`, `Note`, `NoteDraft`, `NoteKind`: a critic's dated, append-only running notes, carried in the packet. |
| `term` | `term` | Real PTY handles, `SessionIo`, capability profiles, emulator seam, VT100 observers, workspace diff, recording. |
| `scenario` | `scenario` | Actors, action resolutions, encode, timeline, replay, regression cases, trials, evidence records, bounded live critique, stateless (`Critic`) or with a running notebook (`NotingCritic`). |
| `judge` | `pairwise` | The provider-neutral judge seam and order-swapped pairwise judging over text and image candidates. |
| `judge` | `judge` | Adds terminal deterministic checks and the recursive observer. |

`scenario` requires `term`; `judge` requires `scenario` and `pairwise`.

## Status

See [crates.io](https://crates.io/crates/surfacekit/versions) for published
versions and [the changelog](CHANGELOG.md) for changes to the packet contract.

## Boundary

This crate records observations and checks claims. It does not own product TUIs, provider
transports, durable notebooks, comparison math, or coordination. Those stay
with the projects that already implement them.

## Known couplings

- The named scenario preset is `output-recovery-room`; `SurfacePacket::new`
  builds other scenarios but does not validate scenario-specific claim rules.
- Judge response keys default to `judge_observations` / `subject_observations`;
  `observe_with_keys` overrides them, and the prompt must match.
- The terminal profile is declared, not probed; a mismatch is evidence, not a
  type error.
- `eval/` keeps the historical schemas used by tests; `schema/` is the
  published copy (v3), with v1 and v2 archived under `schema/v1/` and
  `schema/v2/`.

## Development

`just check` runs format, clippy, nextest (or `cargo test`), a contract-only
build, docs, and a publish dry-run; CI runs the same stages with `cargo test`.
`just e2e` runs the two opt-in live OpenRouter tests and needs
`OPENROUTER_API_KEY`. See `docs/local-dev.md`. The design constraints from
the literature are in `docs/grounding.md`.

## License

MIT. Derived from piku, copyright (c) 2026 Henry Wallace. See `LICENSE`.

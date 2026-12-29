# Scribe

A teammate renamed **Rollout** to **Rollout plan**. The old link still looks fine in the review, and the task to publish the timetable still has no owner.

Scribe finds both in Markdown. Fix them in your browser or run the same Rust checks in CI.

**[Open the editor ↗](https://taz33m.github.io/scribe/)**　·　[Run locally](#run-locally)　·　[Inspect the graph](graph.json)　·　[Benchmark](benchmarks/README.md)

[![Scribe highlighting lines 3 and 15 in the night train pilot, with controls to update the link and assign the task](assets/review.png)](https://taz33m.github.io/scribe/)

In the [sample](example.md), choose **Update link**, enter `@ops`, then choose **Assign owner**. The review clears. Open **Records** to jump to the decision or task, then save the revised Markdown or export the graph.

The editor runs Rust through WebAssembly in a web worker. Files and pasted text stay in the tab. Save a copy before closing it. The editor accepts UTF-8 documents up to 256 KiB and 5,000 lines. Use the CLI for larger documents.

## Run locally

With [Rust and Cargo](https://rustup.rs/) installed, run

```sh
git clone --depth 1 https://github.com/Taz33m/scribe.git
cd scribe
cargo install --locked --path .
scribe example.md --check
```

The example deliberately exits with status **1**. Both findings point to the source.

```text
example.md:3:9: warning: Broken local link: #rollout
  Use #rollout-plan to link to “Rollout plan”.
example.md:15:1: warning: TODO has no owner
  Add an Owner: @name line to the TODO.
```

Change the destination to `#rollout-plan` and put `Owner: @ops` directly below `!!! todo`. The same command now exits **0**.

| Command | Result |
| --- | --- |
| `scribe note.md --check` | Print findings on stderr. Exit 1 for warnings or errors, 2 for input or usage failures. |
| `scribe note.md -f json --check > review.json` | Keep the graph even when a check fails. |
| `scribe note.md -o note.html` | Write a standalone HTML document with a linked outline. |
| `scribe note.md -f outline` | List headings in source order. |
| `scribe - -f summary < note.md` | Summarize a document from stdin. |

Use `--diagnostics` to print findings alongside an export without failing the build on warnings.

## Write a decision record

Regular Markdown needs no annotations. Add a block when you want to track a specific decision, task, assumption or constraint.

```markdown
## Ticketing

!!! decision
Keep two seats free for walk-up passengers.
!!!

!!! todo
Owner: @ops
Deadline: 2027-03-05
Publish the revised timetable.
!!!
```

Start each block with `!!!` and a single kind, then close it with `!!!` on a separate line. The built-in kinds are `decision`, `todo`, `assumption` and `constraint`. Scribe keeps the body as plain text and extracts fields such as owner, deadline, priority and status. A task needs a nonempty owner. Scribe does not look up accounts or verify dates.

## Query from Rust

```rust
use scribe::Scribe;

let mut engine = Scribe::new();
let note = engine.process("# Plan\n\n!!! todo\nOwner: @ops\nPublish.\n!!!").unwrap();
let tasks = note.graph.find_entities_by_type("todo");
assert_eq!(tasks[0].get_metadata("owner").unwrap(), "@ops");
```

The [JSON example](graph.json) includes source positions, diagnostics and indexes. `Contains` connects a section to its subsections and records. A resolved local link creates a `References` edge to the target section. An unresolved fragment produces a diagnostic. IDs are deterministic for identical input and can change after edits.

## What the checks cover

- Scribe checks same-document fragments against its own generated heading IDs, including duplicate suffixes. It records external URLs without fetching them. Cross-file targets and raw HTML anchors are outside this check.
- It reports skipped heading levels, empty decisions, unowned tasks and unclosed fences. A missing validation plan on an assumption is an informational hint.
- Parsing uses pulldown-cmark. Heading and link labels are flattened to text. Links inside those labels, code and record bodies are outside the link check. The HTML exporter escapes raw HTML. It is not a GitHub preview.
- The parser works in memory and limits nesting to 128 levels. The browser lists the first 100 findings and exports all of them to JSON.

## Verification

The [nine-README benchmark](benchmarks/README.md) checks **99 heading locations** against an independent CommonMark parser. The initial version found zero. The current version matches all 99 with no extras. This measures heading locations on that corpus only.

Run `cargo test --locked` for the Rust suite. [Build and test the browser version](benchmarks/README.md#browser-checks) or inspect [GitHub Actions](https://github.com/Taz33m/scribe/actions/workflows/ci.yml).

[MIT license](LICENSE)

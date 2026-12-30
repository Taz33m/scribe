# Scribe

A teammate renames **Rollout** to **Rollout plan** in `docs/launch.md`. The README still points to the old heading. Both files exist. The link is broken.

Scribe checks Markdown links across a folder, shows the source line and suggests a destination when the match is clear. Use the same Rust engine in the browser or CI.

**[Try the folder example ↗](https://taz33m.github.io/scribe/#folder)**　·　[Run locally](#run-locally)　·　[Benchmark](benchmarks/links.md)　·　[Review a single note](#review-a-single-note)

[![A broken README link points to a renamed section. Scribe suggests docs/launch.md#rollout-plan](assets/folder.png)](https://taz33m.github.io/scribe/#folder)

Select **Broken** to inspect the stale heading and missing station map. Choose **Open folder** to review your own docs. You can copy a suggested link or download the complete JSON report. Folder review leaves your files untouched.

The browser reads Markdown locally and indexes other filenames without loading their contents. It accepts up to 5,000 files, including up to 1,000 Markdown files of 1 MiB each and 16 MiB combined. The CLI handles larger trees and optional HTTP checks.

## Run locally

With [Rust and Cargo](https://rustup.rs/) installed, run

```sh
git clone --depth 1 https://github.com/Taz33m/scribe.git
cd scribe
cargo install --locked --path .
scribe README.md --links --root .
```

| Task | Command |
| --- | --- |
| Check a documentation tree | `scribe docs --links` |
| Review links from one file against a repository | `scribe docs/start.md --links --root .` |
| Export every result, including skipped links | `scribe docs --links -f json > report.json` |
| Print every result with source locations | `scribe docs --links -d` |
| Also check up to 20 public HTTP destinations | `scribe docs --external --limit 20` |

A link review exits **1** if any result is broken and **2** for input or usage errors. Otherwise it exits **0**, even when some targets are uncertain or skipped. Inspect the counts before relying on a clean run. The JSON report includes one result per occurrence, its status and reason, and the destination path and line when available.

**Local scope.** Scribe indexes `.md`, `.markdown` and `.mdx` as Markdown and checks image and asset paths. A single-file review defaults to the file’s parent directory. Hidden entries, symlinks, `node_modules`, `target` and `vendor` are excluded. References leaving the selected root are skipped. Fragment checks support heading IDs, duplicate suffixes, percent encoding and explicit anchors. Unambiguous directory indexes, extensionless paths and generated `.html` routes can resolve to Markdown sources. Scribe does not evaluate JSX, process raw HTML links or build a website.

**Web scope.** Only the native `--external` option sends requests. Use it on documents whose URL paths you are comfortable sharing with the destination hosts. It skips credentials, query strings, nonstandard ports and private addresses. Redirects are rechecked. The default budget is 25 distinct starting URLs, eight requests per host and 60 seconds per run. Repeated URLs that differ only by fragment share a check.

A 2xx response confirms reachability. Scribe retries HEAD responses of 404, 405, 410 and 501 with a ranged GET. A final 404 or 410 is broken. Access restrictions, rate limits, timeouts and server failures are uncertain. The checker does not verify external page content or fragment IDs.

## Review a single note

[![Scribe highlighting lines 3 and 15 in the night train pilot, with controls to update the link and assign the task](assets/review.png)](https://taz33m.github.io/scribe/)

In the [sample](example.md), choose **Update link**, enter `@ops`, then choose **Assign owner**. The review clears. Open **Records** to jump to the decision or task, then save the revised Markdown or export the graph.

The editor runs Rust through WebAssembly in a web worker. Files and pasted text stay in the tab. Save a copy before closing it. The editor accepts UTF-8 documents up to 256 KiB and 5,000 lines. Use the CLI for larger documents.

To run the same checks in a terminal, use `scribe example.md --check`.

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

## Single-document checks

- Scribe checks same-document fragments against its own generated heading IDs, including duplicate suffixes. It records external URLs without fetching them. Use `--links` for project targets and explicit HTML anchors.
- It reports skipped heading levels, empty decisions, unowned tasks and unclosed fences. A missing validation plan on an assumption is an informational hint.
- Parsing uses pulldown-cmark. Heading and link labels are flattened to text. Links inside those labels, code and record bodies are outside the link check. The HTML exporter escapes raw HTML. It is not a GitHub preview.
- The parser works in memory and limits nesting to 128 levels. The browser lists the first 100 findings and exports all of them to JSON.

## Verification

The [documentation benchmark](benchmarks/links.md) covers **790 files** in the Rust Book, MkDocs, TypeScript Compiler Notes and Swift Evolution. Scribe matched all 616 labeled relative Markdown references, including 14 absent paths and 12 build-dependent anchors. It also caught all 46 links affected by controlled deletions and heading renames.

The [nine-README benchmark](benchmarks/README.md) checks **99 heading locations** against an independent CommonMark parser. The initial version found zero. The current version matches all 99 with no extras. This measures heading locations on that corpus only.

Run `cargo test --locked` for the Rust suite. [Build and test the browser version](benchmarks/README.md#browser-checks) or inspect [GitHub Actions](https://github.com/Taz33m/scribe/actions/workflows/ci.yml).

[MIT license](LICENSE)

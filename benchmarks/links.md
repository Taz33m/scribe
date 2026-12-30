# Link checks across real documentation

The [previous build](https://github.com/Taz33m/scribe/tree/5909e453669bf5474b43b13526994c52d4e39040) returned success when a file linked to an absent document and a renamed heading in a neighboring document. The new `--links` review indexes the project first, then resolves every reference against that index.

## What the benchmark found

| Pinned tree | Markdown files | Verified | Absent paths | Build-dependent | Scored links |
|---|---:|---:|---:|---:|---:|
| [Rust Book](https://github.com/rust-lang/book/tree/0dc9b6b273e51160f839868c1b8287a4e4221cec/src) | 112 | 118 | 0 | 0 | 118 |
| [MkDocs](https://github.com/mkdocs/mkdocs/tree/2862536793b3c67d9d83c33e0dd6d50a791928f8/docs) | 19 | 206 | 0 | 12 | 218 |
| [TypeScript Compiler Notes](https://github.com/microsoft/TypeScript-Compiler-Notes/tree/31425672133e15f4e61f52a0f541d060f239e915) | 31 | 6 | 5 | 0 | 11 |
| [Swift Evolution](https://github.com/swiftlang/swift-evolution/tree/d0aae69cad105358714847c79c2d4be5f16019fb) | 628 | 260 | 9 | 0 | 269 |
| **Total** | **790** | **590** | **14** | **12** | **616** |

All 616 matched the independent expectations for source line, column, URL, resolved path, status and applicable target line. The 590 verified links include 420 file references, 167 heading links and three inline IDs.

**An absent path needs context.** Eight Swift paths are placeholders, including [NNNN-filename.md](https://github.com/swiftlang/swift-evolution/blob/d0aae69cad105358714847c79c2d4be5f16019fb/proposal-templates/0000-swift-template.md#L3). The other six are a [stale Swift attachment proposal path](https://github.com/swiftlang/swift-evolution/blob/d0aae69cad105358714847c79c2d4be5f16019fb/proposals/testing/0030-attachment-json-enhancements.md#L3), four glossary links that resolve inside a nested TypeScript folder and one [formatter reference](https://github.com/microsoft/TypeScript-Compiler-Notes/blob/31425672133e15f4e61f52a0f541d060f239e915/codebase/src/compiler/scanner.md#L157). Scribe reports all missing paths consistently. It cannot infer whether the writer intended a placeholder.

**The first run misclassified 11 MkDocs links.** Their [target file](https://github.com/mkdocs/mkdocs/blob/2862536793b3c67d9d83c33e0dd6d50a791928f8/docs/about/contributing.md) contains a snippet directive. The parser split the directive into multiple tokens. Scribe now checks the original Markdown at the token offset and returns uncertain for an unresolved heading on a page with an include or generator directive. Eleven snippet links and one CLI-generated heading fall into this group. With an existing HTML build, [Scribe verifies all 12 targets](sites.md).

**Controlled regressions.** In disposable copies, the benchmark deletes one linked file per repository and renames headings in three of them. All 37 incoming links to deleted files and all nine links to renamed headings were flagged. Outgoing links in deleted documents are excluded on the second pass. Other scored links still matched their expected outcomes.

## Reproduce the offline checks

Run from the project root with Python 3.10 or newer.

```sh
cargo build --release --locked
python3 -m venv target/oracle
target/oracle/bin/python -m pip install markdown-it-py==4.0.0
target/oracle/bin/python benchmarks/links.py target/release/scribe
```

The [manifest](links-corpus.json) pins each Git revision and the digest of the selected files. The first run downloads four archives. The [checker](links.py) reuses the cache and never visits outbound links. It derives source positions with markdown-it-py, resolves direct relative paths independently, and checks unique ASCII heading IDs plus the manually labeled MkDocs cases. This is a regression set used during development.

The score excludes same-file links, images, HTML links, site routes, paths outside the selected tree and paths ending in `.html` or `.md/`. Scribe attempts more cases than the benchmark scores. For example, it maps local Rust Book `.html` routes back to Markdown sources and skips 33 references outside the selected book tree. A verified source does not guarantee the published route works.

## Browser parity

The initial folder picker stopped at 500 documents or 8 MiB. Swift Evolution alone contains 628 Markdown files totaling about 10.5 MiB. With limits of 1,000 documents and 16 MiB, the browser can load all four projects individually. Its exported reports agreed with the CLI on 10,403 occurrences including images, external destinations and same-page links. This measures agreement between builds of the same engine. The independently scored set remains 616 links.

To repeat this comparison, [serve the browser build locally](README.md#browser-checks) and append `--browser` to the benchmark command. The test opens each original project through the folder picker and compares the downloaded JSON with the native report. It also checks for network requests after loading the example.

## Live HTTP sample

The 2026-12-30 UTC check used two small batches from those same revisions. The first used six HTTPS destinations per project, spread across hosts. The second targeted ten historical Swift references to Rust, Apple, Swift and GitHub pages. Each batch had its own request budget.

| Batch | Reachable | Broken | Uncertain | Skipped |
|---|---:|---:|---:|---:|
| Mixed | 24 | 0 | 0 | 0 |
| Historical Swift | 7 | 1 | 1 | 1 |

The [Swift 2.2 release note](https://github.com/swiftlang/swift-evolution/blob/d0aae69cad105358714847c79c2d4be5f16019fb/releases/swift-2_2.md#L3) linked to a 404. A historical Rust URL returned 400 after redirection. A separate GET confirmed both statuses. One GitHub destination exhausted the per-host budget. These are reachability observations on a deliberately small sample. Login pages, soft 404s and links redirected to unrelated content can all return 200.

Inspect [the observed responses and source lines](web-sample.json) or print the summary with `python3 benchmarks/web_sample.py`. To contact those 34 destinations again and report changes, run `python3 benchmarks/web_sample.py --live target/release/scribe`. GitHub Actions runs offline HTTP fixtures. It never probes external links from the documentation.

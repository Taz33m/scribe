# Scribe

The README still links to **First departure**. The heading now says **Rollout plan**. The paragraph underneath it moved intact.

Scribe follows that paragraph through Git history and shows you where the link should go. You can compare two Markdown folders in the browser or run the same Rust engine in CI.

**[Try a rename ↗](https://taz33m.github.io/scribe/#history)**　·　[Open the editor](https://taz33m.github.io/scribe/)　·　[Check a folder](https://taz33m.github.io/scribe/#folder)　·　[Compare a build](https://taz33m.github.io/scribe/#build)　·　[Install](#run-locally)　·　[Benchmarks](#verification)

[![Scribe compares First departure with Rollout plan and suggests docs/launch.md#rollout-plan](assets/history.png)](https://taz33m.github.io/scribe/#history)

## Follow a rename

Open the [example](https://taz33m.github.io/scribe/#history), select **History repairs** and compare the old and new headings. **Copy** gives you the replacement URL. **Remove previous** shows what the current folder can establish on its own.

For your own files, choose **Open folder** for the current Markdown tree, then **Add previous folder** for an earlier copy with the same root. The browser reads both folders locally. You can download the JSON report without uploading your documents.

With [Scribe installed](#run-locally), run these commands from your own repository.

```sh
# Compare uncommitted changes in docs/ with the last commit.
scribe docs --history HEAD

# Check the current tree against the previous commit and a fresh build.
scribe docs --history HEAD~1 --site site --generator mkdocs

# Compare two exported folders without a Git repository.
scribe docs --previous ../previous-docs -f json > report.json
```

Choose a commit where the link worked. A local tag, branch or SHA works too. Scribe reads the same directory at that revision with Git. It does not check out files, fetch history or modify your working tree. In shallow CI clones, make sure the baseline commit is available. The Git baseline is limited to 20,000 Markdown documents or 64 MiB.

A suggested URL must resolve in the current tree. With `--site` it must also resolve in the HTML output. Scribe shows the earlier target, current target and evidence in `links[].history`. The report records the resolved commit in `history.revision`. A suggestion leaves the original link **broken** until you edit and recheck it.

Scribe can follow moved sections, renamed pages and some guide splits. If two passages look alike, a heading was rewritten from scratch or the old target never existed, it may leave the repair to you. [See the actual misses](benchmarks/history.md).

<details>
<summary>Check a folder without an earlier version</summary>

[![A broken README link points to a renamed section. Scribe suggests docs/launch.md#rollout-plan](assets/folder.png)](https://taz33m.github.io/scribe/#folder)

Select **Broken** in the [folder example](https://taz33m.github.io/scribe/#folder) to inspect the stale heading and missing station map. Scribe can suggest a unique filename or heading completion from the current files alone.

</details>

## Check a built site

In a [flat build of the MkDocs documentation](benchmarks/sites.md), **all 218 cross-file Markdown links worked**. Ten links on the homepage still broke. One was the Getting Started button. Its HTML pointed to `getting-started/` and the build produced `getting-started.html`.

[![The source heading Fares exists, but its anchor is missing from the built page](assets/build.png)](https://taz33m.github.io/scribe/#build)

[Open the sample build](https://taz33m.github.io/scribe/#build) and select **Changed**. The fares link broke during rendering. The refund link started working when an include supplied the missing heading. Under **HTML issues**, select the contact link to see a verified alternative.

For your project, run your usual build. Choose **Open folder** for the Markdown sources, then **Add HTML folder** for the output. In a terminal, use the matching pair of folders.

```sh
scribe docs --site site --generator mkdocs
scribe src --site book --generator mdbook
```

`--site` implies `--links`. Omit `--generator` to infer routes from the files, as the browser does. Scribe reads existing output. It never invokes a build, executes page scripts or requests URLs from HTML. Use a fresh build from the same revision.

- **Markdown** retains the source verdict and records the matched HTML page and fragment under `links[].build`. Missing or ambiguous page mappings stay uncertain.
- **HTML issues** covers the entire output tree, even when reviewing one source file. It checks links, image paths and immediate redirects. The JSON `site` section counts every occurrence and includes details for the first 200 failures or uncertainties. A broken link in either review fails CI.
- **Browser limits** apply to each folder. Scribe indexes 5,000 filenames per folder and reads only the selected file types. It accepts up to 1,000 Markdown files (1 MiB each, 16 MiB total) and 1,000 HTML files (8 MiB each, 48 MiB total). Files stay in the browser. Use the CLI for larger projects.

The output directory represents the site root. Scribe cannot infer deployment rewrites, JavaScript navigation or a custom hosting prefix. A clean build check covers the files you provided.

## Run locally

With [Rust and Cargo](https://rustup.rs/) installed, run

```sh
git clone https://github.com/Taz33m/scribe.git
cd scribe
cargo install --locked --path .
scribe README.md --links --root .
```

| Task | Command |
| --- | --- |
| Check a documentation tree | `scribe docs --links` |
| Compare with an earlier commit | `scribe docs --history HEAD~1` |
| Check a built mdBook | `scribe src --site book --generator mdbook` |
| Review links from one file against a repository | `scribe docs/start.md --links --root .` |
| Export every result, including skipped links | `scribe docs --links -f json > report.json` |
| Print every result with source locations | `scribe docs --links -d` |
| Also check up to 20 public HTTP destinations | `scribe docs --external --limit 20` |

A link review exits **1** if any result is broken and **2** for input or usage errors. Otherwise it exits **0**, even when some targets are uncertain or skipped. Inspect the counts before relying on a clean run. The JSON report includes one result per occurrence, its status and reason, and the destination path and line when available.

**Local scope.** Scribe indexes `.md`, `.markdown` and `.mdx` as Markdown and checks image and asset paths. A single-file review defaults to the file’s parent directory. Hidden entries, symlinks, `node_modules`, `target` and `vendor` are excluded. References leaving the selected root are skipped. Fragment checks support heading IDs, duplicate suffixes, percent encoding and explicit anchors. Unambiguous directory indexes, extensionless paths and generated `.html` routes can resolve to Markdown sources. Source review skips JSX and raw HTML links. Use `--site` to check links in rendered HTML.

**Web scope.** Only the native `--external` option sends requests, using URLs from Markdown. Use it on documents whose URL paths you are comfortable sharing with the destination hosts. It skips credentials, query strings, nonstandard ports and private addresses. Redirects are rechecked. The default budget is 25 distinct starting URLs, eight requests per host and 60 seconds per run. Repeated URLs that differ only by fragment share a check.

A 2xx response confirms reachability. Scribe retries HEAD responses of 404, 405, 410 and 501 with a ranged GET. A final 404 or 410 is broken. Access restrictions, rate limits, timeouts and server failures are uncertain. The checker does not verify external page content or fragment IDs.

## Review a single note

[![Scribe highlighting lines 3 and 15 in the night train pilot, with controls to update the link and assign the task](assets/review.png)](https://taz33m.github.io/scribe/)

In the [editor](https://taz33m.github.io/scribe/), **Line 3** jumps to the broken link. Select **Rollout plan** below the replacement to inspect the heading on line 11. Choose **Update link**, enter `@ops` and choose **Assign owner**. Both findings clear and the review shows the two edits.

**Undo** reverses the last repair. You can undo up to 30 consecutive repairs until you type in the source or open another file. **Save .md** downloads the edited Markdown. **Export graph** downloads its sections, records and links as JSON.

<details>
<summary>See the repaired note and edit history</summary>

[![The formatted night train pilot and two applied fixes](assets/preview.png)](https://taz33m.github.io/scribe/)

</details>

Switch to **Preview** to read the formatted note. Links stay inactive and images appear as alt text so the preview makes no requests. Switch to **Source** to edit, or select a line number in the review to jump straight to the finding. The editor opens on a light background. Use the moon or sun button to change the theme.

The editor runs Rust through WebAssembly in a web worker. Only the editor theme is saved as a preference. Files and pasted text stay in the tab. Save a copy before closing it. The editor accepts UTF-8 documents up to 256 KiB and 5,000 lines. Use the CLI for larger documents.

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

In the [revision benchmark](benchmarks/history.md), Scribe matched **24 of 27** maintainer-selected repairs with Git history and three with the current tree alone. Six of eight repairs matched in the separate test set. All five removed targets were left alone. Applying five history suggestions and one HTML spelling fix in a temporary HTTPX build reduced seven broken links to one across 990 checks.

The [build benchmark](benchmarks/sites.md) checks four documentation projects and two URL layouts. Scribe and independent parsers agreed on **439 cross-file Markdown links** and **5,621 local HTML checks** across the four primary builds. Removing a rendered heading from each build broke six source links and 13 HTML links. Scribe caught all of them.

The [documentation benchmark](benchmarks/links.md) covers **790 files** in the Rust Book, MkDocs, TypeScript Compiler Notes and Swift Evolution. Scribe matched all 616 labeled relative Markdown references, including 14 absent paths and 12 build-dependent anchors. It also caught all 46 links affected by controlled deletions and heading renames.

The [nine-README benchmark](benchmarks/README.md) checks **99 heading locations** against an independent CommonMark parser. The initial version found zero. The current version matches all 99 with no extras. This measures heading locations on that corpus only.

Run `cargo test --locked` for the Rust suite. [Build and test the browser version](benchmarks/README.md#browser-checks) or inspect [GitHub Actions](https://github.com/Taz33m/scribe/actions/workflows/ci.yml).

[Editable Bleed design](assets/scribe.bleed) · [MIT license](LICENSE) · Local fonts include [Instrument Serif](web/fonts/instrument-serif-OFL.txt), [Inter](web/fonts/inter-OFL.txt) and [JetBrains Mono](web/fonts/jetbrains-mono-OFL.txt).

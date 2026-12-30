<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/scribe-dark.svg">
    <img src="assets/scribe-light.svg" width="210" alt="Scribe">
  </picture>
</p>

<p align="center">
  <strong>Find broken Markdown links and trace moved sections through Git history.</strong><br>
  Review files locally in your browser or run the same Rust engine in CI.
</p>

<p align="center">
  <a href="https://taz33m.github.io/scribe/"><strong>Demo ↗</strong></a> ·
  <a href="#run-locally">Install</a> ·
  <a href="docs/guide.md">Guide</a> ·
  <a href="#verification">Benchmarks</a>
</p>

<a href="https://taz33m.github.io/scribe/">
  <picture>
    <source media="(max-width: 600px)" srcset="assets/editor-mobile.png">
    <img src="assets/review.png" width="100%" alt="Scribe highlights a broken link and an unassigned task. The review suggests replacing #rollout with #rollout-plan.">
  </picture>
</a>

**[Try the sample](https://taz33m.github.io/scribe/)** · Select **Rollout plan** to inspect the heading on line 11. Choose **Update link**, enter `@ops` and choose **Assign owner**. Both findings clear. Open **Preview** to read the result or **Undo** to step back.

<details>
<summary>See the repaired note and both edits</summary>

[![Scribe shows the formatted note alongside the two repairs.](assets/preview.png)](https://taz33m.github.io/scribe/)

**Save .md** downloads the edited file. **Export graph** downloads the sections, records and links as JSON. Files stay in the tab, so save a copy before closing it.

</details>

## Follow a rename

The README still points to **First departure**. The heading now says **Rollout plan**. Scribe follows the unchanged paragraph beneath the heading through Git history, then checks that the new link works.

```diff
- Read the [schedule](docs/launch.md#first-departure) before opening sales.
+ Read the [schedule](docs/launch.md#rollout-plan) before opening sales.
```

[![The History view compares the old and new headings, shows the matching evidence and offers a replacement URL to copy.](assets/history.png)](https://taz33m.github.io/scribe/#history)

**[Try the history comparison](https://taz33m.github.io/scribe/#history)** · Select **Remove previous** to see what the current files alone can tell you. With your own repository, choose a revision where the link worked.

```sh
scribe docs --history HEAD~1
```

Folder reviews are read-only. The link stays **broken** until you edit and recheck it. When several passages match, Scribe can leave the destination unresolved. [How history matching works](docs/guide.md#follow-a-rename)

## Run locally

Install with [Rust and Cargo](https://rustup.rs/), then check this repository’s README.

```sh
git clone https://github.com/Taz33m/scribe.git
cd scribe
cargo install --locked --path .
scribe README.md --links --root .
```

| What you want to check | Terminal | Browser |
| --- | --- | --- |
| One note, including tasks without owners | `scribe note.md --check` | [Editor ↗](https://taz33m.github.io/scribe/) |
| Links across a documentation tree | `scribe docs --links` | [Folder ↗](https://taz33m.github.io/scribe/#folder) |
| Headings or pages that moved | `scribe docs --history HEAD~1` | [History ↗](https://taz33m.github.io/scribe/#history) |
| Links in rendered HTML | `scribe docs --site site` | [Build ↗](https://taz33m.github.io/scribe/#build) |

For CI, add `-f json` to capture a report. Link checks exit **1** for broken links and **2** for input or usage errors. Exit **0** can include uncertain or skipped targets. External requests require the CLI’s [explicit `--external` option](docs/guide.md#run-locally).

## Check a built site

All **218** cross-file Markdown links passed in a flat build of the MkDocs documentation. The homepage still had **10 broken links**. Its Getting Started button pointed to `getting-started/`, while the build produced `getting-started.html`.

Run your usual build first, then check the output against its sources.

```sh
scribe docs --site site --generator mkdocs
scribe src --site book --generator mdbook
```

**[Compare a sample build](https://taz33m.github.io/scribe/#build)** · Select **Changed** to see which links broke or started working after rendering.

<details>
<summary>See a heading that disappeared during rendering</summary>

[![The Fares heading exists in Markdown but the rendered HTML has no matching anchor.](assets/build.png)](https://taz33m.github.io/scribe/#build)

[Build checks and limitations](docs/guide.md#check-a-built-site)

</details>

## Verification

On 27 historical repairs, Scribe matched the destination maintainers chose **24 times with Git history** and **3 times with current files alone**. On the eight cases held back from development, it matched six and left two unresolved.

| Test | Observed result |
| --- | --- |
| [Git revisions across 12 repositories](benchmarks/history.md) | All five deleted targets were left alone. |
| [Four MkDocs and mdBook builds](benchmarks/sites.md) | Independent parsers agreed on 439 cross-file links and 5,621 local HTML checks. |
| [790 documentation files](benchmarks/links.md) | All 616 labeled relative references matched. Scribe caught all 46 links broken by controlled edits. |
| [Nine READMEs](benchmarks/README.md) | All 99 heading locations matched an independent CommonMark parser. |

[Run the browser checks](benchmarks/README.md#browser-checks) · [GitHub Actions](https://github.com/Taz33m/scribe/actions/workflows/ci.yml) · [Rust API](docs/guide.md#query-from-rust) · [Decision records](docs/guide.md#write-a-decision-record)

---

[MIT license](LICENSE) · [Editable Bleed design](assets/scribe.bleed) · [Instrument Serif](web/fonts/instrument-serif-OFL.txt) · [Inter](web/fonts/inter-OFL.txt) · [JetBrains Mono](web/fonts/jetbrains-mono-OFL.txt)

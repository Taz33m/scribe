# Do the links work after the build?

The MkDocs homepage has two ways to open Getting Started. The text link uses Markdown. The button uses [a literal HTML address](https://github.com/mkdocs/mkdocs/blob/2862536793b3c67d9d83c33e0dd6d50a791928f8/docs/index.md#L17). Switch to flat URLs and the text link still works. The button points to `getting-started/`, while the build contains `getting-started.html`.

| MkDocs build | Direct cross-file Markdown links that resolve | Broken local HTML links |
|---|---:|---:|
| Directory URLs | 218 / 218 | 0 / 1,569 |
| Flat URLs | 218 / 218 | 10 / 1,567 |
| Flat, after applying ten suggestions in a copy | 218 / 218 | 0 / 1,567 |

Scribe suggests the alternate route only when the destination exists and the fragment resolves. The [benchmark](sites.py) changes just the ten affected homepage URLs in a temporary copy. Two parsers recheck every emitted local link. In a real project, fix the source or template and rebuild.

[Try a comparison in your browser](https://taz33m.github.io/scribe/#build) · [CLI usage](../README.md#check-a-built-site) · [Source-only benchmark](links.md)

## Four pinned documentation projects

These are controlled local builds mounted at `/`. Each row uses the directory layout for MkDocs or stock HTML output for mdBook. The flat variants above and below are separate runs.

| Project | Markdown files | HTML pages | Direct .md links | Broken .md links | Local HTML checks | Broken HTML links | Skipped HTML links |
|---|---:|---:|---:|---:|---:|---:|---:|
| [MkDocs](mkdocs-build.md) | 19 | 23 | 218 | 0 | 1,569 | 0 | 665 |
| [HTTPX](mkdocs-build.md) | 23 | 24 | 33 | 3 | 990 | 7 | 132 |
| [Rust Book](mdbook-build.md) | 112 | 137 | 118 | 0 | 2,310 | 1 | 275 |
| [Rustonomicon](mdbook-build.md) | 64 | 86 | 70 | 0 | 752 | 1 | 206 |
| **Total** | **218** | **270** | **439** | **3** | **5,621** | **9** | **1,278** |

All **439** independently identified direct Markdown links agreed on source location, URL, output page and status. **436** resolved. The HTML check counts occurrences, including repeated navigation and generated pages. The two columns of failures can overlap. Skipped destinations include external URLs and paths outside the output tree.

### What the build changed

- **MkDocs.** All 12 uncertain targets from the source-only check exist. Eleven links use headings from an included contribution guide. One points to the generated CLI reference. Two additional source warnings clear, a theme favicon and a path ending in `.md/`.
- **HTTPX.** An indented `!!! hint` used to hide the rest of a document from Scribe. Recognizing MkDocs admonitions recovered 43 source links. The built site has seven missing fragment occurrences. Three link across Markdown files from [compatibility](https://github.com/encode/httpx/blob/26d48e0634e6ee9cdc0533996db289ce4b430177/docs/compatibility.md#L200), [environment variables](https://github.com/encode/httpx/blob/26d48e0634e6ee9cdc0533996db289ce4b430177/docs/environment_variables.md#L18) and [third-party packages](https://github.com/encode/httpx/blob/26d48e0634e6ee9cdc0533996db289ce4b430177/docs/third_party_packages.md#L41). Three are same-page links. The [seventh](https://github.com/encode/httpx/blob/26d48e0634e6ee9cdc0533996db289ce4b430177/docs/async.md#L194) leaves the source root but resolves inside the directory build. Replacing `#asgitransport` with the unique `#asgi-transport` suggestion resolves that occurrence in a copy. Six remain. [Adding Git history and rebuilding](history.md) resolves five more. In the unmodified flat build, the seventh path goes above the root and is skipped, leaving six failures in 989 checks.
- **Both mdBook builds.** All 188 direct links resolve. Each generated `404.html` contains its own heading, but its `<base href="/">` makes the heading link target `index.html#document-not-found-404`. That ID is absent from both homepages. This finding depends on the mount point.

## Controlled failures

Each test changes one ID only in a temporary HTML tree. The Markdown files stay identical. Scribe flagged every affected link and no other source result changed.

| Build | Removed ID | Newly broken source occurrences | Newly broken HTML occurrences |
|---|---|---:|---:|
| MkDocs | `mkdocs-get-deps` | 1 | 4 |
| HTTPX | `request-instances` | 3 | 5 |
| Rust Book | `custom-derive-macros` | 1 | 2 |
| Rustonomicon | `ffi-and-unwinding` | 1 | 2 |
| **Total** | | **6** | **13** |

## Reproduce

Install [mdBook 0.5.4](mdbook-build.md) on your path and use Python 3.12. The first run fetches pinned archives. The builders verify the selected inputs, reuse the cache and replace their own marked output trees.

```sh
cargo build --release --locked
python3.12 -m venv target/oracle
python=target/oracle/bin/python
"$python" -m pip install --only-binary=:all: -r benchmarks/mkdocs-requirements.txt
"$python" -B benchmarks/build_mkdocs.py
"$python" -B benchmarks/build_mdbook.py
"$python" -B benchmarks/sites.py target/release/scribe
target/release/scribe target/rendered/mkdocs/docs --site target/rendered/mkdocs/flat
```

The last command deliberately exits 1 and prints the ten failing links. The [workflow](../.github/workflows/ci.yml) runs the benchmark and checks the expected exit codes on every push.

## What remains unmeasured

The independent source check uses markdown-it-py to locate direct relative cross-file `.md` links. The HTML check uses Python’s HTMLParser and URL/path functions to compare counts and exact failure locations against Scribe. This is a regression set. It does not measure every source-to-output mapping, arbitrary redirect chains or the intent of a suggested repair.

See the [MkDocs](mkdocs-build.md) and [mdBook](mdbook-build.md) configurations for the exact revisions and omissions. The builds omit repository hooks, custom templates and selected preprocessors. Live hosting can add a path prefix, redirects, JavaScript or rewrites. A stale output folder can disagree with current sources. Rebuild before comparing. No outbound links from the fixtures are visited.

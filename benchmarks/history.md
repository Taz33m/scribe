# Following a link through Git history

One HTTPX guide used to cover both WSGI and ASGI. After the [guide split](https://github.com/encode/httpx/commit/8cd952c88fc2d0469cee8f08c2a580652b084375), the old heading still existed on the async page. Sending the WSGI link there would have passed an anchor check and pointed readers to the wrong protocol.

Scribe followed the text about WSGI to `advanced/transports.md#wsgi-transport`. That agrees with the [later upstream correction](https://github.com/encode/httpx/commit/be56b747350008b7b0456242691919f9086c0f32).

[Try a rename](https://taz33m.github.io/scribe/#history) · [CLI usage](../README.md#follow-a-rename) · [Replay script](history.py)

## Can Scribe recover the destination a maintainer chose?

The [development set](revisions.json) covers 19 repair decisions and three removals. We used it to improve the matcher. The [second set](revisions-holdout.json) uses six different repositories selected without running the matcher. We ran it after the matching rules were in place. The two sets together cover 29 changes across 12 repositories.

| Set | Repairs | Current files alone | With history | Wrong suggestions with history | Deletions left alone |
|---|---:|---:|---:|---:|---:|
| Development | 19 | 2 | 18 | 0 | 3 / 3 |
| New repositories | 8 | 1 | 6 | 0 | 2 / 2 |
| **Combined** | **27** | **3** | **24** | **0** | **5 / 5** |

Each row counts selected links, including several from the same change. These are small, deliberately chosen regression cases. They do not estimate accuracy across GitHub.

### How the replay works

1. Read the original and revised Markdown from pinned Git objects. An independent CommonMark parser checks the links selected by the authors and verifies their destinations.
2. In a disposable copy of the later tree, replace just the author's new URL with the old URL. For a deletion, add one reference to the removed target. The rest of the revised tree stays intact, including other citations the author updated.
3. Check the stale reference twice, once with the current tree and once with the earlier commit. Both runs must still identify it as broken. A suggestion earns credit only if it resolves to the same document and fragment as the author's replacement. We normalize relative paths and equivalent `.html` and `.md` routes.
4. Count wrong suggestions and abstentions separately. A suggestion on a deletion counts as wrong. The test compares source destinations. A separately configured web redirect might still serve a removed route.

### What changed during development

The initial history matcher recovered 13 of 19 cases and made one wrong suggestion. In the [mdBook configuration split](https://github.com/rust-lang/mdBook/commit/aa4cb9465ff0a214da1b98c105c9939eeb089456), most of the old document survived in the renderers chapter. The maintainers sent the table of contents to an overview and the specific HTML section link to the renderer chapter.

Scribe now checks for a new index with the old title and links to multiple chapters carrying parts of the old page. For individual sections, it compares runs of five words, checks for competing matches and uses neighboring headings or another edited citation as supporting evidence. In a split with several substantial successors and no clear overview, it can withhold the page-level suggestion.

### Where it still abstains

| Project | Change | Missing evidence |
|---|---|---|
| Pydantic | `typing.NamedTuple` → Named tuples | Both the heading and most of its explanation changed. |
| pipx | `faq.md` → `comparisons.md` | The old FAQ became a small part of a broader comparison page. |
| Hatch | `history.md#hatchling` → `history/hatchling.md` | The content is distributed over nested release headings. The section introduction alone is insufficient. |

## Real failures without a replay

The HTTPX examples are separate from the table. The [earlier commit](https://github.com/encode/httpx/blob/ab720d325808e1d092787995c2023c9aeb24aff5/docs/advanced.md) contained the guide. Immediately after the split, 12 section links still targeted `advanced.md`. Eight suggestions match [valid upstream changes](https://github.com/encode/httpx/commit/73e688875a3579b67eee5795839b9660a1cfe5d8), one matches the later WSGI correction and three are manually reviewed landing points. Scribe withholds a replacement for the link to the entire guide.

We also checked [HTTPX 0.28.1](https://github.com/encode/httpx/tree/26d48e0634e6ee9cdc0533996db289ce4b430177/docs) against the same baseline and the [controlled MkDocs build](mkdocs-build.md). The test applies suggestions only to a temporary source copy, rebuilds with MkDocs and checks the generated HTML again with Scribe and Python’s HTMLParser.

| Source | Suggested destination | Evidence |
|---|---|---|
| `advanced/clients.md:154` | `clients.md` | The old Client Instances section became the page introduction. |
| `compatibility.md:200` | `advanced/clients.md` | The same introduction, linked from another page. |
| `advanced/proxies.md:29` | `transports.md#routing` | The Routing section moved to another page. |
| `environment_variables.md:18` | `advanced/proxies.md` | The earlier HTTP Proxying overview opens the new page. |
| `third_party_packages.md:41` | `advanced/authentication.md#custom-authentication-schemes` | The old Customizing authentication text survived under a new heading. |
| `async.md:194` | `../advanced/transports#asgi-transport` | The existing HTML checker found a unique spelling match. |

**Seven broken HTML links fell to one across the same 990 checks.** A working destination still needs editorial review. For example, a [related upstream edit](https://github.com/encode/httpx/commit/4941b40cbbae1ceb2b7a3d4e8064df96806c5e33) preferred the narrower `#http-proxies` heading. The remaining link, `#merging-of-parameters`, was already broken [when introduced](https://github.com/encode/httpx/commit/7256366ba9f1017e96d768f3ae32e755d5f68f73). History supplies no verified former target.

## Reproduce

Use Git, Rust and Python 3.12. Run from the repository root.

```sh
cargo build --release --locked
python3.12 -m venv target/oracle
python=target/oracle/bin/python
"$python" -m pip install --only-binary=:all: -r benchmarks/mkdocs-requirements.txt
"$python" -B benchmarks/build_mkdocs.py
"$python" -B benchmarks/history.py target/release/scribe --rendered target/rendered
```

The benchmark fetches pinned public Git objects into `target/revisions` on first use. Omit `--rendered` to skip the MkDocs rebuild. The Scribe CLI itself uses only local history. No changes are written to upstream repositories.

# Scribe benchmark

Can Scribe locate the headings in an unfamiliar README, even when it contains Markdown examples, inline formatting and HTML?

[The corpus](corpus.json) pins nine public READMEs by Git revision and SHA-256 digest. All are from one GitHub account. The Scribe case uses the original README from [3002db4](https://github.com/Taz33m/scribe/commit/3002db43bd2387f73e4ff66f8d4add26619542ae). The labels are one-based lines of top-level `heading_open` tokens from markdown-it-py 4.0.0 in CommonMark mode. Top-level describes the Markdown container. All heading levels count.

| README | Expected | Original matches | Current matches |
| --- | ---: | ---: | ---: |
| scribe | 23 | 0 | 23 |
| Logmask-Drain | 22 | 0 | 22 |
| learnly.sh | 7 | 0 | 7 |
| AutomatedReasoning | 17 | 0 | 17 |
| EEGazeML | 4 | 0 | 4 |
| URP | 6 | 0 | 6 |
| RPInSight | 9 | 0 | 9 |
| vectorverse | 8 | 0 | 8 |
| nifv2 | 3 | 0 | 3 |
| **Total** | **99** | **0** | **99** |

The original CLI returned success with empty entity maps on all nine files. The current run has zero missing or extra section lines. Each file runs twice with a five-second timeout per invocation. The checker compares JSON bytes and verifies both endpoints of every relation exist.

Four files also exposed an unrelated warning. Their first Markdown heading was level two. Scribe now compares consecutive headings starting with the first observed level. A jump from level two to four still warns.

These files are a regression set. They do not establish link accuracy, rendering fidelity, parser completeness or performance on other repositories. Tests in [tests](../tests) cover specific links, ownership, malformed documents, queries and HTML escaping separately.

## Reproduce

From the repository root, run

```sh
cargo build --locked --release
python3 benchmarks/check.py target/release/scribe
```

The first run downloads the pinned files from raw.githubusercontent.com into `target/corpus`. Subsequent runs verify and reuse those files. To independently regenerate and compare all labels, run

```sh
python3 -m venv target/oracle
target/oracle/bin/python -m pip install markdown-it-py==4.0.0
target/oracle/bin/python benchmarks/check.py target/release/scribe --oracle
```

To compare another build, pass its executable as the positional argument. The original executable is expected to fail the benchmark.

## Browser checks

Use Rust, Node 22 or newer and an installed Chrome browser. Build the CLI and fetch the corpus as above, then run

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
scripts/build-web.sh
node scripts/parity.mjs target/release/scribe target/corpus/*.md
npm ci --ignore-scripts
python3 -m http.server 4893 -b 127.0.0.1 -d web
```

Open [the local editor](http://127.0.0.1:4893/) or run `node scripts/browser.mjs`, `node scripts/folder-browser.mjs`, `node scripts/history-browser.mjs` and `node scripts/site-browser.mjs` from another terminal. The parity check compares native and WebAssembly JSON for the nine READMEs and five short cases. The browser tests exercise fixes, keyboard controls, preview rendering, imports and exports at 1280, 390 and 320 pixels. They check that drafts survive workspace navigation, a rejected comparison leaves the last report intact and no requests follow the initial load.

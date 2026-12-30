# Rebuild and check the mdBook fixtures

Put [mdBook 0.5.4](https://github.com/rust-lang/mdBook/releases/tag/v0.5.4) on `PATH`. Verify the release archive against its published SHA-256 before extracting it. From the project root, run with Python 3.10 or later.

```sh
python3 benchmarks/build_mdbook.py --cache target/link-corpus --out target/rendered
```

The first run fetches two pinned GitHub archives. [The builder](build_mdbook.py) verifies the selected files on every run and can reuse the cache offline. Under `target/rendered/`, each of `book/` and `nomicon/` contains Markdown in `src/` and generated HTML in `book/`. Reruns replace those two generated project directories.

| Project | Chapters | Redirects | HTML files | Cross-page paths | Cross-page fragments | Same-page fragments |
|---|---:|---:|---:|---:|---:|---:|
| [Rust Book](https://github.com/rust-lang/book/tree/0dc9b6b273e51160f839868c1b8287a4e4221cec) | 111 | 22 | 137 | 69 | 101 | 14 |
| [Rustonomicon](https://github.com/rust-lang/nomicon/tree/b0bb569883a3e65ab19d4f1adf1b8dbc1629d0a6) | 63 | 19 | 86 | 23 | 4 | 2 |

Python’s `HTMLParser` checks all 213 local link occurrences in chapter `<main>` elements against rendered chapter paths, IDs and named anchors. It excludes mdBook heading permalinks and counts 88 references outside the two trees and 149 external URLs separately. It fails on a missing page, unresolved fragment or unexpected coverage count. This check runs independently of Scribe. Each `SUMMARY.md` drives navigation. It has no chapter page. The four extra files per build are `index.html`, `toc.html`, `print.html` and `404.html`.

The generated configuration keeps the title, Rust 2024 edition and local redirects. Stock mdBook expands the Rust Book’s 707 include directives using the pinned listings. The builder omits upstream themes, scripts and custom preprocessors, including the Rust Book’s note and listing transforms. Those omissions can change the published HTML. The audit does not test redirect behavior, JavaScript, images or live websites.

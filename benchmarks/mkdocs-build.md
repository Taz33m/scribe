# Rebuild the MkDocs sites

Run from the project root with Python 3.12.

```sh
python3.12 -m venv target/mkdocs-env
target/mkdocs-env/bin/python -m pip install --only-binary=:all: -r benchmarks/mkdocs-requirements.txt
target/mkdocs-env/bin/python -B benchmarks/build_mkdocs.py
```

The [builder](build_mkdocs.py) downloads two pinned GitHub archives into `target/link-corpus`. It checks the SHA-256 digests of both documentation trees, both configurations and the included contribution guide. Reruns reuse those archives. Use `--cache` and `--out` to change the cache and output roots. Each project under `target/rendered/` contains the source `docs/`, the sanitized `mkdocs.yml` and two builds. `site/` uses directory routes and `flat/` uses `--no-directory-urls`. The [comparison](sites.md) checks both. Rebuilding replaces the project's marked output directory.

## What the builds exercise

- [MkDocs](https://github.com/mkdocs/mkdocs/tree/2862536793b3c67d9d83c33e0dd6d50a791928f8/docs) has 19 Markdown pages. The snippets extension reads the repository's `CONTRIBUTING.md`, generating three headings targeted by 11 cross-page links. The `mkdocs-click` extension reads the installed MkDocs 1.6.1 CLI and generates the `mkdocs-get-deps` heading targeted by one more link. Inspect `mkdocs/site/about/contributing/index.html` and `mkdocs/site/user-guide/cli/index.html` for the resulting IDs.
- [HTTPX 0.28.1](https://github.com/encode/httpx/tree/26d48e0634e6ee9cdc0533996db289ce4b430177/docs) has 23 Markdown pages and uses Material. MkDocs logs three cross-page links to absent IDs at info level. The missing targets are `advanced/clients.md#client-instances`, `advanced/proxies.md#http-proxying` and `advanced/authentication.md#customizing-authentication`. The log also includes same-page links and an extensionless route outside the direct cross-file Markdown check.

## Build scope

The builder runs pinned wheels in isolated Python mode. It keeps the reviewed navigation, Markdown extensions and packaged themes, plus MkDocs' documentation plugins. It omits repository hooks and template overrides. It also omits HTTPX's `mkautodoc` extension to avoid importing the application. The three pages with missing IDs contain no `mkautodoc` directives. These fixtures test local documentation links. They do not reproduce all API docstrings or deployment behavior.

"""Check direct, relative cross-file .md links using markdown-it-py==4.0.0.

Run: python benchmarks/links.py target/release/scribe [--cache target/link-corpus]
Only pinned GitHub archives are fetched. No document URLs are opened.
The oracle scores in-tree relative paths ending in .md, excluding filename
self-links. The manifest labels MkDocs-generated pages and two inline IDs
separately from the Markdown parser's independently located headings.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from importlib.metadata import version
from io import BytesIO
import json
from pathlib import Path
import posixpath
import re
import subprocess
import tarfile
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit
from urllib.request import urlopen

from markdown_it import MarkdownIt
from markdown_it.rules_inline import link

CORPUS = json.loads(Path(__file__).with_name("links-corpus.json").read_text())
LIMIT = 24 * 1024 * 1024


def unpack(row, cache, root):
    """Verify the selected files, independent of GitHub archive compression."""
    name = row["repo"].split("/")[1]
    archive = cache / f"{name}-{row['rev']}.tar.gz"
    if archive.exists():
        with archive.open("rb") as cached:
            data = cached.read(LIMIT + 1)
    else:
        url = f"https://codeload.github.com/{row['repo']}/tar.gz/{row['rev']}"
        with urlopen(url, timeout=45) as response:
            data = response.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError(f"Oversize archive: {archive}")

    files = {}
    prefix = f"{name}-{row['rev']}/{row['subtree']}"
    total = 0
    with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as tar:
        for entry in tar:
            if not entry.isfile() or not entry.name.startswith(prefix):
                continue
            key = entry.name[len(prefix):]
            total += entry.size
            if total > LIMIT or key in files or "\\" in key or any(
                p in ("", ".", "..") for p in key.split("/")
            ):
                raise ValueError(f"Invalid archive member: {key}")
            files[key] = tar.extractfile(entry).read()

    digest = sha256()
    for key, content in sorted(files.items()):
        digest.update(key.encode() + b"\0" + sha256(content).digest())
    if digest.hexdigest() != row["sha256"]:
        raise ValueError(f"Unexpected tree contents in {archive}")
    if not archive.exists():
        archive.write_bytes(data)
    for key, content in files.items():
        path = root / key
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)


def located_link(state, silent):
    """Keep markdown-it's opening bracket offset, including reference uses."""
    pos, start = state.pos, len(state.tokens)
    parsed = link(state, silent)
    if parsed and not silent:
        token = next(t for t in state.tokens[start:] if t.type == "link_open")
        token.meta["offset"] = pos
    return parsed


def target_path(source, url):
    parsed = urlsplit(url)
    path = unquote(parsed.path)
    if parsed.scheme or parsed.netloc or path.startswith("/") or not path.endswith(".md"):
        return None
    target = posixpath.normpath(posixpath.join(posixpath.dirname(source), path))
    if target != source and not target.startswith("../"):
        return target


def oracle(root):
    parser = MarkdownIt("commonmark").enable("table")
    parser.inline.ruler.at("link", located_link)
    headings = {}
    links = {}
    for file in sorted(root.rglob("*.md")):
        source = file.relative_to(root).as_posix()
        headings[source] = defaultdict(list)
        text = file.read_text(encoding="utf8")
        lines = text.split("\n")
        tokens = parser.parse(text)
        for i, block in enumerate(tokens):
            if block.type == "heading_open":
                title = "".join(t.content for t in tokens[i + 1].children
                                if t.type in ("text", "code_inline"))
                # Score only unique ASCII slugs with a known target line.
                slug = re.sub("[^a-z0-9_ -]", "", title.lower()).replace(" ", "-")
                headings[source][slug].append(block.map[0] + 1)
            for token in block.children or []:
                if token.type != "link_open":
                    continue
                url = token.attrGet("href")
                target = target_path(source, url)
                if not target:
                    continue
                before = block.content[:token.meta["offset"]]
                offset = before.count("\n")
                line = block.map[0] + offset
                # Restore Markdown prefixes stripped by block parsing.
                part = block.content.split("\n")[offset]
                if lines[line].count(part) != 1:
                    raise ValueError(f"Ambiguous location in {source}:{line + 1}: {part}")
                column = lines[line].index(part) + len(before.split("\n")[-1]) + 1
                key = source, line + 1, column, url
                if key in links or lines[line][column - 1] != "[":
                    raise ValueError(f"Invalid oracle location: {key}")
                links[key] = target
    return links, headings


def check(binary, root, row, links, headings, changed=False, browser=False):
    proc = subprocess.run([binary, root, "--links", "-f", "json"],
                          stdout=subprocess.PIPE, timeout=45)
    if proc.returncode not in (0, 1):
        raise RuntimeError(f"CLI failed with exit {proc.returncode}")
    if browser and not changed:
        script = Path(__file__).resolve().parents[1] / "scripts" / "folder-corpus.mjs"
        subprocess.run(["node", script, root], input=proc.stdout, check=True, timeout=60)
    report = json.loads(proc.stdout)
    actual = {}
    errors = []
    if report["documents"] != len(headings) - int(changed):
        errors.append(f"unexpected document count: {report['documents']}")
    broken = any(item["status"] == "broken" for item in report["links"])
    if proc.returncode != int(broken):
        errors.append("exit code disagrees with report")
    for item in report["links"]:
        key = tuple(item[k] for k in ("source", "line", "column", "url"))
        if target_path(item["source"], item["url"]):
            if key in actual:
                errors.append(f"duplicate {key}")
            actual[key] = item

    tally = Counter()
    for key, target in links.items():
        if changed and key[0] == row["remove"]:
            continue  # Outgoing links disappeared with their document.
        fragment = unquote(urlsplit(key[3]).fragment)
        status, line = "ok", None
        if changed and target == row["remove"]:
            kind, status = "deleted", "broken"
        elif changed and [target, fragment] == row.get("rename"):
            kind, status = "renamed", "broken"
        elif target not in headings:
            kind, status = "absent", "broken"
        elif not fragment:
            kind = "plain"
        elif target in row.get("generated", []):
            kind, status = "generated", "uncertain"
        elif (line := row.get("inline_ids", {}).get(f"{target}#{fragment}")):
            kind = "inline_id"
        else:
            kind = "heading"
            (line,) = headings[target][fragment]
        tally[kind] += 1
        found = actual.pop(key, {})
        expected = ("local", target, status, line)
        result = tuple(found.get(k) for k in ("kind", "target", "status", "target_line"))
        if expected != result:
            errors.append(f"{key} expected {expected}, got {result}")
    errors.extend(f"extra {key}" for key in actual)
    if changed and (not tally["deleted"] or ("rename" in row and not tally["renamed"])):
        raise ValueError("No links exercising a mutation")
    label = "mutated" if changed else "original"
    print(f"{label}: {sum(tally.values())} links {dict(tally)}, {len(errors)} errors")
    for error in errors[:10]:
        print(f"  {error}")
    return len(errors), tally


def mutate(root, row, headings):
    (root / row["remove"]).unlink()
    if "rename" in row:
        target, fragment = row["rename"]
        (line,) = headings[target][fragment]
        file = root / target
        lines = file.read_text(encoding="utf8").split("\n")
        lines[line - 1] += " revised"
        file.write_text("\n".join(lines), encoding="utf8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--cache", type=Path, default=Path("target/link-corpus"))
    parser.add_argument("--browser", action="store_true",
                        help="Also compare exported reports with the local editor on port 4893")
    args = parser.parse_args()
    if version("markdown-it-py") != "4.0.0":
        parser.error("Install markdown-it-py==4.0.0 in a virtual environment")
    args.cache.mkdir(parents=True, exist_ok=True)
    documents = failures = 0
    originals, mutations = Counter(), Counter()
    for row in CORPUS:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            unpack(row, args.cache, root)
            links, headings = oracle(root)
            print(f"{row['repo']} ({len(headings)} documents)")
            documents += len(headings)
            for changed, totals in [(False, originals), (True, mutations)]:
                if changed:
                    mutate(root, row, headings)
                count, tally = check(args.binary.resolve(), root, row, links, headings, changed, args.browser)
                failures += count
                totals.update(tally)
    print(f"{documents} documents, {sum(originals.values())} cross-file links {dict(originals)}")
    print(f"Mutations affected {mutations['deleted']} file and {mutations['renamed']} heading links")
    print(f"{failures} errors")
    raise SystemExit(int(bool(failures)))


if __name__ == "__main__":
    main()

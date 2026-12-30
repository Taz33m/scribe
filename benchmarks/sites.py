"""Compare Scribe with independent Markdown and HTML parsers on built sites."""
import argparse
from collections import Counter
from html.parser import HTMLParser
import json
from pathlib import Path
import posixpath
import shutil
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit

from links import oracle

# Project, generator, cross-file .md labels, and an existing rendered anchor to remove.
CASES = [
    ("mkdocs", "mkdocs", 218, "user-guide/cli/index.html", "mkdocs-get-deps"),
    ("httpx", "mkdocs", 33, "advanced/clients/index.html", "request-instances"),
    ("book", "mdbook", 118, "ch20-05-macros.html", "custom-derive-macros"),
    ("nomicon", "mdbook", 70, "ffi.html", "ffi-and-unwinding"),
]


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids, self.urls, self.base = set(), [], None
        self.feed(path.read_text(encoding="utf8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if a.get("id"):
            self.ids.add(a["id"])
        if tag == "a" and a.get("name"):
            self.ids.add(a["name"])
        if tag == "base" and self.base is None:
            self.base = a.get("href")
        link = a.get("href") if tag in ("a", "area") else a.get("src") if tag == "img" else None
        if tag == "meta" and a.get("http-equiv", "").lower() == "refresh":
            link = a["content"].split("=", 1)[1]
        if link is not None:
            self.urls.append((self.getpos()[0], link.strip()))


def parse(site):
    return {p.relative_to(site).as_posix(): Page(p) if p.suffix in (".htm", ".html") else None
            for p in site.rglob("*") if p.is_file()}


def audit(pages):
    """Score local routes and fragments in these fixtures, separately from source links."""
    counts, failures = Counter(), Counter()
    for name, page in pages.items():
        if page is None:
            continue
        counts["pages"] += 1
        if page.base not in (None, "/"):
            raise ValueError(f"New base URL needs labeling: {page.base}")
        origin = name if page.base is None else "index.html"
        for line, href in page.urls:
            url = urlsplit(href)
            if url.scheme or url.netloc:
                counts["skipped"] += 1
                continue
            path = unquote(url.path)
            dest = posixpath.normpath(posixpath.join(posixpath.dirname(origin), path)) if path else origin
            if dest == ".." or dest.startswith("../"):
                counts["skipped"] += 1
                continue
            dest = dest.lstrip("/")
            if dest == ".":
                dest = ""
            index = posixpath.join(dest, "index.html")
            if path.endswith(("/", "/..", "/.")) or path in ("..", ".") or (dest not in pages and index in pages):
                dest = index
            counts["checked"] += 1
            frag = unquote(url.fragment)
            if dest not in pages or (frag and frag.lower() != "top" and
                                     (pages[dest] is None or frag not in pages[dest].ids)):
                counts["broken"] += 1
                failures[(name, line, href.split("?")[0], dest)] += 1
    return counts, failures


def run(binary, docs, site, generator):
    proc = subprocess.run([binary, docs, "--site", site, "--generator", generator, "-f", "json"],
                          stdout=subprocess.PIPE, timeout=60)
    if proc.returncode not in (0, 1):
        raise RuntimeError(f"Unexpected exit {proc.returncode}")
    report = json.loads(proc.stdout)
    failed = report["site"]["broken"] or any(x["status"] == "broken" for x in report["links"])
    if proc.returncode != int(bool(failed)):
        raise ValueError("Exit code disagrees with findings")
    return report


def compare_html(report, pages):
    expected, failed = audit(pages)
    actual = report["site"]
    found = Counter((x["source"], x["line"], x["url"], x["target"]) for x in actual["findings"])
    if failed != found or any(actual[k] != expected[k] for k in
                               ("pages", "checked", "broken", "uncertain", "skipped")):
        print("Missing", list((failed - found).items())[:4], "Extra", list((found - failed).items())[:4])
        raise ValueError(f"Expected {expected}, got {dict(actual, findings='...')}")
    return expected


def check_source(report, docs, generator, pages, total, flat=False):
    # Independent bracket offsets from markdown-it-py, resolved against emitted IDs.
    links, _ = oracle(docs)
    observed = {(x["source"], x["line"], x["column"], x["url"]): x for x in report["links"]}
    if total is not None and len(links) != total:
        raise ValueError(f"Changed source coverage: {len(links)} vs {total}")
    counts = Counter()
    for key, target in links.items():
        path = Path(target)
        if generator == "mdbook" or path.name == "index.md":
            page = path.with_suffix(".html")
        elif path.name == "README.md":
            page = path.with_name("index.html")
        elif flat:
            page = path.with_suffix(".html")
        else:
            page = path.with_suffix("") / "index.html"
        name = page.as_posix()
        anchor = unquote(urlsplit(key[3]).fragment)
        status = "broken" if anchor and anchor not in pages[name].ids else "ok"
        item = observed.get(key, {})
        if item.get("status") != status or item.get("build", {}).get("page") != name:
            raise ValueError(f"{key}: expected {name} {status}, got {item}")
        counts[status] += 1
    return counts


def check_repairs(binary, docs, site, report, expected, origin, total):
    """Apply just the suggested href changes, then recheck using both parsers."""
    with TemporaryDirectory() as tmp:
        copy = Path(tmp) / "site"
        shutil.copytree(site, copy)
        page = copy / origin
        html = page.read_text(encoding="utf8")
        changes = [x for x in report["site"]["findings"] if x.get("suggestion")]
        if len(changes) != total:
            raise ValueError(f"Expected {total} suggestions for {origin}, got {changes}")
        for issue in changes:
            old = f'href="{issue["url"]}"'
            new = f'href="{issue["suggestion"]}"'
            if issue["source"] != origin or html.count(old) != 1:
                raise ValueError(f"Expected one matching href: {issue}")
            html = html.replace(old, new)
        page.write_text(html, encoding="utf8")
        result = run(binary, docs, copy, "mkdocs")
        counts = compare_html(result, parse(copy))
        if counts["broken"] != expected["broken"] - total or counts["checked"] != expected["checked"]:
            raise ValueError("Repairs did not resolve exactly the expected number of links")
        print(f"  Applied {total} suggestions in {origin}: {counts['broken']} broken of {counts['checked']} local links")


def benchmark(binary, root, case):
    name, generator, total, path, anchor = case
    docs, site = (root / name / p for p in (("src", "book") if generator == "mdbook" else ("docs", "site")))
    report = run(binary, docs, site, generator)
    pages = parse(site)
    counts = compare_html(report, pages)
    labels = check_source(report, docs, generator, pages, total)
    fixed = Counter((x["build"]["source_status"], x["status"]) for x in report["links"]
                    if "build" in x and x["build"]["source_status"] != x["status"])
    print(name, "HTML", dict(counts), "direct .md", dict(labels), "changes", dict(fixed))
    if name == "mkdocs" and fixed["uncertain", "ok"] != 12:
        raise ValueError("Expected all 12 generated fragments to resolve")
    if name == "httpx":
        check_repairs(binary, docs, site, report, counts, "async/index.html", 1)
    if generator == "mkdocs":
        flat = site.with_name("flat")
        flat_report = run(binary, docs, flat, generator)
        flat_pages = parse(flat)
        flat_counts = compare_html(flat_report, flat_pages)
        flat_labels = check_source(flat_report, docs, generator, flat_pages, total, flat=True)
        if flat_labels != labels:
            raise ValueError("Changing the output layout broke Markdown destinations")
        print(f"  Flat HTML {dict(flat_counts)}, direct .md {dict(flat_labels)}")
        if name == "mkdocs":
            check_repairs(binary, docs, flat, flat_report, flat_counts, "index.html", 10)
    with TemporaryDirectory() as tmp:
        changed = Path(tmp) / "copy"
        shutil.copytree(site, changed)
        file = changed / path
        before = file.read_text(encoding="utf8")
        needle = f'id="{anchor}"'
        if before.count(needle) != 1:
            raise ValueError(f"Expected exactly one {needle} in {file}")
        file.write_text(before.replace(needle, 'id="scribe-mutated"'), encoding="utf8")
        second = run(binary, docs, changed, generator)
        pages[path] = Page(file)
        after = compare_html(second, pages)
        check_source(second, docs, generator, pages, total)
        broken = 0
        for old, new in zip(report["links"], second["links"], strict=True):
            evidence = old.get("build", {})
            if evidence.get("page") == path and evidence.get("anchor") == anchor:
                if old["status"] != "ok" or new["status"] != "broken":
                    raise ValueError(f"Mutation missed: {old}")
                broken += 1
            elif old != new:
                raise ValueError(f"Collateral change: {old}")
        if not broken or after["broken"] <= counts["broken"]:
            raise ValueError("Mutation did not affect both reports")
        print(f"  Removed #{anchor}: {broken} source and {after['broken'] - counts['broken']} emitted occurrences")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--root", type=Path, default=Path("target/rendered"))
    args = parser.parse_args()
    for case in CASES:
        benchmark(args.binary.resolve(), args.root, case)

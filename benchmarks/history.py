"""Replay real documentation edits against a local Git baseline."""

import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager
import json
from pathlib import Path
import shutil
import sys
import posixpath
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit

from markdown_it import MarkdownIt

CASES = json.loads(Path(__file__).with_name("revisions.json").read_text())
HOLDOUT = json.loads(Path(__file__).with_name("revisions-holdout.json").read_text())
HTTPX = "encode/httpx"
PRE = "ab720d325808e1d092787995c2023c9aeb24aff5"
SPLIT = "8cd952c88fc2d0469cee8f08c2a580652b084375"
RELEASE = "26d48e0634e6ee9cdc0533996db289ce4b430177"
parser = MarkdownIt("commonmark")


def git(repo, *args, data=None):
    return subprocess.run(
        ["git", "-C", repo, *args], check=True, input=data, stdout=subprocess.PIPE, timeout=150
    ).stdout


def prepare(cache):
    pins = defaultdict(set)
    for row in CASES + HOLDOUT:
        pins[row["repo"]].update([row["before"], row["after"]])
    pins[HTTPX].update([PRE, SPLIT, RELEASE])
    for name, commits in pins.items():
        dest = cache / name.split("/")[1]
        if not dest.exists():
            dest.mkdir(parents=True)
            git(dest, "init", "-q", "--bare")
        absent = []
        for rev in sorted(commits):
            if not re.fullmatch("[0-9a-f]{40}", rev):
                raise ValueError("Expected a pinned commit")
            try:
                git(dest, "rev-parse", "--verify", "--quiet", rev + "^{commit}")
            except subprocess.CalledProcessError:
                absent.append(rev)
        if absent:
            if git(dest, "rev-parse", "--is-bare-repository").strip() != b"true":
                raise ValueError(f"Cannot fetch into a worktree: {dest}")
            print(f"Fetching {len(absent)} revisions of {name}", flush=True)
            git(
                dest,
                "fetch",
                "-q",
                "--depth=1",
                "--no-tags",
                f"https://github.com/{name}.git",
                *(f"{rev}:refs/pins/{rev}" for rev in absent),
            )


@contextmanager
def snapshot(cache, name, commit, root):
    """Materialize regular Markdown files only. No checkout, filters or builds."""
    repo = cache / name.split("/")[1]
    with TemporaryDirectory() as temp:
        base = Path(temp)
        git(base, "init", "-q")
        objects = (
            git(repo, "rev-parse", "--path-format=absolute", "--git-path", "objects").decode().strip()
        )
        (base / ".git/objects/info/alternates").write_text(objects + "\n")
        tree = git(repo, "ls-tree", "-rz", commit + ":" + root)
        entries = []
        for row in tree.split(b"\0"):
            if not row.startswith((b"100644 ", b"100755 ")):
                continue
            info, path = row.split(b"\t", 1)
            path = path.decode()
            if any(x in ("", ".", "..") or x.startswith(".") for x in path.split("/")) or "\\" in path:
                continue
            if path.lower().endswith((".md", ".markdown", ".mdx")):
                entries.append((path, info.split()[2]))
        blobs = git(repo, "cat-file", "--batch", data=b"".join(oid + b"\n" for _, oid in entries))
        start = 0
        for path, oid in entries:
            header = blobs.index(b"\n", start)
            obj, kind, size = blobs[start:header].split()
            if oid != obj or kind != b"blob":
                raise ValueError("Missing committed blob")
            file = base / root / path
            file.parent.mkdir(exist_ok=True, parents=True)
            start = header + 1
            file.write_bytes(blobs[start : start + int(size)])
            start += int(size) + 1
        yield base / root


def destination(source, url):
    parts = urlsplit(url)
    path = (
        posixpath.normpath(posixpath.join(posixpath.dirname(source), unquote(parts.path)))
        if parts.path
        else source
    )
    if path.endswith(".html"):
        path = path[:-5] + ".md"
    return path, unquote(parts.fragment)


def verify_author(repo, row, version, url):
    rev = row[version] + ":" + row["root"] + "/"
    data = git(repo, "show", rev + row["source"]).decode()
    matches = [
        t
        for block in parser.parse(data)
        for t in (block.children or [])
        if t.type == "link_open" and t.attrGet("href") == url
    ]
    if len(matches) != 1:
        raise ValueError(f"Expected one link in {rev}{row['source']}: {url}")
    path, frag = destination(row["source"], url)
    target = git(repo, "show", rev + path).decode()
    if frag:
        tokens = parser.parse(target)
        ids = set(re.findall(r'(?:id|name)="([^"]+)"', target))
        for i, block in enumerate(tokens):
            if block.type == "heading_open":
                title = "".join(
                    t.content for t in tokens[i + 1].children if t.type in ("text", "code_inline")
                )
                ids.add(re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-"))
        if frag not in ids:
            raise ValueError(f"Unresolved label {url} in {rev}")


def scan(bin_path, folder, before=None, source=None):
    args = [bin_path, folder / source, "--root", folder] if source else [bin_path, folder]
    args += ["--history", before] if before else ["--links"]
    proc = subprocess.run([*args, "-f", "json"], stdout=subprocess.PIPE, timeout=60)
    if proc.returncode != 1:
        raise ValueError(f"Expected broken links, got exit {proc.returncode}")
    report = json.loads(proc.stdout)
    if before and report["history"]["revision"] != before:
        raise ValueError("Wrong Git revision")
    return report["links"]


def replay(binary, cache, row):
    name, source, old, new = (row[k] for k in ("repo", "source", "old", "new"))
    repo = cache / name.split("/")[1]
    verify_author(repo, row, "before", old)
    if new:
        verify_author(repo, row, "after", new)
    with snapshot(cache, name, row["after"], row["root"]) as folder:
        file = folder / source
        data = file.read_text()
        if new and data.count(new) != 1:
            raise ValueError("Cannot unambiguously revert the URL edit")
        file.write_text(data.replace(new, old, 1) if new else data + f"\n\n[removed]({old})\n")

        def result(before):
            found = [link for link in scan(binary, folder, before, source) if link["url"] == old]
            if len(found) != 1 or found[0]["status"] != "broken":
                raise ValueError(f"Expected one stale {old}, got {found}")
            return found[0]

        base, with_git = result(None), result(row["before"])
        suggestion = with_git.get("suggestion")

        def rate(hint):
            if not hint:
                return "miss" if new else "abstain"
            return "match" if new and destination(source, hint) == destination(source, new) else "wrong"

        old_score, score = rate(base.get("suggestion")), rate(suggestion)
        if score == "match" and "history" not in with_git:
            raise ValueError(f"Missing historical evidence for {old}")
        print(name, row["after"][:8], old, "=>", suggestion, old_score, score, flush=True)
        return old_score, score


def split_check(binary, cache):
    # These references are genuinely stale in the split commit, without
    # reverting any edits. The first eight match later valid upstream repairs.
    expected = {
        ("async.md", 87): "advanced/clients.md#request-instances",
        ("compatibility.md", 162): "advanced/transports.md#mounting-transports",
        ("compatibility.md", 200): "advanced/clients.md#request-instances",
        ("compatibility.md", 230): "advanced/transports.md#custom-transports",
        ("quickstart.md", 465): "advanced/timeouts.md#fine-tuning-the-configuration",
        ("third_party_packages.md", 83): "advanced/transports.md#custom-transports",
        ("troubleshooting.md", 30): "advanced/proxies.md#http-proxies",
        ("troubleshooting.md", 49): "advanced/proxies.md#forward-vs-tunnel",
        # Later WSGI correction, then three manually reviewed landing points.
        ("index.md", 71): "advanced/transports.md#wsgi-transport",
        ("compatibility.md", 202): "advanced/clients.md",
        ("environment_variables.md", 78): "advanced/proxies.md",
        ("third_party_packages.md", 31): "advanced/authentication.md#custom-authentication-schemes",
        ("index.md", 98): None,
    }
    with snapshot(cache, HTTPX, SPLIT, "docs") as folder:
        links = scan(binary, folder, PRE)
        observed = {
            (x["source"], x["line"]): x.get("suggestion")
            for x in links
            if x["url"].removeprefix("./").split("#")[0] == "advanced.md"
        }
        if observed != expected:
            raise ValueError(f"Unexpected split results: {observed}")
        print("HTTPX split: 12 section destinations recovered, whole-guide link withheld")


def rebuild(binary, cache, rendered):
    from sites import compare_html, parse

    with snapshot(cache, HTTPX, RELEASE, "docs") as folder:
        root = folder.parent
        shutil.copyfile(rendered / "httpx/mkdocs.yml", root / "mkdocs.yml")
        shutil.copytree(rendered / "httpx/docs/img", folder / "img")

        def report(site):
            result = subprocess.run(
                [
                    binary,
                    folder,
                    "--history",
                    PRE,
                    "--site",
                    site,
                    "--generator",
                    "mkdocs",
                    "-f",
                    "json",
                ],
                stdout=subprocess.PIPE,
                check=False,
                timeout=60,
            )
            if result.returncode != 1:
                raise ValueError(f"Expected unresolved HTTPX links, got {result.returncode}")
            data = json.loads(result.stdout)
            compare_html(data, parse(site))
            return data

        initial = report(rendered / "httpx/site")
        if initial["site"]["broken"] != 7 or initial["history"]["suggested"] != 5:
            raise ValueError("HTTPX baseline changed")
        hints = [x for x in initial["links"] if x.get("suggestion")]
        if len(hints) != 6:
            raise ValueError("Expected five history repairs and one HTML spelling repair")
        for hint in hints:
            file = folder / hint["source"]
            lines = file.read_text().splitlines(keepends=True)
            idx = hint["line"] - 1
            old = f"({hint['url']})"
            if lines[idx].count(old) != 1:
                raise ValueError(f"Cannot identify a single occurrence of {old}")
            lines[idx] = lines[idx].replace(old, f"({hint['suggestion']})")
            file.write_text("".join(lines))
        subprocess.run(
            [sys.executable, "-I", "-m", "mkdocs", "build", "--strict"],
            cwd=root,
            env={"SOURCE_DATE_EPOCH": "1733443200"},
            check=True,
            timeout=120,
        )
        final = report(root / "site")
        broken = [x["url"] for x in final["links"] if x["status"] == "broken"]
        if (
            broken != ["#merging-of-parameters"]
            or final["site"]["broken"] != 1
            or final["site"]["checked"] != initial["site"]["checked"]
            or final["site"]["findings"][0]["url"] != broken[0]
        ):
            raise ValueError(f"Unexpected remaining issues: {broken} {final['site']}")
        print(
            f"Rebuilt HTTPX: 7 -> 1 broken of {final['site']['checked']} HTML links. Remaining {broken}"
        )


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("binary", type=Path)
    ap.add_argument("--cache", type=Path, default=Path("target/revisions"))
    ap.add_argument("--rendered", type=Path, help="Built MkDocs fixtures for the HTTPX rebuild")
    args = ap.parse_args()
    prepare(args.cache)
    split_check(args.binary, args.cache)
    if args.rendered:
        rebuild(args.binary, args.cache, args.rendered)
    for group, matches, baseline, controls in [(CASES, 18, 2, 3), (HOLDOUT, 6, 1, 2)]:
        results = [replay(args.binary, args.cache, row) for row in group]
        print("Source only", Counter(a for a, _ in results))
        print("With Git", Counter(b for _, b in results))
        for counts, expected in [
            (Counter(a for a, _ in results), baseline),
            (Counter(b for _, b in results), matches),
        ]:
            if counts != Counter(
                match=expected, abstain=controls, miss=len(group) - expected - controls
            ):
                raise ValueError(f"Revision benchmark changed: {counts}")

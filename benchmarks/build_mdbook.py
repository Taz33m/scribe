"""Build the two pinned mdBook fixtures with stock mdBook 0.5.4 on PATH.

Run python3 benchmarks/build_mdbook.py from the project root. See mdbook-build.md.
"""
import argparse
from collections import Counter
from hashlib import sha256
from html.parser import HTMLParser
from io import BytesIO
import json
from pathlib import Path
import posixpath
import re
import shutil
import subprocess
import tarfile
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit
from urllib.request import urlopen

VERSION = "mdbook v0.5.4"
LIMIT = 24 * 1024 * 1024
CORPUS = json.loads(Path(__file__).with_name("links-corpus.json").read_text())
BOOK = next(row for row in CORPUS if row["repo"] == "rust-lang/book")
# The digest includes book.toml and listings/ in addition to src/.
BOOKS = [
    {
        "repo": BOOK["repo"],
        "rev": BOOK["rev"],
        "sha256": "adb45b2e7c0e040623149925525ac963818afd62dea6d16eb2b668e5e31c69e4",
        "chapters": 111, "redirects": 22,
        "links": {"path": 69, "cross": 101, "same": 14, "outside": 33, "external": 103},
    },
    {
        "repo": "rust-lang/nomicon",
        "rev": "b0bb569883a3e65ab19d4f1adf1b8dbc1629d0a6",
        "sha256": "0b6867b5db35cd49a6430483b2218c1dccadcea93c43f4ceb733296a5bffe2c5",
        "chapters": 63, "redirects": 19,
        "links": {"path": 23, "cross": 4, "same": 2, "outside": 55, "external": 46},
    },
]


def inputs(row, cache):
    """Verify every build input before writing anything from the archive."""
    prefix = f"{row['repo'].split('/')[1]}-{row['rev']}"
    archive = cache / f"{prefix}.tar.gz"
    url = f"https://codeload.github.com/{row['repo']}/tar.gz/{row['rev']}"
    with archive.open("rb") if archive.exists() else urlopen(url, timeout=45) as stream:
        data = stream.read(LIMIT + 1)
    if len(data) > LIMIT:
        raise ValueError(f"Oversize archive: {archive}")

    files = {}
    total = 0
    with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as tar:
        for member in tar:
            if not member.isfile() or not member.name.startswith(prefix + "/"):
                continue
            key = member.name[len(prefix) + 1:]
            if key != "book.toml" and not key.startswith(("src/", "listings/")):
                continue
            total += member.size
            if total > LIMIT or key in files or "\\" in key or any(
                part in ("", ".", "..") for part in key.split("/")
            ):
                raise ValueError(f"Invalid archive member: {key}")
            files[key] = tar.extractfile(member).read()

    digest = sha256()
    for key, content in sorted(files.items()):
        digest.update(key.encode() + b"\0" + sha256(content).digest())
    if digest.hexdigest() != row["sha256"]:
        raise ValueError(f"Unexpected build inputs in {archive}")
    if not archive.exists():
        archive.write_bytes(data)
    return files


def config(original, expected):
    """Copy only the reviewed title and local HTML redirects from these pins."""
    title = re.search(r'^title = "([A-Za-z ]+)"$', original, re.M)
    route = r'"(?:\./)?(?:[a-z0-9-]+/)*[a-z0-9-]+\.html"'
    redirects = re.findall(rf'^{route} = {route}$', original, re.M)
    if not title or len(redirects) != expected:
        raise ValueError("Unexpected title or redirects in pinned book.toml")
    return "\n".join([
        "[book]", title.group(), "[build]", "create-missing = false",
        "[rust]", 'edition = "2024"', "[output.html.redirect]", *redirects, "",
    ])


class Chapter(HTMLParser):
    """Collect chapter IDs and links, excluding mdBook's heading permalinks."""

    def __init__(self, path):
        super().__init__()
        self.main = False
        self.ids = set()
        self.links = []
        text = path.read_text(encoding="utf8")
        if re.search(r"\{\{\s*#(?:rustdoc_)?include\b", text):
            raise ValueError(f"Unexpanded include in {path}")
        self.feed(text)
        self.close()

    def handle_starttag(self, tag, pairs):
        if tag == "main":
            self.main = True
        if not self.main:
            return
        attrs = dict(pairs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if tag == "a" and "name" in attrs:
            self.ids.add(attrs["name"])
        if tag == "a" and "href" in attrs and "header" not in attrs.get("class", "").split():
            self.links.append((self.getpos()[0], attrs["href"]))

    def handle_endtag(self, tag):
        if tag == "main":
            self.main = False


def audit(root, row):
    """Independently verify all in-tree hrefs in the rendered chapters."""
    src = root / "src"
    routes = [p.relative_to(src).with_suffix(".html").as_posix()
              for p in src.rglob("*.md") if p.name != "SUMMARY.md"]
    html = root / "book"
    pages = {route: Chapter(html / route) for route in routes}
    total = len(list(html.rglob("*.html")))
    if len(pages) != row["chapters"] or total != len(pages) + row["redirects"] + 4:
        raise ValueError(f"Unexpected chapter or route count for {row['repo']}")

    counts = Counter()
    for route, chapter in pages.items():
        for line, href in chapter.links:
            url = urlsplit(href)
            if url.netloc or url.scheme:
                counts["external"] += 1
                continue
            target = route
            if url.path:
                joined = posixpath.join(posixpath.dirname(route), unquote(url.path))
                target = posixpath.normpath(joined)
            if target.startswith(("../", "/")) or target == "..":
                counts["outside"] += 1
                continue
            fragment = unquote(url.fragment)
            if target not in pages or (fragment and fragment not in pages[target].ids):
                raise ValueError(f"Unresolved rendered link: {route}:{line} -> {href}")
            if target == route:
                counts["same"] += 1
            else:
                counts["cross" if fragment else "path"] += 1
    if counts != row["links"]:
        raise ValueError(f"Unexpected link coverage for {row['repo']}: {counts}")
    print(f"{row['repo']}: {len(pages)} chapters, {total} HTML files, links {dict(counts)}")


def build(mdbook, row, cache, out):
    dest = out / row["repo"].split("/")[1]
    marker = ".scribe-mdbook"
    if dest.is_symlink() or (dest.exists() and not (dest / marker).is_file()):
        raise ValueError(f"Refusing to overwrite unrelated output: {dest}")

    files = inputs(row, cache)
    with TemporaryDirectory(dir=out) as tmp:
        root = Path(tmp) / "project"
        original = files.pop("book.toml").decode()
        for key, content in files.items():
            file = root / key
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(content)
        (root / "book.toml").write_text(config(original, row["redirects"]), encoding="utf8")
        # Do not inherit MDBOOK_* overrides, including custom commands.
        subprocess.run([mdbook, "build", root], env={}, check=True, timeout=90)

        audit(root, row)
        (root / marker).write_text(row["sha256"] + "\n")
        if dest.exists():
            dest.rename(Path(tmp) / "previous")
        root.rename(dest)
    print(f"{row['repo']} {row['rev']} -> {dest / 'book'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=Path("target/link-corpus"))
    parser.add_argument("--out", type=Path, default=Path("target/rendered"))
    args = parser.parse_args()
    mdbook = shutil.which("mdbook")
    if not mdbook or subprocess.check_output(
        [mdbook, "--version"], env={}, text=True, timeout=10
    ).strip() != VERSION:
        parser.error(f"Expected {VERSION} on PATH")
    args.cache.mkdir(parents=True, exist_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    for row in BOOKS:
        build(mdbook, row, args.cache, args.out)


if __name__ == "__main__":
    main()

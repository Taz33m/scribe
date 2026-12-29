"""Compare Scribe to pinned, independently extracted Markdown heading locations."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from urllib.request import urlopen

CORPUS = json.loads(Path(__file__).with_name("corpus.json").read_text())


def read(row, cache):
    path = cache / (row["repo"] + ".md")
    if path.exists():
        data = path.read_bytes()
    else:
        url = f"https://raw.githubusercontent.com/Taz33m/{row['repo']}/{row['rev']}/README.md"
        with urlopen(url, timeout=20) as source:
            data = source.read()
    if sha256(data).hexdigest() != row["sha256"]:
        raise ValueError(f"Unexpected file contents for {path}")
    path.write_bytes(data)
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--cache", type=Path, default=Path("target/corpus"))
    parser.add_argument("--oracle", action="store_true", help="also verify labels with markdown-it-py 4.0.0")
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    missed = extra = matched = 0
    failed = False
    for row in CORPUS:
        path = read(row, args.cache)
        expected = Counter(row["headings"])
        if args.oracle:
            from markdown_it import MarkdownIt
            tokens = MarkdownIt("commonmark").parse(path.read_text(encoding="utf8"))
            lines = [t.map[0] + 1 for t in tokens if t.type == "heading_open" and t.level == 0]
            if lines != row["headings"]:
                raise ValueError(f"Oracle disagrees for {path}")

        cmd = [args.binary.resolve(), path, "-f", "json"]
        first = subprocess.check_output(cmd, timeout=5)
        if first != subprocess.check_output(cmd, timeout=5):
            print(f"{path}: nondeterministic JSON")
            failed = True
        graph = json.loads(first)
        entities = graph["entities"]
        for edge in graph["relations"].values():
            if edge["from"] not in entities or edge["to"] not in entities:
                raise ValueError(f"Dangling edge in {path}")
        actual = Counter(e["location"]["line"] for e in entities.values() if e["entity_type"] == "Section")
        hits = sum((actual & expected).values())
        matched += hits
        missed += sum(expected.values()) - hits
        extra += sum(actual.values()) - hits
        print(f"{row['repo']:20} {hits:2}/{sum(expected.values()):2}  missed {list((expected-actual).elements())}  extra {list((actual-expected).elements())}")
    print(f"{matched} matched, {missed} missed, {extra} extra")
    raise SystemExit(int(failed or missed or extra))


if __name__ == "__main__":
    main()

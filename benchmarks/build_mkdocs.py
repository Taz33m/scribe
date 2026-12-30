"""Build the pinned MkDocs and HTTPX documentation. See mkdocs-build.md."""
import argparse
from hashlib import sha256
from importlib.metadata import version
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

import yaml

from links import CORPUS, unpack

MKDOCS = next(row for row in CORPUS if row["repo"] == "mkdocs/mkdocs")
HTTPX = {
    "repo": "encode/httpx",
    "rev": "26d48e0634e6ee9cdc0533996db289ce4b430177",
    "subtree": "docs/",
    "sha256": "bd6b4eccca5fe7206ee2adc7a7418640149b29da3540bf54108a18cda50174fe",
}
# Additional inputs outside the docs/ trees checked by links.unpack.
CONFIG_SHA256 = {
    "mkdocs": "747b0bf500c9ac7a8397b4c062388bf7a83cfbb4c8b2f527d4d3d3d95fa8aa68",
    "httpx": "1cd33dc7226fc8e871250c6889cb884b75075dab3e48faf6dd228f04570ada7b",
}
CONTRIBUTING_SHA256 = "a938665964aad68373146efa38252bd5ad997fd71bbe4a7eb2de02de3210e4fc"


def read_input(archive, path, expected):
    member = archive.getmember(path)
    if not member.isfile() or member.size > 1024 * 1024:
        raise ValueError(f"Invalid input: {path}")
    data = archive.extractfile(member).read()
    if sha256(data).hexdigest() != expected:
        raise ValueError(f"Unexpected contents: {path}")
    return data


def prepare(row, name, cache, root):
    unpack(row, cache, root / "docs")
    prefix = f"{name}-{row['rev']}"
    with tarfile.open(cache / f"{prefix}.tar.gz", "r:gz") as archive:
        raw = read_input(archive, f"{prefix}/mkdocs.yml", CONFIG_SHA256[name])
        upstream = yaml.safe_load(raw)
        # Never load repository hooks or template overrides. Retain the pinned
        # navigation and extensions so the fixtures use real generated anchors.
        config = {k: upstream[k] for k in ("site_name", "site_url", "nav", "markdown_extensions")}
        config["theme"] = upstream["theme"]["name"]
        if name == "mkdocs":
            content = read_input(archive, f"{prefix}/CONTRIBUTING.md", CONTRIBUTING_SHA256)
            (root / "CONTRIBUTING.md").write_bytes(content)
            config["plugins"] = upstream["plugins"]
            config["exclude_docs"] = "*.py"
        else:
            # mkautodoc imports HTTPX itself to render API docstrings.
            config["markdown_extensions"].remove("mkautodoc")
            config["exclude_docs"] = "overrides/"
    (root / "mkdocs.yml").write_text(yaml.safe_dump(config), encoding="utf-8")


def build(row, cache, out):
    name = row["repo"].split("/")[1]
    destination = out / name
    marker = ".scribe-mkdocs-build"
    if destination.is_symlink() or (destination.exists() and not (destination / marker).is_file()):
        raise FileExistsError(f"Refusing to replace an unrelated directory: {destination}")
    # Each build starts clean. Only replace our own previous output after success.
    with TemporaryDirectory(dir=out) as tmp:
        root = Path(tmp) / name
        prepare(row, name, cache, root)
        for layout, flags in [("site", []), ("flat", ["--no-directory-urls"])]:
            subprocess.run(
                [sys.executable, "-I", "-m", "mkdocs", "build", "--strict",
                 "--site-dir", layout, *flags],
                cwd=root, env={"SOURCE_DATE_EPOCH": "1733443200"},
                check=True, timeout=120,
            )
        (root / marker).write_text(row["rev"] + "\n", encoding="utf-8")
        if destination.exists():
            destination.rename(Path(tmp) / "previous")
        root.rename(destination)
    print(f"{row['repo']} {row['rev']} -> {destination / 'site'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=Path("target/link-corpus"))
    parser.add_argument("--out", type=Path, default=Path("target/rendered"))
    args = parser.parse_args()
    requirements = Path(__file__).with_name("mkdocs-requirements.txt")
    for pin in requirements.read_text(encoding="utf-8").splitlines():
        package, expected = pin.split("==")
        if version(package) != expected:
            parser.error(f"Expected {pin}. Install the locked environment from {requirements}")
    args.cache.mkdir(parents=True, exist_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    for row in (MKDOCS, HTTPX):
        build(row, args.cache, args.out)


if __name__ == "__main__":
    main()

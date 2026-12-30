"""Print the observed web results or explicitly repeat the two live batches."""
import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--live", type=Path, metavar="BINARY",
                    help="Send HTTP requests using this Scribe executable")
args = parser.parse_args()
samples = json.loads(Path(__file__).with_name("web-sample.json").read_text())
for name, batch in samples.items():
    print(name, "recorded", dict(Counter(r["status"] for r in batch)))
    if not args.live:
        continue
    with TemporaryDirectory() as temp:
        page = Path(temp) / "sample.md"
        page.write_text("\n\n".join(f"[link](<{r['url']}>)" for r in batch), encoding="utf8")
        proc = subprocess.run(
            [args.live.resolve(), page, "--external", "--limit", str(len(batch)), "-f", "json"],
            capture_output=True, text=True, timeout=75,
        )
        if proc.returncode not in (0, 1):
            raise RuntimeError(proc.stderr)
        live = json.loads(proc.stdout)["links"]
        if [r["url"] for r in live] != [r["url"] for r in batch]:
            raise ValueError("Live URL set changed")
        print(name, "live", dict(Counter(r["status"] for r in live)))
        for prev, now in zip(batch, live):
            if (prev["status"], prev["http_status"]) != (now["status"], now.get("http_status")):
                print(prev["url"], prev["reason"], "->", now["reason"], now.get("http_status"))

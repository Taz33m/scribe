import {
  readFileSync,
  writeFileSync,
  mkdtempSync,
  mkdirSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync } from "node:child_process";
import { strict as assert } from "node:assert";
import { initSync, analyze, review_links } from "../web/pkg/scribe.js";

initSync({
  module: readFileSync(new URL("../web/pkg/scribe_bg.wasm", import.meta.url)),
});
const example = readFileSync("example.md", "utf8");
const samples = [
  example,
  example
    .replace("(#rollout)", "(#rollout-plan)")
    .replace("!!! todo", "!!! todo\nOwner: @ops"),
  "# Ångström\n\n## 手順\n\n[戻る](#手順)\n",
  "~~~md\n# Not a title",
  "",
  ...process.argv.slice(3).map((path) => readFileSync(path, "utf8")),
];
for (const input of samples) {
  const cli = execFileSync(process.argv[2], ["-", "-f", "json"], {
    input,
    encoding: "utf8",
  });
  assert.equal(analyze(input), cli);
}
console.log(
  `Native and WebAssembly output identical for ${samples.length} documents`,
);

// Exercise the same offline manifest in both frontends, including redaction.
const files = [
  {
    path: "README.md",
    text: "[intro](docs/start.md#café) [q](https://example.org/?private)",
  },
  {
    path: "docs/start.md",
    text: "# Café\n\n[back](../README.md) ![pic](img.png)",
  },
  { path: "docs/img.png" },
];
const root = mkdtempSync(join(tmpdir(), "scribe-parity-"));
try {
  mkdirSync(join(root, "docs"));
  for (const file of files)
    writeFileSync(join(root, file.path), file.text ?? "");
  const cli = execFileSync(process.argv[2], [root, "--links", "-f", "json"], {
    encoding: "utf8",
  });
  assert.deepStrictEqual(
    JSON.parse(review_links(JSON.stringify({ files }))),
    JSON.parse(cli),
  );
  console.log("Native and WebAssembly folder reports match");
} finally {
  rmSync(root, { recursive: true, force: true });
}

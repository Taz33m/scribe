import {
  readFileSync,
  writeFileSync,
  mkdtempSync,
  mkdirSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { execFileSync, spawnSync } from "node:child_process";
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

// The previous-folder workflow uses the same history evidence in both builds.
const pair = mkdtempSync(join(tmpdir(), "scribe-history-"));
try {
  const text = "The conductor closes the gates three minutes before the scheduled departure time.";
  const versions = ["before", "after"].map((version, i) => {
    const folder = join(pair, version);
    mkdirSync(folder);
    const docs = [
      { path: "index.md", text: "[Rules](train.md#closing)" },
      { path: "train.md", text: "# " + (i ? "Boarding" : "Closing") + "\n" + text },
    ];
    for (const doc of docs) writeFileSync(join(folder, doc.path), doc.text);
    return docs;
  });
  const cli = spawnSync(process.argv[2], [
    join(pair, "after"), "--previous", join(pair, "before"), "-f", "json",
  ]);
  assert.equal(cli.status, 1);
  const wasm = JSON.parse(review_links(JSON.stringify({
    files: versions[1],
    previous: { files: versions[0], revision: "before" },
  })));
  assert.equal(wasm.history.suggested, 1);
  assert.equal(wasm.links[0].suggestion, "train.md#boarding");
  assert.deepStrictEqual(wasm, JSON.parse(cli.stdout));
  console.log("Native and WebAssembly history reports match");
} finally {
  rmSync(pair, { recursive: true, force: true });
}

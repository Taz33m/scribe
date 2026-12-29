import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { strict as assert } from "node:assert";
import { initSync, analyze } from "../web/pkg/scribe.js";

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

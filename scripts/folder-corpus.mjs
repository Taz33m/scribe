// Called by benchmarks/links.py --browser with the native JSON on stdin.
import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const expected = JSON.parse(readFileSync(0, "utf8"));
const browser = await chromium.launch({ channel: "chrome" });
try {
  const page = await browser.newPage();
  const errors = [];
  const requests = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("http://127.0.0.1:4893/#folder", { waitUntil: "networkidle" });
  await page.getByText("Missing heading", { exact: true }).waitFor();
  page.on("request", (r) => requests.push(r.url()));
  await page.locator("#directory").setInputFiles(process.argv[2]);
  await page.locator("#folder-status").filter({
    hasText: new RegExp("^" + expected.documents + " documents$"),
  }).waitFor();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.locator("#report").click(),
  ]);
  const actual = JSON.parse(readFileSync(await download.path(), "utf8"));
  assert.equal(actual.documents, expected.documents);
  assert.equal(actual.links.length, expected.links.length);
  for (let i = 0; i < actual.links.length; ++i)
    assert.deepEqual(actual.links[i], expected.links[i]);
  assert.deepEqual(errors, []);
  assert.deepEqual(requests, []);
  console.log(`Browser and native reports agree on ${actual.links.length} occurrences`);
} finally {
  await browser.close();
}

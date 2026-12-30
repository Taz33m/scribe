import assert from "node:assert/strict";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright-core";

const url = process.argv[2] || "http://127.0.0.1:4893/";
for (const width of [1280, 390, 320]) {
  const browser = await chromium.launch({ channel: "chrome" });
  const root = mkdtempSync(join(tmpdir(), "scribe-history-"));
  try {
    const current = join(root, "guides");
    const previous = join(root, "release-1");
    const body =
      "Make sure each crew member carries a radio and a spare battery before boarding the last train to Boston.";
    for (const dir of [current, previous]) {
      mkdirSync(dir);
      writeFileSync(
        join(dir, "README.md"),
        "# Trip\n\n[Other](absent.md)\n[Read](guide.md#departure)\n",
      );
      const heading =
        dir === previous ? "## Departure" : "Welcome!\n\n## Crew briefing";
      writeFileSync(
        join(dir, "guide.md"),
        `# Rules\n\n${heading}\n\n${body}\n`,
      );
    }
    for (const path of ["photo.png", "index.html", ".hidden.md"])
      writeFileSync(join(previous, path), Buffer.from([255]));

    const page = await browser.newPage({
      viewport: { width, height: width === 1280 ? 800 : 844 },
    });
    page.setDefaultTimeout(10000);
    const errors = [],
      requests = [];
    page.on("pageerror", (error) => errors.push(error.message));
    const find = (selector) => page.locator(selector);
    const wait = (selector, text) =>
      find(selector).filter({ hasText: text }).first().waitFor();
    const fits = async () =>
      assert(
        await page.evaluate(
          () =>
            document.documentElement.scrollWidth <= innerWidth &&
            ["#details", "#comparison", "#results"].every((selector) => {
              const el = document.querySelector(selector);
              return el.scrollWidth <= el.clientWidth;
            }),
        ),
      );
    const report = async () => {
      const [file] = await Promise.all([
        page.waitForEvent("download"),
        find("#report").click(),
      ]);
      assert.equal(file.suggestedFilename(), "scribe-links.json");
      return JSON.parse(readFileSync(await file.path(), "utf8"));
    };
    const open = async (selector, dir) => {
      // Match folder-browser's workaround for Linux's native folder picker.
      const viewport = page.viewportSize();
      const widen = process.platform === "linux" && width < 800;
      await find(selector).click({ trial: true });
      if (widen) await page.setViewportSize({ ...viewport, width: 1280 });
      try {
        const [chooser] = await Promise.all([
          page.waitForEvent("filechooser"),
          find(selector).click(),
        ]);
        await chooser.setFiles(dir);
      } finally {
        if (widen) await page.setViewportSize(viewport);
      }
    };
    // Exercise Copy without writing to the user's system clipboard.
    await page.addInitScript(() => {
      Object.defineProperty(navigator, "clipboard", {
        value: { writeText: async (text) => (window.copied = text) },
      });
      const read = File.prototype.arrayBuffer;
      window.opened = [];
      File.prototype.arrayBuffer = function () {
        window.opened.push(this.name);
        return read.call(this);
      };
    });
    await page.goto(url + "#history", { waitUntil: "networkidle" });
    page.on("request", (r) => requests.push(r.url()));
    await wait("#site-status", "night-train-v1");
    await wait(".history", "## First departure");
    await wait(".history", "## Rollout plan");
    await wait("#details mark", "docs/launch.md#first-departure");
    await wait("#details .suggestion", "docs/launch.md#rollout-plan");
    assert.equal(await find(".link-row").count(), 6);
    await fits();
    if (process.env.CAPTURE && width === 1280)
      await page.screenshot({ path: "assets/history.png", fullPage: true });
    await find('[data-scope="history"]').click();
    assert.equal(await find(".link-row").count(), 1);
    await find("#remove-previous").click();
    await find("#history-example").waitFor();
    assert.equal(await find("#details .suggestion, .history").count(), 0);
    await find("#history-example").click();
    await wait(".history", "## First departure");

    await open("#open-folder", current);
    await wait("#site-status", "MkDocs");
    const original = await report();
    assert.equal(original.history, undefined);
    assert.equal(original.links.length, 2);
    assert(!original.links[1].suggestion);
    await open("#open-previous", previous);
    await wait("#site-status", "release-1");
    await wait("#details", "README.md:4");
    await wait(".history", "guide.md:3");
    await wait(".history", "## Departure");
    await wait(".history", "guide.md:5");
    await wait(".history", "## Crew briefing");
    await wait("#details .suggestion", "guide.md#crew-briefing");
    await page.getByRole("button", { name: "Copy", exact: true }).click();
    assert.equal(
      await page.evaluate(() => window.copied),
      "guide.md#crew-briefing",
    );
    assert.deepEqual(await page.evaluate(() => window.opened.sort()), [
      "README.md",
      "README.md",
      "guide.md",
      "guide.md",
    ]);
    assert(await find("#open-site").isHidden());
    await fits();

    const checked = await report();
    // Switching comparisons through the toolbar must be atomic, even
    // when the new folder is missing its expected file type.
    await open("#build-example", current);
    await wait("#site-status", "containing .html");
    assert.deepEqual(await report(), checked);
    await wait(".history", "## Departure");
    assert.equal(
      await find("#history-example").getAttribute("aria-current"),
      "page",
    );
    assert.equal(checked.history.revision, "release-1");
    assert.equal(checked.history.documents, 2);
    assert.equal(checked.history.suggested, 1);
    assert(!checked.links[0].history);
    const link = checked.links[1];
    assert.equal(link.status, "broken");
    assert.equal(link.suggestion, "guide.md#crew-briefing");
    assert.equal(link.history.previous_line, 3);
    assert.equal(link.history.line, 5);
    assert(link.history.reason.length);
    await wait("#details", link.history.reason);
    await find("#previous").click();
    await wait("#details", "absent.md");
    assert.equal(await find(".history").count(), 0);
    await find("#remove-previous").click();
    await find("#open-site").waitFor();
    assert.deepEqual(await report(), original);

    if (width === 1280) {
      const invalid = join(root, "invalid");
      mkdirSync(invalid);
      writeFileSync(join(invalid, "bad.md"), Buffer.from([255]));
      await open("#open-previous", invalid);
      await wait("#site-status", "UTF-8");
      assert.deepEqual(await report(), original);
      // An unrelated folder provides no evidence and no repair.
      writeFileSync(join(invalid, "bad.md"), "# Unrelated");
      await open("#open-previous", invalid);
      await find("#remove-previous").waitFor();
      assert(await find('[data-scope="history"]').isDisabled());
      assert.equal((await report()).history.suggested, 0);
      await find("#folder-example").click();
      await wait("#details .suggestion", "docs/launch.md#rollout-plan");
      assert.equal((await report()).history, undefined);
    }
    assert.deepEqual(errors, []);
    assert.deepEqual(requests, []);
    console.log(width, "history review passed, no new requests after load");
  } finally {
    rmSync(root, { recursive: true, force: true });
    await browser.close();
  }
}

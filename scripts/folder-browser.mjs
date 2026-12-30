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
// Use independent Chrome sessions and fixtures for each screen size.
for (const width of [1280, 390, 320]) {
  const browser = await chromium.launch({ channel: "chrome" });
  const root = mkdtempSync(join(tmpdir(), "scribe-links-"));
  try {
    const folder = join(root, "guides");
    mkdirSync(join(folder, "docs"), { recursive: true });
    writeFileSync(
      join(folder, "README.md"),
      "# Guide\r\n\r\n[Read](docs/guide.markdown#details) <img src=x onerror=alert()>\r\n" +
        "![Logo](logo.png) [Help](https://example.com/private) [Bad](missing.md)\r\n",
    );
    writeFileSync(
      join(folder, "docs/guide.markdown"),
      "# Guide\n\n## Details\n\n[Next](step.mdx#go)",
    );
    writeFileSync(
      join(folder, "docs/step.mdx"),
      "# Go\n\n[Detail](../logo.png#detail)",
    );
    const invalid = Buffer.from([255]);
    writeFileSync(join(folder, "logo.png"), invalid);
    writeFileSync(join(folder, ".hidden.md"), invalid);
    for (const name of [".git", "node_modules", "target", "vendor"]) {
      mkdirSync(join(folder, name));
      writeFileSync(join(folder, name, "exclude.md"), invalid);
    }

    const page = await browser.newPage({
      viewport: { width, height: width === 1280 ? 800 : 844 },
    });
    page.setDefaultTimeout(10000);
    const requests = [],
      errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    const find = (selector) => page.locator(selector);
    const waitForText = async (selector, text) =>
      find(selector).filter({ hasText: text }).first().waitFor();
    const fits = async () =>
      assert(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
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
    // Keep the system clipboard untouched and record which files are read.
    await page.addInitScript(() => {
      Object.defineProperty(navigator, "clipboard", {
        value: {
          writeText: async (text) => {
            window.copied = text;
          },
        },
      });
      const read = File.prototype.arrayBuffer;
      window.opened = [];
      File.prototype.arrayBuffer = function () {
        window.opened.push(this.name);
        return read.call(this);
      };
    });
    await page.goto(url, { waitUntil: "networkidle" });
    await waitForText("#count", "2");
    page.on("request", (r) => requests.push(r.url()));
    await find("textarea").fill("# Unsaved draft");
    await find("#check-folder").press("Enter");
    await waitForText("#details", "docs/launch.md#rollout-plan");
    assert.equal(await find(".link-row").count(), 6);
    assert.equal(await find("#results h3").count(), 3);
    await fits();
    if (process.env.CAPTURE && width === 1280)
      await page.screenshot({ path: "assets/folder.png", fullPage: true });
    assert.equal(
      await find("#details mark").textContent(),
      "docs/launch.md#rollout",
    );
    await page.getByRole("button", { name: "Copy", exact: true }).click();
    assert.equal(
      await page.evaluate(() => window.copied),
      "docs/launch.md#rollout-plan",
    );
    await find(".link-row").first().press("ArrowDown");
    await waitForText("#details", "## Fares");
    await find("#next").click();
    await waitForText("#details", "scribe docs --links --external");
    await find('#filters [data-status="broken"]').click();
    assert.equal(await find(".link-row").count(), 2);
    await find("#next").click();
    await waitForText("#details", "Missing file");
    assert.equal((await report()).links.length, 6);

    const open = async (path) => {
      // Linux headless Chrome fails to dispatch the directory input event
      // at phone widths. Keep layout and interaction assertions at their
      // original sizes and isolate the browser's native file handoff.
      const widen = process.platform === "linux" && width < 800;
      const viewport = page.viewportSize();
      await find("#open-folder").click({ trial: true });
      if (widen) await page.setViewportSize({ ...viewport, width: 1280 });
      try {
        const [chooser] = await Promise.all([
          page.waitForEvent("filechooser"),
          find("#open-folder").click(),
        ]);
        await chooser.setFiles(path);
      } finally {
        if (widen) await page.setViewportSize(viewport);
      }
      assert.equal(await page.evaluate(() => innerWidth), width);
    };
    await open(folder);
    await waitForText("#folder-name", "guides");
    await waitForText("#position", "of 6");
    assert.deepEqual(await page.evaluate(() => window.opened.sort()), [
      "README.md",
      "guide.markdown",
      "step.mdx",
    ]);
    await find('#filters [data-status="uncertain"]').click();
    await waitForText("#details", "../logo.png#detail");
    await fits();
    await find('#filters [data-status="ok"]').click();
    await waitForText("#details", "docs/guide.markdown:3");
    await waitForText("#details", "## Details");
    assert((await find("#details").textContent()).includes("<img src=x"));
    assert.equal(await find("#folder img, #folder a").count(), 0);
    await fits();
    const checked = await report();
    assert.equal(checked.documents, 3);
    assert.deepEqual(
      checked.links.map(({ status }) => status),
      ["ok", "ok", "skipped", "broken", "ok", "uncertain"],
    );
    assert.equal(checked.links[0].line, 3);
    assert.equal(checked.links[1].target, "logo.png");
    assert.equal(checked.links[4].target, "docs/step.mdx");

    if (width === 1280) {
      const bad = join(root, "invalid");
      mkdirSync(bad);
      const file = join(bad, "test.md");
      for (const [contents, message] of [
        [invalid, "UTF-8"],
        [Buffer.alloc(1024 * 1024 + 1), "1 MiB"],
        ["# Empty", "No links found"],
      ]) {
        writeFileSync(file, contents);
        await open(bad);
        await waitForText("#details", message);
        assert.equal(
          await find("#report").isEnabled(),
          typeof contents === "string",
        );
      }
      writeFileSync(file, "[Go](#go)\n".repeat(105) + "# Go");
      await open(bad);
      await waitForText("#position", "of 105");
      await find("#results .text").click();
      await waitForText("#position", "101 of 105");
      await find("#previous").click();
      await waitForText("#position", "100 of 105");
    }
    await find("#folder-example").click();
    await waitForText("#details", "docs/launch.md#rollout-plan");
    await find("#back").click();
    assert.equal(await find("textarea").inputValue(), "# Unsaved draft");
    assert.deepEqual(errors, []);
    assert.deepEqual(requests, []);
    console.log(width, "folder review passed, no new requests after load");
    await page.close();
  } finally {
    rmSync(root, { recursive: true, force: true });
    await browser.close();
  }
}

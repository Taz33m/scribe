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
  const root = mkdtempSync(join(tmpdir(), "scribe-build-"));
  try {
    const docs = join(root, "guides");
    const site = join(root, "book");
    mkdirSync(docs);
    mkdirSync(site);
    writeFileSync(
      join(docs, "index.md"),
      "# Trip\n\n[Seats](tickets.md#seats)\n[Times](tickets.md#times)\n",
    );
    writeFileSync(
      join(docs, "tickets.md"),
      '# Tickets\n\n## Seats\n\n--8<-- "schedule.md"\n',
    );
    writeFileSync(
      join(site, "tickets.html"),
      '<h2 id="reservations">Seats</h2>\n<h2 id="times">Times</h2>',
    );
    writeFileSync(
      join(site, "index.html"),
      '<a href="tickets.html#times">Times</a>\r\n' +
        '<a href="missing.html">Contact</a><img src="logo.png" onerror="window.ran=true">\r\n' +
        '<script>window.ran=true</script><a href="https://example.org/">Remote</a>',
    );
    for (const path of ["logo.png", "ignored.md", ".hidden.html"]) {
      writeFileSync(join(site, path), Buffer.from([255]));
    }

    const page = await browser.newPage({
      viewport: { width, height: width === 1280 ? 800 : 844 },
    });
    page.setDefaultTimeout(10000);
    const errors = [],
      requests = [];
    page.on("pageerror", (e) => errors.push(e.message));
    const find = (selector) => page.locator(selector);
    const wait = (selector, text) =>
      find(selector).filter({ hasText: text }).first().waitFor();
    const fits = async () =>
      assert(
        await page.evaluate(
          () =>
            document.documentElement.scrollWidth <= innerWidth &&
            ["#details", "#results", "#comparison"].every((selector) => {
              const el = document.querySelector(selector);
              return el.scrollWidth <= el.clientWidth;
            }),
        ),
      );
    const open = async (selector, directory) => {
      // Isolate the same Linux directory handoff as folder-browser.mjs.
      const viewport = page.viewportSize();
      const widen = process.platform === "linux" && width < 800;
      await find(selector).click({ trial: true });
      if (widen) await page.setViewportSize({ ...viewport, width: 1280 });
      try {
        const [chooser] = await Promise.all([
          page.waitForEvent("filechooser"),
          find(selector).click(),
        ]);
        await chooser.setFiles(directory);
      } finally {
        if (widen) await page.setViewportSize(viewport);
      }
    };
    const report = async () => {
      const [file] = await Promise.all([
        page.waitForEvent("download"),
        find("#report").click(),
      ]);
      return JSON.parse(readFileSync(await file.path(), "utf8"));
    };
    await page.addInitScript(() => {
      const read = File.prototype.arrayBuffer;
      window.opened = [];
      File.prototype.arrayBuffer = function () {
        window.opened.push(this.name);
        return read.call(this);
      };
    });
    await page.goto(url + "#build", { waitUntil: "networkidle" });
    page.on("request", (r) => requests.push(r.url()));
    await wait("#details", "docs/tickets/index.html#fares");
    await wait("#details", "Valid in Markdown → Broken in HTML");
    await wait("#details", "README.md:4");
    await wait("#details", "## Fares");
    assert.equal(
      await find("#details mark").textContent(),
      "docs/tickets.md#fares",
    );
    await fits();
    if (process.env.CAPTURE && width === 1280)
      await page.screenshot({ path: "assets/build.png", fullPage: true });
    await find('[data-scope="changed"]').click();
    assert.equal(await find(".link-row").count(), 2);
    await find("#next").click();
    await wait("#details", "Uncertain in Markdown → Valid in HTML");
    await wait("#details", "docs/tickets/index.html#refunds");
    await wait("#details", "Page includes generated content");
    await fits();
    await find('[data-scope="html"]').click();
    await find(".link-row").filter({ hasText: "contact/" }).click();
    await wait("#details", "docs/tickets/index.html:6");
    await wait("#details .suggestion", "../../contact.html");
    await fits();
    await find("#remove-build").click();
    await wait("#details", "docs/launch.md#rollout-plan");
    await find("#build-example").click();
    await wait("#details", "Valid in Markdown → Broken in HTML");

    await open("#open-folder", docs);
    await wait("#site-status", "MkDocs");
    const original = await report();
    assert.deepEqual(
      original.links.map((l) => l.status),
      ["ok", "uncertain"],
    );
    assert.equal(original.site, undefined);
    await open("#open-site", site);
    await wait("#details", "tickets.html#seats");
    await wait("#details", "index.md:3");
    await fits();
    await find('[data-scope="html"]').click();
    await wait("#details", "index.html:2");
    await wait("#details", "<img src=");
    assert.equal(
      await find("#folder img, #folder script, #folder a").count(),
      0,
    );
    assert.equal(await page.evaluate(() => window.ran), undefined);
    assert.deepEqual(await page.evaluate(() => window.opened.sort()), [
      "index.html",
      "index.md",
      "tickets.html",
      "tickets.md",
    ]);
    await fits();
    const result = await report();
    assert.deepEqual(
      result.links.map((l) => l.status),
      ["broken", "ok"],
    );
    assert.deepEqual(
      result.links.map((l) => l.build.source_status),
      ["ok", "uncertain"],
    );
    assert.equal(result.site.pages, 2);
    assert.equal(result.site.broken, 1);
    assert.equal(result.site.findings[0].url, "missing.html");
    await find("#remove-build").click();
    await wait("#site-status", "MkDocs");
    assert.deepEqual(await report(), original);

    if (width === 1280) {
      const invalid = join(root, "invalid");
      mkdirSync(invalid);
      writeFileSync(join(invalid, "logo.png"), "asset");
      for (const [contents, message] of [
        [null, ".html"],
        ["<h1>Unrelated</h1>", "No source pages matched"],
        [Buffer.from([255]), "UTF-8"],
        [Buffer.alloc(8 * 1024 * 1024 + 1), "8 MiB"],
      ]) {
        if (contents) writeFileSync(join(invalid, "unmatched.html"), contents);
        await open("#open-site", invalid);
        await wait("#site-status", message);
        assert.deepEqual(await report(), original);
      }
      // Generated navigation can fail even when the source has no links.
      writeFileSync(join(docs, "index.md"), "# Trip");
      writeFileSync(
        join(site, "footer.htm"),
        '<a href="gone/">Help</a>\n'.repeat(205),
      );
      await open("#open-folder", docs);
      await wait("#details", "No links found");
      await open("#open-site", site);
      await wait("#folder-status", "First 200 of 206");
      await wait("#details", "footer.htm:1");
      await find("#remove-build").click();
      await wait("#details", "No links found");
      assert(await find("#next").isDisabled());
    }
    assert.deepEqual(errors, []);
    assert.deepEqual(requests, []);
    console.log(width, "build review passed, no new requests after load");
    await page.close();
  } finally {
    rmSync(root, { recursive: true, force: true });
    await browser.close();
  }
}

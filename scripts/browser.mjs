import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
const browser = await chromium.launch({ channel: "chrome" });
try {
  for (const width of [1280, 390, 320]) {
    const page = await browser.newPage({
      viewport: { width, height: width === 1280 ? 800 : 844 },
    });
    page.setDefaultTimeout(15000);
    const requests = [],
      errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => {
      if (m.type() === "error") console.log(m.text());
    });
    page.on("request", (r) => requests.push(r.url()));
    const url = process.argv[2] || "http://127.0.0.1:4893/";
    await page.goto(url, { waitUntil: "networkidle" });
    const count = async (n) =>
      page.waitForFunction(
        (n) => document.querySelector("#count").textContent === String(n),
        n,
      );
    const button = (name) => page.getByRole("button", { name, exact: true });
    await count(2);
    if (process.env.CAPTURE && width === 1280)
      await page.screenshot({ path: "assets/review.png", fullPage: true });
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    const network = requests.length;
    const src = page.locator("textarea");
    const initial = await src.inputValue();
    await button("Preview").click();
    assert.equal(
      await page.locator("#reading h1").innerText(),
      "Night train pilot",
    );
    assert.equal(await page.locator("#reading .custom-block").count(), 2);
    await button("Use dark editor").press("Enter");
    await button("Use light editor").waitFor();
    await button("Source").press("Enter");
    assert(await src.evaluate((el) => document.activeElement === el));
    assert.equal(await src.inputValue(), initial);
    assert.equal(await page.locator("del").textContent(), "#rollout");
    const target = page.locator("button.target");
    await page.locator("select").selectOption("#ticketing");
    await target.click();
    assert.equal(
      await src.evaluate((el) =>
        el.value.slice(el.selectionStart, el.selectionEnd),
      ),
      "## Ticketing",
    );
    await page.locator("select").selectOption("#rollout-plan");
    await button("Update link").click();
    await count(1);
    assert((await src.inputValue()).includes("(#rollout-plan)"));
    await page.locator("form input").fill("@ops");
    await button("Assign owner").click();
    await count(0);
    assert.deepEqual(await page.locator(".changes ins").allTextContents(), [
      "#rollout-plan",
      "Owner: @ops",
    ]);
    const edited = await src.inputValue();
    await button("Undo").click();
    await count(1);
    assert(!(await src.inputValue()).includes("Owner: @ops"));
    await button("Undo").click();
    await count(2);
    assert.equal(await src.inputValue(), initial);
    assert(await page.locator("#undo").isHidden());
    await button("Update link").click();
    await count(1);
    await page.locator("form input").fill("@ops");
    await button("Assign owner").click();
    await count(0);
    assert.equal(await src.inputValue(), edited);
    await button("History").click();
    await page.locator("#details .history").waitFor();
    await button("Build").click();
    await page.locator('[data-scope="html"]').waitFor();
    await page.goBack();
    await page.locator("#details .history").waitFor();
    await page.goForward();
    await page.locator('[data-scope="html"]').waitFor();
    await button("Editor").click();
    assert.equal(await src.inputValue(), edited);
    await button("Use light editor").click();
    await button("Outline").click();
    await page.locator(".row").last().click();
    assert.equal(
      await src.evaluate((e) =>
        e.value.slice(e.selectionStart, e.selectionEnd),
      ),
      "## Rollout plan",
    );
    await button("Records").click();
    assert.equal(await page.locator(".row").count(), 2);
    const download = async (sel) => {
      const [file] = await Promise.all([
        page.waitForEvent("download"),
        page.locator(sel).click(),
      ]);
      return readFileSync(await file.path(), "utf8");
    };
    const md = await download("#save");
    assert(md.includes("Owner: @ops"));
    const graph = await download("#export");
    assert.equal(
      graph,
      execFileSync(
        (process.env.CARGO_TARGET_DIR || "target") + "/release/scribe",
        ["-", "-f", "json", "--check"],
        { input: md, encoding: "utf8" },
      ),
    );
    await button("Reset example").click();
    await button("Cancel").click();
    assert.equal(await src.inputValue(), md);
    await button("Reset example").click();
    await button("Replace").click();
    await count(2);
    await page.locator("#file").setInputFiles({
      name: "書.md",
      mimeType: "text/markdown",
      buffer: Buffer.from(
        "# 手順\n\n<img src=x onerror=alert()>\n\n## Next\n\n[bad](#oops)",
      ),
    });
    await count(1);
    assert.equal(await page.locator("img").count(), 1);
    await page.locator("select").selectOption("#next");
    await button("Update link").click();
    await count(0);
    await src.fill("~~~\n# test");
    assert(await page.locator("#undo").isHidden());
    await count(1);
    await src.fill(
      "# Sample\n\n[external](https://example.org/) ![portrait](https://example.org/test.png)\n\n<img src=x onerror=alert()>",
    );
    await count(0);
    await button("Preview").click();
    await page.locator("#reading h1").waitFor();
    assert.equal(
      await page
        .locator(
          "#reading a, #reading img, #reading script, #reading [src], #reading [href]",
        )
        .count(),
      0,
    );
    assert.match(await page.locator("#reading").innerText(), /portrait/);
    await button("Source").click();
    await src.fill("");
    await count(0);
    assert.deepEqual(errors, []);
    assert.deepEqual(requests.slice(network), []);
    console.log(width, "passed, no new requests after load");
    await page.close();
  }
} finally {
  await browser.close();
}

import { $, download, element } from "./ui.js";

const example = [
  {
    path: "README.md",
    text: `# Night train pilot

Read the [rollout](docs/launch.md#rollout) before opening sales.
See [fares](docs/tickets.md#fares) for the full price list.

For connections, check the [Amtrak timetable](https://www.amtrak.com/).`,
  },
  {
    path: "docs/launch.md",
    text: `# Launch

## Rollout plan

Start with one Friday departure from Albany.
Print the [station map](station-map.pdf) for the platform team.
Review the [refund policy](tickets.md#refunds) with staff.`,
  },
  {
    path: "docs/tickets.md",
    text: `# Ticketing

## Fares

Reserve two seats per train for walk-up passengers.

--8<-- "refunds.md"

Return to the [pilot overview](../README.md).`,
  },
];

const exampleBuild = [
  {
    path: "index.html",
    text: `<h1 id="night-train-pilot">Night train pilot</h1>
<a href="docs/launch/#rollout">Rollout</a>
<a href="docs/tickets/#fares">Fares</a>
<a href="https://www.amtrak.com/">Amtrak timetable</a>`,
  },
  {
    path: "contact.html",
    text: `<h1 id="contact">Contact</h1>`,
  },
  {
    path: "docs/launch/index.html",
    text: `<h1 id="launch">Launch</h1>
<h2 id="rollout-plan">Rollout plan</h2>
<a href="../station-map.pdf">Station map</a>
<a href="../tickets/#refunds">Refund policy</a>`,
  },
  {
    path: "docs/tickets/index.html",
    text: `<h1 id="ticketing">Ticketing</h1>
<h2 id="ticket-prices">Fares</h2>
<h2 id="refunds">Refunds</h2>
<p>Allow refunds until the day before departure.</p>
<a href="../../">Pilot overview</a>
<footer><a href="../../contact/">Contact</a></footer>`,
  },
];

const labels = {
  broken: "Broken",
  ok: "Valid",
  uncertain: "Uncertain",
  skipped: "Skipped",
};
const pageSize = 100;

async function readFolder(selection, html = false) {
  const files = [];
  const docs = [];
  let bytes = 0;
  const ignored = new Set(["node_modules", "target", "vendor"]);
  const pattern = html ? /\.html?$/i : /\.(md|markdown|mdx)$/i;
  const perFile = html ? 8 : 1;
  const total = html ? 48 : 16;
  for (const file of selection) {
    const parts = (file.webkitRelativePath || "").split("/").slice(1);
    if (!parts.length)
      throw Error(
        "Choose a folder in a browser that supports directory selection.",
      );
    if (parts.some((part) => part.startsWith(".") || ignored.has(part)))
      continue;
    const path = parts.join("/");
    const entry = { path };
    files.push(entry);
    if (files.length > 5000)
      throw Error("Choose a folder with up to 5,000 files.");
    if (!pattern.test(path)) continue;
    bytes += file.size;
    docs.push({ file, entry });
    if (file.size > perFile * 1024 * 1024)
      throw Error(`${path} exceeds ${perFile} MiB.`);
    if (docs.length > 1000 || bytes > total * 1024 * 1024)
      throw Error(
        `Choose up to 1,000 ${html ? "HTML" : "Markdown"} documents totaling ${total} MiB or less.`,
      );
  }
  if (!docs.length)
    throw Error(
      html
        ? "Choose a folder containing .html or .htm files."
        : "Choose a folder containing .md, .markdown or .mdx files.",
    );

  // Validate the complete selection before opening any document. Assets stay unread.
  const decoder = new TextDecoder("utf-8", { fatal: true });
  for (const { file, entry } of docs) {
    try {
      entry.text = decoder
        .decode(await file.arrayBuffer())
        .replace(/\r\n?/g, "\n");
    } catch {
      throw Error("Could not read " + entry.path + " as UTF-8.");
    }
  }
  return files;
}

function changed(link) {
  return link.build && link.build.source_status !== link.status;
}

function count(n, noun) {
  return n + " " + noun + (n === 1 ? "" : "s");
}

function showMode(folder) {
  for (const node of document.querySelectorAll(".folder-mode"))
    node.hidden = !folder;
  for (const node of document.querySelectorAll(".document-mode"))
    node.hidden = folder;
  if (document.activeElement !== document.body)
    $(folder ? "#open-folder" : "#check-folder").focus();
}

export function setupFolder(worker) {
  const results = $("#results"),
    details = $("#details"),
    filters = $("#filters");
  const picker = $("#directory"),
    htmlPicker = $("#html-directory"),
    comparison = $("#comparison"),
    siteStatus = $("#site-status"),
    scopes = $("#scopes"),
    report = $("#report");
  let job = 0,
    json,
    files,
    sourceName,
    build,
    review,
    scope,
    links,
    visible,
    selected;
  const documents = new Map();
  const pages = new Map();

  function message(title, detail) {
    details.replaceChildren(element("h2", title), element("p", detail));
  }

  function failed(reason) {
    if (build && json) {
      // The original Markdown review remains usable if the HTML can't be read.
      build = null;
      pages.clear();
      $("#open-site").disabled = report.disabled = false;
      siteStatus.textContent = reason;
      return;
    }
    $("#folder-status").textContent = "Review paused";
    message(
      "Could not check this folder",
      reason + " You can also run scribe docs --links locally.",
    );
  }

  async function check(selection, withExampleBuild = false) {
    const id = ++job;
    sourceName = selection
      ? selection[0].webkitRelativePath?.split("/")[0] || "Folder"
      : "night-train";
    $("#folder-name").textContent = sourceName;
    $("#example-label").hidden = !!selection;
    $("#folder-example").hidden = !selection;
    $("#build-example").hidden = comparison.hidden = true;
    $("#folder-status").textContent = "Checking…";
    $("#position").textContent = "Link details";
    $("#next").disabled = $("#previous").disabled = report.disabled = true;
    filters.replaceChildren();
    results.replaceChildren();
    details.replaceChildren();
    documents.clear();
    pages.clear();
    json = links = visible = review = build = files = null;
    try {
      const source = selection ? await readFolder(selection) : example;
      if (id !== job) return;
      files = source;
      for (const { path, text } of files)
        if (text != null) documents.set(path, text);
      if (withExampleBuild) compare();
      else worker.postMessage({ job: id, files });
    } catch (error) {
      if (id === job) failed(error.message);
    }
  }

  async function compare(selection) {
    const id = ++job;
    build = selection ? selection[0].webkitRelativePath.split("/")[0] : "site";
    $("#open-site").disabled = report.disabled = true;
    $("#build-example").hidden = true;
    comparison.hidden = false;
    scopes.hidden = $("#remove-build").hidden = true;
    $("#open-site").hidden = !selection;
    siteStatus.textContent = "Checking HTML…";
    try {
      const output = selection
        ? await readFolder(selection, true)
        : exampleBuild;
      if (id !== job) return;
      for (const { path, text } of output)
        if (text != null) pages.set(path, text);
      worker.postMessage({ job: id, files, site: { files: output } });
    } catch (error) {
      if (id === job) failed(error.message);
    }
  }

  worker.addEventListener("error", () => {
    if (job) failed("Reload the page to restart the engine.");
  });
  worker.addEventListener("message", ({ data }) => {
    if (data.job !== job) return;
    if (data.error) return failed(data.error);
    json = data.json;
    report.disabled = false;
    review = JSON.parse(json);
    const site = review.site;
    $("#build-example").hidden = files !== example || !!site;
    comparison.hidden = files === example && !site;
    $("#open-site").disabled = false;
    $("#open-site").hidden = !!site;
    scopes.hidden = $("#remove-build").hidden = !site;
    siteStatus.textContent = site
      ? [
          build,
          count(site.pages, "page"),
          count(site.checked, "link") + " checked",
          ...(site.uncertain ? [site.uncertain + " uncertain"] : []),
          site.skipped + " skipped",
        ].join(" · ")
      : "Compare with the matching MkDocs or mdBook output.";
    if (site) {
      const counts = {
        markdown: review.links.length,
        changed: review.links.filter(changed).length,
        html: site.broken + site.uncertain,
      };
      for (const button of scopes.children) {
        const n = counts[button.dataset.scope];
        button.querySelector("span").textContent = n;
        button.disabled = !n;
        button.onclick = () => showLinks(button.dataset.scope);
      }
    }
    showLinks(
      site?.findings.length && !review.links.length ? "html" : "markdown",
    );
  });

  function showLinks(key) {
    scope = key;
    const html = key === "html";
    for (const button of scopes.children)
      button.setAttribute("aria-pressed", button.dataset.scope === key);
    const site = review.site;
    links = html
      ? site.findings
      : key === "changed"
        ? review.links.filter(changed)
        : review.links;
    const total = html ? site.broken + site.uncertain : 0;
    $("#folder-name").textContent = html ? build : sourceName;
    $("#folder-status").textContent = html
      ? links.length < total
        ? `First ${links.length} of ${total}`
        : count(site.pages, "page")
      : count(review.documents, "document");
    filters.replaceChildren();
    results.replaceChildren();
    if (!links.length) {
      visible = [];
      $("#position").textContent = "Link details";
      $("#previous").disabled = $("#next").disabled = true;
      message(
        "No links found",
        "Scribe found no supported Markdown links in this folder.",
      );
      return;
    }
    for (const [key, label] of Object.entries({ all: "All", ...labels })) {
      const count =
        key === "all"
          ? links.length
          : links.filter((link) => link.status === key).length;
      if (!count) continue;
      const button = element("button", label);
      button.dataset.status = key;
      button.append(element("span", count));
      button.onclick = () => filter(key);
      filters.append(button);
    }
    filter("all");
  }

  function filter(key) {
    for (const button of filters.children)
      button.setAttribute("aria-pressed", button.dataset.status === key);
    visible =
      key === "all" ? links : links.filter((link) => link.status === key);
    selected = -1;
    const first = visible.findIndex(
      (link) => changed(link) && link.status === "broken",
    );
    select(
      first >= 0
        ? first
        : Math.max(
            0,
            visible.findIndex((link) => link.status === "broken"),
          ),
    );
  }

  function list(start) {
    const end = Math.min(visible.length, start + pageSize);
    const fragment = document.createDocumentFragment();
    let source;
    if (start) {
      const earlier = element("button", "↑ Earlier links", "text");
      earlier.onclick = () => select(start - 1, true);
      fragment.append(earlier);
    }
    for (let i = start; i < end; i++) {
      const link = visible[i];
      if (link.source !== source) {
        source = link.source;
        fragment.append(element("h3", source));
      }
      const row = element("button", null, "link-row");
      row.dataset.index = i;
      row.dataset.status = link.status;
      row.tabIndex = -1;
      row.setAttribute("aria-controls", "details");
      row.setAttribute(
        "aria-label",
        labels[link.status] +
          " link " +
          link.url +
          " in " +
          link.source +
          " on line " +
          link.line,
      );
      row.append(
        element("span", labels[link.status], "state"),
        element("bdi", link.url || "(empty)"),
        element("small", "L" + link.line),
      );
      row.onclick = () => select(i);
      row.onkeydown = (event) => {
        if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
        event.preventDefault();
        select(i + (event.key === "ArrowDown" ? 1 : -1), true);
      };
      fragment.append(row);
    }
    if (end < visible.length) {
      const later = element("button", "More links ↓", "text");
      later.onclick = () => select(end, true);
      fragment.append(later);
    }
    results.replaceChildren(fragment);
  }

  function location(label, path, line, { column, url, source_status } = {}) {
    const caption = element("h3", label);
    const suffix = line ? ":" + line + (column ? ":" + column : "") : "";
    caption.append(element("bdi", path + suffix));
    details.append(caption);
    const text = (scope === "html" ? pages : documents).get(path);
    if (!line || !text) return;
    // A large page may contain millions of newlines. Keep just this line.
    let offset = 0;
    for (let n = 1; n < line; n++) {
      offset = text.indexOf("\n", offset) + 1;
      if (offset === 0) return;
    }
    const end = text.indexOf("\n", offset);
    const content = text.slice(offset, end === -1 ? text.length : end);
    if (scope === "html") {
      // Even a minified page is shown only as a short, inert text excerpt.
      const start = Math.max(0, content.indexOf(url) - 100);
      details.append(
        element(
          "pre",
          (start ? "…" : "") +
            content.slice(start, start + 320) +
            (content.length > start + 320 ? "…" : ""),
          "excerpt",
        ),
      );
      return;
    }
    const excerpt = element("pre", content, "excerpt");
    if (source_status) excerpt.dataset.status = source_status;
    // Highlight only a literal inline destination at the reported position.
    if (url && column) {
      const from = [...content].slice(0, column - 1).join("").length;
      const prefix = /^!?\[[^\[\]]*\]\(/.exec(content.slice(from));
      if (prefix && content.startsWith(url + ")", from + prefix[0].length)) {
        const start = from + prefix[0].length;
        excerpt.replaceChildren(
          content.slice(0, start),
          element("mark", url),
          content.slice(start + url.length),
        );
      }
    }
    details.append(excerpt);
  }

  function select(i, focus = false) {
    if (i < 0 || i >= visible.length) return;
    const page = Math.floor(i / pageSize);
    if (page !== Math.floor(selected / pageSize)) list(page * pageSize);
    selected = i;
    const link = visible[i];
    const old = results.querySelector("[aria-current]");
    if (old) {
      old.removeAttribute("aria-current");
      old.tabIndex = -1;
    }
    const row = results.querySelector('[data-index="' + i + '"]');
    row.tabIndex = 0;
    row.setAttribute("aria-current", "true");
    if (focus) row.focus({ preventScroll: true });
    row.scrollIntoView({ block: "nearest" });
    $("#position").textContent = "Link " + (i + 1) + " of " + visible.length;
    $("#previous").disabled = i === 0;
    $("#next").disabled = i === visible.length - 1;
    details.dataset.status = link.status;
    const evidence = link.build;
    const outcome = element("span", labels[link.status], "label");
    if (evidence) {
      const prior = element(
        "span",
        labels[evidence.source_status] + " in Markdown",
      );
      prior.dataset.status = evidence.source_status;
      outcome.replaceChildren(prior, " → " + labels[link.status] + " in HTML");
    }
    details.replaceChildren(
      outcome,
      element("h2", link.reason),
      element("code", link.url || "(empty)", "destination"),
    );
    location(
      scope === "html" ? "HTML source" : "Source",
      link.source,
      link.line,
      link,
    );
    if (evidence?.page) {
      const caption = element("h3", "Built page");
      const page = element("bdi", evidence.page);
      if (evidence.anchor)
        page.append(element("strong", "#" + evidence.anchor, "destination"));
      caption.append(page);
      details.append(caption);
    }
    if (link.target)
      location(
        evidence ? "Markdown target" : "Target",
        link.target,
        evidence?.source_target_line ?? link.target_line,
        evidence,
      );
    if (evidence && !evidence.source_target_line)
      details.append(element("p", evidence.source_reason, "source-reason"));
    if (link.suggestion) {
      const caption = element("h3", "Suggested destination");
      if (navigator.clipboard) {
        const copy = element("button", "Copy", "text");
        copy.setAttribute("aria-live", "polite");
        copy.onclick = async () => {
          try {
            await navigator.clipboard.writeText(link.suggestion);
            copy.textContent = "Copied";
          } catch {
            copy.textContent = "Select the link to copy it";
          }
        };
        caption.append(copy);
      }
      details.append(caption, element("code", link.suggestion, "suggestion"));
    }
    if (link.kind === "external") {
      const hint = element(
        "p",
        "Scribe does not visit external URLs in the browser. To check them locally, run ",
      );
      hint.append(element("code", "scribe docs --links --external"));
      details.append(hint);
    }
    details.scrollTop = 0;
  }

  function openReview() {
    showMode(true);
    if (!job) check(null, window.location.hash === "#build");
  }
  $("#check-folder").onclick = openReview;
  $("#back").onclick = () => showMode(false);
  if (["#folder", "#build"].includes(window.location.hash)) openReview();
  $("#folder-example").onclick = () => check();
  $("#build-example").onclick = () => compare();
  $("#remove-build").onclick = () => {
    pages.clear();
    build = null;
    comparison.hidden = true;
    report.disabled = true;
    worker.postMessage({ job: ++job, files });
  };
  $("#open-site").onclick = () => htmlPicker.click();
  htmlPicker.onchange = () => {
    if (htmlPicker.files.length) compare(htmlPicker.files);
    htmlPicker.value = "";
  };
  $("#open-folder").onclick = () => picker.click();
  picker.onchange = () => {
    if (picker.files.length) check(picker.files);
    picker.value = "";
  };
  $("#previous").onclick = () => select(selected - 1);
  $("#next").onclick = () => select(selected + 1);
  report.onclick = () =>
    download("scribe-links.json", json, "application/json");
}

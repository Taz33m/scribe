import { $, download, element, icon } from "./ui.js";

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

// A rename with no common prefix. Only the earlier folder explains this link.
const renameExample = example.map(({ path, text }) => ({
  path,
  text: text
    .replace(
      "[rollout](docs/launch.md#rollout)",
      "[schedule](docs/launch.md#first-departure)",
    )
    .replace(
      "Start with one Friday departure from Albany.",
      "Start with one Friday departure from Albany. Count passengers at each stop and send the totals to the dispatch office before midnight.",
    ),
}));
const previousExample = renameExample.map(({ path, text }) => ({
  path,
  text: text.replace("## Rollout plan", "## First departure"),
}));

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
}

export function setupFolder(worker) {
  const results = $("#results"),
    details = $("#details"),
    filters = $("#filters");
  const picker = $("#directory"),
    htmlPicker = $("#html-directory"),
    previousPicker = $("#previous-directory"),
    comparison = $("#comparison"),
    siteStatus = $("#site-status"),
    scopes = $("#scopes"),
    report = $("#report");
  let job = 0,
    json,
    files,
    sourceName,
    exampleMode,
    comparisonName,
    pendingComparison,
    review,
    scope,
    links,
    visible,
    selected;
  const modes = {
    editor: $("#back"),
    folder: $("#check-folder"),
    history: $("#history-example"),
    build: $("#build-example"),
  };
  let mode = "editor";
  function reviewMode() {
    return review?.history ? "history" : review?.site ? "build" : "folder";
  }
  function navigate(key, push = true) {
    mode = key;
    showMode(key !== "editor");
    for (const [name, button] of Object.entries(modes)) {
      if (key === name) button.setAttribute("aria-current", "page");
      else button.removeAttribute("aria-current");
    }
    const hash = key === "editor" ? "" : "#" + key;
    if (push && hash !== window.location.hash) {
      window.history.pushState(
        null,
        "",
        window.location.pathname + window.location.search + hash,
      );
    }
  }
  const documents = new Map();
  const comparisonDocs = new Map();

  function message(title, detail) {
    details.replaceChildren(element("h2", title), element("p", detail));
  }

  function failed(reason) {
    if (pendingComparison && json) {
      // Keep the current review usable when the second folder is invalid.
      pendingComparison = null;
      report.disabled = false;
      showComparison(reason);
      return;
    }
    comparison.hidden = true;
    $("#folder-status").textContent = "Review paused";
    message(
      "Could not check this folder",
      reason + " You can also run scribe docs --links locally.",
    );
  }

  async function check(selection, demo) {
    const id = ++job;
    exampleMode = !selection;
    sourceName = selection
      ? selection[0].webkitRelativePath?.split("/")[0] || "Folder"
      : "night-train";
    $("#folder-name").textContent = sourceName;
    $("#example-label").hidden = !!selection;
    $("#folder-example").hidden = !selection;
    modes.history.title = selection
      ? "Add previous folder"
      : "Compare versions";
    modes.build.title = selection ? "Add HTML folder" : "Compare a build";
    comparison.hidden = true;
    $("#folder-status").textContent = "Checking…";
    $("#position").textContent = "Link details";
    $("#next").disabled = $("#previous").disabled = report.disabled = true;
    filters.replaceChildren();
    results.replaceChildren();
    details.replaceChildren();
    documents.clear();
    comparisonDocs.clear();
    json =
      links =
      visible =
      review =
      comparisonName =
      pendingComparison =
      files =
        null;
    try {
      const source = selection
        ? await readFolder(selection)
        : demo === "history"
          ? renameExample
          : example;
      if (id !== job) return;
      files = source;
      for (const { path, text } of files)
        if (text != null) documents.set(path, text);
      if (demo) compare(demo);
      else worker.postMessage({ job: id, files });
    } catch (error) {
      if (id === job) failed(error.message);
    }
  }

  async function compare(kind, selection) {
    const id = ++job;
    const html = kind === "build";
    const name = selection
      ? selection[0].webkitRelativePath.split("/")[0]
      : html
        ? "site"
        : "night-train-v1";
    pendingComparison = { name };
    report.disabled = true;
    showComparison(html ? "Checking HTML…" : "Comparing versions…");
    try {
      const output = selection
        ? await readFolder(selection, html)
        : html
          ? exampleBuild
          : previousExample;
      if (id !== job) return;
      pendingComparison.output = output;
      if (html) worker.postMessage({ job: id, files, site: { files: output } });
      else
        worker.postMessage({
          job: id,
          files,
          previous: { files: output, revision: name },
        });
    } catch (error) {
      if (id === job) failed(error.message);
    }
  }

  function showComparison(status) {
    const { site, history } = review || {};
    comparison.hidden = false;

    $("#open-previous").hidden = $("#open-site").hidden =
      exampleMode || !!comparisonName || !!pendingComparison;
    $("#remove-previous").hidden = !history;
    $("#remove-build").hidden = !site;
    scopes.hidden = !site && !history;
    if (!site && !history) {
      siteStatus.textContent =
        status ||
        (exampleMode
          ? "Choose History to trace a rename or Build to check the published HTML."
          : "Compare with an earlier Markdown folder or the matching MkDocs or mdBook output.");
      return;
    }
    if (status) {
      siteStatus.textContent = status;
      return;
    }
    siteStatus.textContent = history
      ? `Compared with ${history.revision} · ${count(history.documents, "document")}`
      : [
          comparisonName,
          count(site.pages, "page"),
          count(site.checked, "link") + " checked",
          ...(site.uncertain ? [site.uncertain + " uncertain"] : []),
          site.skipped + " skipped",
        ].join(" · ");
    const counts = {
      markdown: review.links.length,
      changed: site && review.links.filter(changed).length,
      html: site && site.broken + site.uncertain,
      history: history?.suggested,
    };
    for (const button of scopes.children) {
      const n = counts[button.dataset.scope];
      button.hidden = n == null;
      button.querySelector("span").textContent = n;
      button.disabled = !n;
      button.onclick = () => showLinks(button.dataset.scope);
    }
  }

  worker.addEventListener("error", () => {
    if (job) failed("Reload the page to restart the engine.");
  });
  worker.addEventListener("message", ({ data }) => {
    if (data.job !== job) return;
    if (data.error) return failed(data.error);
    // Commit a replacement only after the engine has accepted the whole
    // comparison. A rejected picker must leave the previous evidence intact.
    if (pendingComparison) {
      comparisonName = pendingComparison.name;
      comparisonDocs.clear();
      for (const { path, text } of pendingComparison.output)
        if (text != null) comparisonDocs.set(path, text);
      pendingComparison = null;
    }
    json = data.json;
    report.disabled = false;
    review = JSON.parse(json);
    if (mode !== "editor") {
      navigate(reviewMode());
    }
    showComparison();
    showLinks(
      review.site?.findings.length && !review.links.length
        ? "html"
        : "markdown",
    );
  });

  function showLinks(key) {
    scope = key;
    const html = key === "html";
    for (const button of scopes.children)
      button.setAttribute("aria-pressed", button.dataset.scope === key);
    const site = review.site;
    links = review.links;
    if (html) links = site.findings;
    if (key === "changed") links = links.filter(changed);
    if (key === "history") links = links.filter((link) => link.history);
    const total = html ? site.broken + site.uncertain : 0;
    $("#folder-name").textContent = html ? comparisonName : sourceName;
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
      (link) => link.history || (changed(link) && link.status === "broken"),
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
        const title = element("h3", source);
        title.prepend(icon("file"));
        fragment.append(title);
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
      row
        .querySelector(".state")
        .prepend(icon(link.status === "uncertain" ? "alert" : link.status));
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

  function location(
    label,
    path,
    line,
    { column, url, source_status } = {},
    container = details,
    index = scope === "html" ? comparisonDocs : documents,
  ) {
    const caption = element("h3", label);
    const suffix = line ? ":" + line + (column ? ":" + column : "") : "";
    caption.append(element("bdi", path + suffix));
    container.append(caption);
    const text = index.get(path);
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
      container.append(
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
    container.append(excerpt);
  }

  function historyEvidence(history) {
    const pair = element("div", null, "history");
    const before = element("div");
    const after = element("div");
    after.dataset.status = "ok";
    location(
      "Previous target",
      history.previous_path,
      history.previous_line,
      {},
      before,
      comparisonDocs,
    );
    location("Current target", history.path, history.line, {}, after);
    pair.append(before, after);
    details.append(pair, element("p", history.reason, "source-reason"));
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
    if (!evidence)
      outcome.prepend(
        icon(link.status === "uncertain" ? "alert" : link.status),
      );
    details.replaceChildren(
      outcome,
      ...(link.history
        ? [element("span", "Repair from history", "history-note")]
        : []),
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
    if (link.history) historyEvidence(link.history);
    else if (link.target)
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
        const copy = element("button", "Copy", "primary");
        copy.prepend(icon("copy"));
        copy.setAttribute("aria-live", "polite");
        copy.onclick = async () => {
          try {
            await navigator.clipboard.writeText(link.suggestion);
            copy.textContent = "Copied";
          } catch {
            const selection = window.getSelection();
            if (selection) {
              selection.selectAllChildren(
                suggestion.querySelector(".suggestion"),
              );
              copy.textContent = "Selected";
            }
          }
        };
        caption.append(copy);
      }
      const suggestion = element("div", null, "fix");
      suggestion.append(
        caption,
        element("code", link.suggestion, "suggestion"),
      );
      details.append(suggestion);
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

  function removeComparison() {
    comparisonDocs.clear();
    comparisonName = pendingComparison = review = json = null;
    comparison.hidden = true;
    $("#position").textContent = "Link details";
    $("#next").disabled = $("#previous").disabled = true;
    filters.replaceChildren();
    results.replaceChildren();
    details.replaceChildren();
    report.disabled = true;
    worker.postMessage({ job: ++job, files });
  }
  function openMode(key, push = true) {
    if (key === "editor") return navigate(key, push);
    const desired = key === "history" || key === "build" ? key : null;
    if (exampleMode || !job) {
      const previousMode = reviewMode();
      navigate(key, push);
      if (!review || previousMode !== key) check(null, desired);
      return;
    }
    if (!desired) {
      navigate("folder", push);
      if ((comparisonName || pendingComparison) && files) removeComparison();
      return;
    }
    if (reviewMode() === desired) {
      navigate(key, push);
      return;
    }
    // Keep an open local tree when switching modes. Never open a picker
    // from the back/forward buttons or discard a draft on navigation.
    if (!files) {
      navigate("folder", push);
      if (push) picker.click();
      return;
    }
    if (mode === "editor" || !push) {
      const current = reviewMode();
      navigate(current, push);
      if (!push && current !== key)
        window.history.replaceState(null, "", "#" + current);
    }
    if (push) (desired === "build" ? htmlPicker : previousPicker).click();
  }
  for (const [key, button] of Object.entries(modes))
    button.onclick = () => openMode(key);
  function fromURL() {
    const name = window.location.hash.slice(1);
    openMode(Object.hasOwn(modes, name) ? name : "editor", false);
  }
  fromURL();
  window.addEventListener("popstate", fromURL);
  $("#folder-example").onclick = () => {
    navigate("folder");
    check();
  };
  $("#remove-build").onclick = $("#remove-previous").onclick = () => {
    navigate("folder");
    removeComparison();
  };
  $("#open-site").onclick = () => htmlPicker.click();
  htmlPicker.onchange = () => {
    if (htmlPicker.files.length) {
      compare("build", htmlPicker.files);
    }
    htmlPicker.value = "";
  };
  $("#open-previous").onclick = () => previousPicker.click();
  previousPicker.onchange = () => {
    if (previousPicker.files.length) {
      compare("history", previousPicker.files);
    }
    previousPicker.value = "";
  };
  $("#open-folder").onclick = () => picker.click();
  picker.onchange = () => {
    if (picker.files.length) {
      navigate("folder");
      check(picker.files);
    }
    picker.value = "";
  };
  $("#previous").onclick = () => select(selected - 1);
  $("#next").onclick = () => select(selected + 1);
  report.onclick = () =>
    download("scribe-links.json", json, "application/json");
}

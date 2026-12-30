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

## Refunds

Allow refunds until the day before departure.
Return to the [pilot overview](../README.md).`,
  },
];

const labels = {
  broken: "Broken",
  ok: "Valid",
  uncertain: "Uncertain",
  skipped: "Skipped",
};
const pageSize = 100;

async function readFolder(selection) {
  const files = [];
  const docs = [];
  let bytes = 0;
  const ignored = new Set(["node_modules", "target", "vendor"]);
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
    if (!/\.(md|markdown|mdx)$/i.test(path)) continue;
    bytes += file.size;
    docs.push({ file, entry });
    if (file.size > 1024 * 1024) throw Error(path + " exceeds 1 MiB.");
    if (docs.length > 1000 || bytes > 16 * 1024 * 1024)
      throw Error(
        "Choose up to 1,000 Markdown documents totaling 16 MiB or less.",
      );
  }
  if (!docs.length)
    throw Error("Choose a folder containing .md, .markdown or .mdx files.");

  // Validate the complete selection first. Only read the contents of Markdown files.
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

function showMode(folder) {
  for (const node of document.querySelectorAll(".folder-mode"))
    node.hidden = !folder;
  for (const node of document.querySelectorAll(".document-mode"))
    node.hidden = folder;
  $(folder ? "#open-folder" : "#check-folder").focus();
}

export function setupFolder(worker) {
  const results = $("#results"),
    details = $("#details"),
    filters = $("#filters");
  const picker = $("#directory"),
    report = $("#report");
  let job = 0,
    json,
    links,
    visible,
    selected;
  const documents = new Map();

  function message(title, detail) {
    details.replaceChildren(element("h2", title), element("p", detail));
  }

  function failed(reason) {
    $("#folder-status").textContent = "Review paused";
    message(
      "Could not check this folder",
      reason + " You can also run scribe docs --links locally.",
    );
  }

  async function check(selection) {
    const id = ++job;
    $("#folder-name").textContent = selection
      ? selection[0].webkitRelativePath?.split("/")[0] || "Folder"
      : "night-train";
    $("#example-label").hidden = !!selection;
    $("#folder-example").hidden = !selection;
    $("#folder-status").textContent = "Checking…";
    $("#position").textContent = "Link details";
    $("#next").disabled = $("#previous").disabled = report.disabled = true;
    filters.replaceChildren();
    results.replaceChildren();
    details.replaceChildren();
    documents.clear();
    json = links = visible = null;
    try {
      const files = selection ? await readFolder(selection) : example;
      if (id !== job) return;
      for (const { path, text } of files)
        if (text != null) documents.set(path, text);
      worker.postMessage({ job: id, files });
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
    const review = JSON.parse(json);
    links = review.links;
    $("#folder-status").textContent =
      review.documents + (review.documents === 1 ? " document" : " documents");
    if (!links.length) {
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
  });

  function filter(key) {
    for (const button of filters.children)
      button.setAttribute("aria-pressed", button.dataset.status === key);
    visible =
      key === "all" ? links : links.filter((link) => link.status === key);
    selected = -1;
    select(
      Math.max(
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

  function location(label, path, line, column, url) {
    const caption = element("h3", label);
    const suffix = line ? ":" + line + (column ? ":" + column : "") : "";
    caption.append(element("bdi", path + suffix));
    details.append(caption);
    const text = documents.get(path);
    if (!line || !text) return;
    const content = text.split("\n", line)[line - 1];
    if (content == null) return;
    const excerpt = element("pre", content, "excerpt");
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
    details.replaceChildren(
      element("span", labels[link.status], "label"),
      element("h2", link.reason),
      element("code", link.url || "(empty)", "destination"),
    );
    location("Source", link.source, link.line, link.column, link.url);
    if (link.target) location("Target", link.target, link.target_line);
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
    if (!job) check();
  }
  $("#check-folder").onclick = openReview;
  $("#back").onclick = () => showMode(false);
  if (window.location.hash === "#folder") openReview();
  $("#folder-example").onclick = () => check();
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

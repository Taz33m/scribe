import { $, element, download, icon } from "./ui.js";
import { setupFolder } from "./folder.js";

const editor = $("textarea"),
  mirror = $("#mirror"),
  panel = $("#panel");
const status = $("#status"),
  tabs = document.querySelectorAll("[data-view]");
const worker = new Worker("./worker.js", { type: "module" });
setupFolder(worker);
const maxBytes = 256 * 1024;
let revision = 0,
  timer,
  sample,
  saved,
  json,
  graph,
  view = "review";
let lines, offsets, sections, records, issues;

const reading = $("#reading");
const paper = $(".document-mode .paper");
let light = false;
function appearance(value) {
  light = value;
  paper.classList.toggle("light", light);
  const toggle = $("#theme");
  toggle.replaceChildren(
    icon(light ? "moon" : "sun"),
    element("span", light ? "Dark editor" : "Light editor"),
  );
  toggle.title = light ? "Use dark editor" : "Use light editor";
  toggle.setAttribute("aria-label", toggle.title);
}
try {
  appearance(localStorage.getItem("scribe-editor") !== "dark");
} catch {
  appearance(true);
}
$("#theme").onclick = () => {
  appearance(!light);
  try {
    localStorage.setItem("scribe-editor", light ? "light" : "dark");
  } catch {
    /* The in-memory preference still works in private browsing. */
  }
};

function position() {
  if (!reading.hidden || !lines || editor.classList.contains("plain")) return;
  const at =
    editor.selectionDirection === "backward"
      ? editor.selectionStart
      : editor.selectionEnd;
  let line = 0;
  while (line + 1 < offsets.length && offsets[line + 1] <= at) line++;
  $("#cursor").textContent =
    "Ln " +
    (line + 1) +
    ", Col " +
    ([...editor.value.slice(offsets[line], at)].length + 1);
}

for (const type of ["keyup", "click", "select", "selectionchange"])
  editor.addEventListener(type, position);

function showPreview(show) {
  $("#source").setAttribute("aria-pressed", !show);
  $("#preview").setAttribute("aria-pressed", show);
  $(".editor").hidden = show;
  reading.hidden = !show;
  if (!show) {
    reading.replaceChildren();
    position();
    return;
  }
  reading.textContent = "Rendering…";
  $("#cursor").textContent = "Preview · links and images inactive";
  worker.postMessage({ source: editor.value, revision, preview: true });
}

$("#source").onclick = () => {
  showPreview(false);
  editor.focus();
};
$("#preview").onclick = () => showPreview(true);

// Parse the Rust export in an inert template. Recreate only text and
// formatting nodes, never URL attributes, event handlers or user IDs.
function renderPreview(body) {
  const template = document.createElement("template");
  template.innerHTML = body;
  const tags = new Set(
    "h1 h2 h3 h4 h5 h6 p div pre blockquote strong em code ol ul li hr br span".split(
      " ",
    ),
  );
  function safe(node) {
    if (node.nodeType === Node.TEXT_NODE)
      return document.createTextNode(node.data);
    const tag = node.localName;
    if (tag === "img")
      return element("span", node.getAttribute("alt") || "Image", "image-alt");
    const el = element(tags.has(tag) ? tag : "span");
    if (tag === "a") el.className = "inline-link";
    if (tag === "ol") el.start = node.start;
    if (tag === "div") {
      for (const cls of [
        "custom-block",
        "block-header",
        "block-content",
        "todo",
      ]) {
        if (node.classList.contains(cls)) el.classList.add(cls);
      }
    }
    for (const child of node.childNodes) el.append(safe(child));
    return el;
  }
  const output = document.createDocumentFragment();
  for (const child of template.content.childNodes) output.append(safe(child));
  reading.replaceChildren(output);
  if (!reading.textContent.trim()) reading.textContent = "Nothing to preview.";
  reading.scrollTop = 0;
}

function jump(line) {
  showPreview(false);
  editor.focus();
  editor.setSelectionRange(
    offsets[line - 1],
    offsets[line - 1] + lines[line - 1].length,
  );
  editor.scrollTop =
    mirror.children[line - 1].offsetTop - editor.clientHeight / 3;
  editor.scrollLeft = 0;
  editor.scrollIntoView({ block: "nearest" });
}

function paint() {
  const flags = new Map(issues.map((d) => [d.location?.[0], d]));
  const titles = new Set(sections.map((s) => s.location.line));
  const blocks = new Set(records.map((r) => r.location.line));
  const fragment = document.createDocumentFragment();
  lines.forEach((text, i) => {
    const row = element("span", text, "line");
    row.dataset.line = i + 1;
    const flag = flags.get(i + 1);
    if (flag) {
      row.classList.add("flag");
      row.classList.toggle("task", flag.code === "missing-owner");
      if (flag.code === "broken-anchor") {
        const anchor = flag.message.split(": ")[1];
        const from = [...text].slice(0, flag.location[1] - 1).join("").length;
        const at = text.indexOf("](" + anchor + ")", from);
        if (at !== -1)
          row.replaceChildren(
            text.slice(0, at + 2),
            element("mark", anchor),
            text.slice(at + 2 + anchor.length),
          );
      }
    }
    row.classList.toggle("heading", titles.has(i + 1));
    row.classList.toggle(
      "directive",
      blocks.has(i + 1) || text.trim() === "!!!",
    );
    fragment.append(row);
  });
  mirror.replaceChildren(fragment);
  sync();
}

function sync() {
  mirror.scrollTop = editor.scrollTop;
  mirror.scrollLeft = editor.scrollLeft;
}
editor.addEventListener("scroll", sync);

function message(title, detail, cls) {
  const article = element("article", null, cls);
  article.append(element("h2", title), element("p", detail));
  panel.replaceChildren(article);
}

function update() {
  const source = editor.value;
  revision++;
  clearTimeout(timer);
  graph = json = null;
  sections = records = issues = [];
  $("#export").disabled = $("#preview").disabled = true;
  $("#count").textContent = "…";
  panel.replaceChildren();
  lines = source.split("\n");
  const large = lines.length > 5000 || new Blob([source]).size > maxBytes;
  editor.classList.toggle("plain", large);
  if (large) {
    $("#cursor").textContent = "Plain text";
    mirror.replaceChildren();
    message(
      "Document too large",
      "Use the Rust CLI for documents over 256 KiB or 5,000 lines. You can still save the Markdown.",
    );
    status.textContent = "Review paused";
    return;
  }
  let start = 0;
  offsets = lines.map((line) => {
    const offset = start;
    start += line.length + 1;
    return offset;
  });
  paint();
  position();
  status.textContent = "Checking…";
  timer = setTimeout(() => worker.postMessage({ source, revision }), 100);
}
// Inverse edits are valid only until the next direct edit or file change.
const repairs = [];
const receipt = $(".receipt");
function resetRepairs() {
  repairs.length = 0;
  receipt.hidden = true;
}
editor.addEventListener("input", () => {
  resetRepairs();
  update();
});
function replaceRange(start, length, replacement, description) {
  repairs.push({
    start,
    before: editor.value.slice(start, start + length),
    after: replacement,
    description,
  });
  if (repairs.length > 30) repairs.shift();
  editor.setRangeText(replacement, start, start + length, "end");
  receipt.hidden = false;
  $("#change").textContent = description;
  update();
}
$("#undo").onclick = () => {
  const edit = repairs.pop();
  if (!edit) return;
  editor.setRangeText(
    edit.before,
    edit.start,
    edit.start + edit.after.length,
    "end",
  );
  receipt.hidden = !repairs.length;
  $("#change").textContent = repairs.at(-1)?.description ?? "";
  update();
};

function failed(reason) {
  message("Could not analyze this document", reason);
  status.textContent = "Review unavailable";
}
worker.onerror = () => failed("Reload the page to restart the engine.");
worker.onmessage = ({ data }) => {
  if (data.revision !== revision) return;
  if (data.preview || data.body !== undefined) {
    if (!reading.hidden) {
      if (data.error) reading.textContent = data.error;
      else renderPreview(data.body);
    }
    return;
  }
  if (data.error) return failed(data.error);
  json = data.json;
  graph = JSON.parse(json);
  const entities = Object.values(graph.entities).sort(
    (a, b) => a.location?.line - b.location?.line,
  );
  sections = entities.filter((e) => e.entity_type === "Section");
  records = entities.filter((e) => e.metadata.block_type);
  issues = graph.diagnostics;
  $("#export").disabled = $("#preview").disabled = false;
  $("#count").textContent = issues.length;
  $("#count").classList.toggle("clean", !issues.length);
  status.textContent = [
    [sections.length, "section"],
    [records.length, "record"],
    [issues.length, "finding"],
  ]
    .map(([n, name]) => n + " " + name + (n === 1 ? "" : "s"))
    .join(" · ");
  paint();
  render();
  if (!reading.hidden) showPreview(true);
};

function repair(article, field, label, apply, previous) {
  const form = element("form");
  const edit = element("label", null, "edit");
  const submit = element("button", label);
  if (previous) {
    const removed = element("del", previous);
    removed.title = previous;
    const arrow = element("span", "→");
    arrow.setAttribute("aria-hidden", "true");
    edit.append(removed, arrow);
    submit.className = "primary";
    const target = element("button", null, "target");
    target.type = "button";
    const heading = () => sections[field.selectedIndex - 1];
    const showTarget = () => {
      const section = heading();
      target.hidden = !section;
      if (section) {
        const name = section.content || field.value;
        target.title = "Jump to " + name + " on line " + section.location.line;
        target.setAttribute("aria-label", target.title);
        target.replaceChildren(
          element("span", name),
          element("small", section.location.line),
        );
      }
    };
    field.onchange = showTarget;
    target.onclick = () => jump(heading().location.line);
    showTarget();
    form.append(target);
  } else {
    edit.append(element("span", "Owner:"));
  }
  edit.append(field);
  form.prepend(edit);
  form.append(submit);
  form.onsubmit = (event) => {
    event.preventDefault();
    if (!field.value.trim()) return field.focus();
    apply(field.value.trim());
  };
  article.append(form);
}

function finding(d) {
  const item = element("article");
  const symbol = element("span", null, "signal");
  const task = d.code === "missing-owner";
  if (task) item.className = "task";
  symbol.append(
    icon(task ? "owner" : d.code === "broken-anchor" ? "broken" : "alert"),
  );
  item.append(symbol);
  const [line, column] = d.location || [];
  if (line) {
    const button = element("button", "Line " + line, "jump");
    button.append(icon("arrow"));
    button.onclick = () => jump(line);
    item.append(button);
    const row = mirror.children[line - 1];
    const mark = () =>
      row?.classList.toggle("inspected", item.matches(":hover, :focus-within"));
    for (const event of ["pointerenter", "pointerleave", "focusin", "focusout"])
      item.addEventListener(event, mark);
  }
  if (d.code === "broken-anchor") {
    const anchor = d.message.split(": ")[1];
    const p = element("p", "No heading matches ");
    p.append(element("code", anchor), ".");
    item.append(element("h2", "Broken section link"), p);
    // Offer edits only for an unambiguous inline destination at this exact source position.
    const source = lines[line - 1];
    const from = [...source].slice(0, column - 1).join("").length;
    const match = /^\[[^\[\]]*\]\((#[^()\s]+)\)/.exec(source.slice(from));
    if (
      sections.length &&
      sections.length * issues.length <= 20000 &&
      match &&
      match[1] === anchor
    ) {
      const start =
        offsets[line - 1] + from + match[0].length - anchor.length - 1;
      const select = element("select");
      select.setAttribute("aria-label", "Target heading on line " + line);
      select.add(new Option("Choose a heading…", ""));
      for (const s of sections)
        select.add(
          new Option("#" + s.metadata.anchor, "#" + s.metadata.anchor),
        );
      const choices = sections.filter((s) =>
        ("#" + s.metadata.anchor).startsWith(anchor + "-"),
      );
      if (choices.length === 1) select.value = "#" + choices[0].metadata.anchor;
      select.required = true;
      repair(
        item,
        select,
        "Update link",
        (value) =>
          replaceRange(
            start,
            anchor.length,
            value,
            "Updated link on line " + line,
          ),
        anchor,
      );
    } else item.append(element("p", d.suggestion));
  } else if (d.code === "missing-owner") {
    const task = records.find((r) => r.location.line === line);
    item.append(
      element("h2", "Missing owner"),
      element("p", task?.content || d.message),
    );
    const owner = element("input");
    owner.setAttribute("aria-label", "Owner for task on line " + line);
    owner.placeholder = "@name";
    owner.required = true;
    owner.maxLength = 120;
    const at = offsets[line - 1] + lines[line - 1].length;
    repair(item, owner, "Assign owner", (value) =>
      replaceRange(
        at,
        0,
        "\nOwner: " + value,
        "Assigned owner on line " + line,
      ),
    );
  } else {
    item.append(element("h2", d.message));
    if (d.suggestion) item.append(element("p", d.suggestion));
  }
  return item;
}

function render() {
  tabs.forEach((button) =>
    button.setAttribute("aria-pressed", button.dataset.view === view),
  );
  if (!graph) return;
  panel.replaceChildren();
  panel.scrollTop = 0;
  mirror
    .querySelectorAll(".inspected")
    .forEach((row) => row.classList.remove("inspected"));
  if (view === "review") {
    if (!editor.value.trim())
      return message(
        "Start writing",
        "Paste Markdown or open a file to review it.",
      );
    if (!issues.length) {
      message(
        "No findings",
        "Local checks passed. External links were not visited.",
        "clean",
      );
      if (repairs.length) {
        const changes = element("ol", null, "changes");
        changes.setAttribute("aria-label", "Recent repairs");
        for (const edit of repairs) {
          const row = element("li");
          const label = element("div", edit.description);
          label.prepend(icon("ok"));
          const diff = element("code");
          if (edit.before) diff.append(element("del", edit.before), " → ");
          diff.append(element("ins", edit.after.trim()));
          row.append(label, diff);
          changes.append(row);
        }
        panel.append(changes);
      }
      return;
    }
    issues.slice(0, 100).forEach((d) => panel.append(finding(d)));
    if (issues.length > 100)
      panel.append(
        element(
          "p",
          "Showing the first 100 findings. Export JSON to see them all.",
        ),
      );
    return;
  }
  const isOutline = view === "outline";
  const entries = isOutline ? sections : records;
  if (!entries.length)
    return isOutline
      ? message(
          "No headings",
          "Start a line with # and a space to add a section.",
        )
      : message(
          "No records",
          "Start a block with !!! decision or !!! todo and close it with !!! on its own line.",
        );
  for (const e of entries) {
    const row = element("button", null, "row");
    const label = element("span", e.content);
    label.prepend(
      element(
        "b",
        isOutline
          ? "H" + e.metadata.level + " · #" + e.metadata.anchor
          : e.entity_type,
      ),
    );
    row.append(label, element("small", "L" + e.location.line + " ↗"));
    row.onclick = () => jump(e.location.line);
    panel.append(row);
  }
}
tabs.forEach(
  (button) =>
    (button.onclick = () => {
      view = button.dataset.view;
      render();
    }),
);

function load(source, name, isExample = true) {
  resetRepairs();
  $("#doc-example").hidden = !isExample;
  showPreview(false);
  editor.value = source;
  editor.setSelectionRange(0, 0);
  editor.scrollTop = editor.scrollLeft = 0;
  saved = editor.value;
  $("#filename").textContent = name;
  view = "review";
  tabs.forEach((b) => b.setAttribute("aria-pressed", b.dataset.view === view));
  update();
}
function replace(source, name, isExample = true) {
  if (saved === editor.value) return load(source, name, isExample);
  const dialog = $("#confirm");
  dialog.returnValue = "";
  dialog.onclose = () => {
    if (dialog.returnValue === "replace") load(source, name, isExample);
  };
  dialog.showModal();
}
$("#open").onclick = () => $("#file").click();
$("#file").onchange = async (event) => {
  const file = event.target.files[0];
  if (!file) return;
  event.target.value = "";
  if (file.size > maxBytes) {
    status.textContent = "File exceeds 256 KiB. Use the CLI.";
    return;
  }
  try {
    replace(
      new TextDecoder("utf-8", { fatal: true }).decode(
        await file.arrayBuffer(),
      ),
      file.name,
      false,
    );
  } catch {
    status.textContent = "Could not open file as UTF-8.";
  }
};
$("#reset").onclick = () => replace(sample, "night-train.md");

function save(extension, body, type) {
  const stem = $("#filename").textContent.replace(/\.(md|markdown|txt)$/i, "");
  download(stem + extension, body, type);
}
$("#save").onclick = () => save(".md", editor.value, "text/markdown");
$("#export").append(icon("save"));
$("#export").onclick = () => save(".json", json, "application/json");

try {
  const response = await fetch("./pkg/example.md");
  if (!response.ok) throw Error("Missing example");
  sample = await response.text();
  load(sample, "night-train.md");
  for (const selector of ["textarea", "#open", "#save", "#reset"])
    $(selector).disabled = false;
} catch {
  failed("Could not load the example. Try reloading the page.");
}

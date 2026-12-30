export const $ = (selector) => document.querySelector(selector);

export function element(tag, text, cls) {
  const node = document.createElement(tag);
  if (text != null) node.textContent = text;
  if (cls) node.className = cls;
  return node;
}

export function download(filename, body, type) {
  const a = element("a");
  a.href = URL.createObjectURL(new Blob([body], { type }));
  a.download = filename;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}

const paths = {
  editor:
    "M13 4H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-8M10 10l8-8 4 4-8 8-5 1z",
  folder: "M3 18V5a1 1 0 0 1 1-1h6l2 3h8a1 1 0 0 1 1 1v2M3 19l3-8h16l-3 8H3z",
  history: "M3 4v5h5M3.5 9a9 9 0 1 1 .7 8M12 7v5l3 2",
  build:
    "M3 4h18v16H3zM3 9h18M7 6.5h.1M10 6.5h.1M9 12l-3 2.5L9 17m6-5 3 2.5-3 2.5",
  save: "M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5",
  export:
    "M8 4H6a2 2 0 0 0-2 2v4l-2 2 2 2v4a2 2 0 0 0 2 2h2M16 4h2a2 2 0 0 1 2 2v4l2 2-2 2v4a2 2 0 0 1-2 2h-2M9 12h.5m2.5 0h.5m2.5 0h.5",
  arrow: "M6 18 18 6M7 6h11v11",
  reset: "M3 5v5h5M3 10a9 9 0 1 1 1 6",
  code: "m7 6-6 6 6 6M17 6l6 6-6 6M14 4l-4 16",
  preview:
    "M2 12S5.5 5 12 5s10 7 10 7-3.5 7-10 7S2 12 2 12Zm13 0a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z",
  sun: "M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0",
  moon: "M21 13a9 9 0 1 1-10-10 8 8 0 0 0 10 10Z",
  broken:
    "M7 12l-2 2a4 4 0 1 0 5 5l2-2m0-10 2-2a4 4 0 1 1 5 5l-2 2M4 4l3 3M10 2v3M2 10h3m12 7 3 3m-6-1v3m5-8h3",
  owner:
    "M13 21H4v-2a5 5 0 0 1 5-5h2a5 5 0 0 1 3 1m-1-8a4 4 0 1 1-8 0 4 4 0 0 1 8 0M19 11v6m-3-3h6",
  alert: "M12 8v5m0 3v.1M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0",
  ok: "m8 12 3 3 5-6M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0",
  skipped: "M8 12h8M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0",
  file: "M5 3h9l5 5v13H5ZM14 3v6h5M9 13h6m-6 4h4",
  copy: "M9 8h12v13H9ZM15 5V3H3v13h2",
  lock: "M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 5v2",
  left: "m14 6-6 6 6 6",
  right: "m10 6 6 6-6 6",
};

export function icon(name) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("viewBox", "0 0 24 24");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", paths[name]);
  svg.append(path);
  return svg;
}

for (const item of document.querySelectorAll("[data-icon]"))
  item.prepend(icon(item.dataset.icon));

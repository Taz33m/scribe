import init, { analyze, review_links } from "./pkg/scribe.js";

const ready = init();
self.onmessage = async ({ data: { revision, source, job, files, site } }) => {
  try {
    await ready;
    const json = files
      ? review_links(JSON.stringify({ files, site }))
      : analyze(source);
    self.postMessage({ revision, job, json });
  } catch (error) {
    self.postMessage({ revision, job, error: String(error) });
  }
};

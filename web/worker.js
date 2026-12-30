import init, { analyze, review_links, preview } from "./pkg/scribe.js";

const ready = init();
self.onmessage = async ({ data }) => {
  const { revision, source, job, files, site, previous } = data;
  try {
    await ready;
    if (data.preview) {
      self.postMessage({ revision, body: preview(source) });
      return;
    }
    const json = files
      ? review_links(JSON.stringify({ files, site, previous }))
      : analyze(source);
    self.postMessage({ revision, job, json });
  } catch (error) {
    self.postMessage({
      revision,
      job,
      preview: data.preview,
      error: String(error),
    });
  }
};

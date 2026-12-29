import init, { analyze } from "./pkg/scribe.js";

const ready = init();
self.onmessage = async ({ data: { revision, source } }) => {
  try {
    await ready;
    self.postMessage({ revision, json: analyze(source) });
  } catch (error) {
    self.postMessage({ revision, error: String(error) });
  }
};

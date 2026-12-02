import { configureMonacoYaml } from "monaco-yaml";
import {
  conf,
  language,
} from "monaco-editor/esm/vs/languages/definitions/yaml/yaml.js";
export function install(monaco, schemas) {
  // monaco-worker-manager uses the pre-0.57 worker options. Adapt them
  // to the bundled Monaco protocol without replacing the shared API.
  const editor = {
    ...monaco.editor,
    createWebWorker(options) {
      const worker = Promise.resolve(
        globalThis.MonacoEnvironment.getWorker("", options.label),
      ).then((worker) => {
        worker.postMessage("ignore");
        worker.postMessage(options.createData);
        return worker;
      });
      return monaco.editor.createWebWorker({
        worker,
        host: options.host,
        keepIdleModels: options.keepIdleModels,
      });
    },
  };
  const yaml = configureMonacoYaml({ ...monaco, editor }, { enableSchemaRequest: false });
  // Follow the page's schema registry. Referenced schemas have an empty
  // fileMatch and are only reached through $ref.
  schemas.subscribe((list) => {
    yaml.update({ ...yaml.getOptions(), schemas: list });
  });
  monaco.languages.setLanguageConfiguration("yaml", conf);
  monaco.languages.setMonarchTokensProvider("yaml", language);
}

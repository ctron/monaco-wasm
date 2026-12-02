// Small bridge imported by the monaco-wasm crate through wasm-bindgen.
//
// build.mjs prepends three generated declarations to this file:
//   MONACO_CSS      editor stylesheet text, with fonts inlined as data URLs
//   WORKER_SOURCES  { editor, json }: self-contained classic worker scripts
//   loadMonaco()    evaluates the bundled Monaco module and returns its API
//
// Importing this module performs no browser work. Everything happens on the
// first getEditorApi() call.

const ENVIRONMENT_MARKER = Symbol.for("monaco-wasm.environment");

let editorApi = null;
let monaco = null;
const modules = new Set();
const moduleWorkers = new Map();
export function unregisterModuleWorker(label) { moduleWorkers.delete(label); }
export function moduleRegistered(id) { return modules.has(id); }
export function markModuleRegistered(id) { modules.add(id); }
export function getMonaco() { getEditorApi(); return monaco; }
export function registerModuleWorker(label, factory) {
  if (!label || workerKind(label) !== null || moduleWorkers.has(label)) {
    throw new Error(`monaco-wasm: worker label already registered or invalid: "${label}"`);
  }
  moduleWorkers.set(label, factory);
}
const workerUrls = new Map();
let activeRelays = 0;

// Schema registry shared by every editor and language service on the page.
// Schemas are keyed by URI and reference-counted, so editors can share a
// schema (for example one that others `$ref`). A schema attaches to the
// models listed in its fileMatch; referenced schemas have none and are only
// reached through `$ref`.
let modelCounter = 0;
let schemaCounter = 0;
const schemas = new Map(); // uri -> { text, schema, count }
const modelSchemas = new Map(); // model URI -> { root: uri | null, uris }
const schemaListeners = new Set();

function schemaList() {
  const fileMatches = new Map();
  for (const [modelUri, { root }] of modelSchemas) {
    if (root === null) {
      continue;
    }
    const list = fileMatches.get(root) ?? [];
    list.push(modelUri);
    fileMatches.set(root, list);
  }
  return [...schemas].map(([uri, { schema }]) => ({
    uri,
    fileMatch: fileMatches.get(uri) ?? [],
    schema,
  }));
}

function notifySchemas() {
  const list = schemaList();
  for (const listener of schemaListeners) {
    listener(list);
  }
}

function releaseModelSchemas(modelUri) {
  const previous = modelSchemas.get(modelUri);
  if (previous === undefined) {
    return;
  }
  modelSchemas.delete(modelUri);
  for (const uri of previous.uris) {
    const entry = schemas.get(uri);
    entry.count -= 1;
    if (entry.count === 0) {
      schemas.delete(uri);
    }
  }
}

/** Creates a model with a URI unique to this page, for schema association. */
export function createEditorModel(value, language) {
  getEditorApi();
  modelCounter += 1;
  const uri = monaco.Uri.parse(`inmemory://monaco-wasm/editor-${modelCounter}`);
  return monaco.editor.createModel(value, language, uri);
}

/**
 * Associates schemas with a model, replacing its previous ones. With
 * `hasRoot`, the first entry is attached to the model; the others are only
 * reachable through `$ref`. An empty root URI is replaced by a generated one.
 * Returns an error message, without changing anything, for invalid input.
 */
export function setModelSchema(model, hasRoot, uris, texts) {
  const modelUri = model.uri.toString();
  const previous = modelSchemas.get(modelUri);
  const entries = [];
  for (let index = 0; index < texts.length; index += 1) {
    let uri = uris[index];
    if (hasRoot && index === 0 && uri === "") {
      schemaCounter += 1;
      uri = `inmemory://monaco-wasm/schema-${schemaCounter}.json`;
    }
    let schema;
    try {
      schema = JSON.parse(texts[index]);
    } catch (error) {
      return `schema ${uri} is not valid JSON: ${error.message}`;
    }
    const existing = schemas.get(uri);
    const ownCount = previous !== undefined && previous.uris.includes(uri) ? 1 : 0;
    if (existing !== undefined && existing.count > ownCount && existing.text !== texts[index]) {
      return `schema ${uri} is already registered with different content`;
    }
    entries.push({ uri, text: texts[index], schema });
  }
  releaseModelSchemas(modelUri);
  for (const { uri, text, schema } of entries) {
    const entry = schemas.get(uri);
    if (entry === undefined) {
      schemas.set(uri, { text, schema, count: 1 });
    } else {
      entry.count += 1;
    }
  }
  modelSchemas.set(modelUri, {
    root: hasRoot ? entries[0].uri : null,
    uris: entries.map(({ uri }) => uri),
  });
  notifySchemas();
  return undefined;
}

/** Removes the schemas of a model. No-op if it has none. */
export function clearModelSchema(model) {
  const modelUri = model.uri.toString();
  if (modelSchemas.has(modelUri)) {
    releaseModelSchemas(modelUri);
    notifySchemas();
  }
}

/** Number of registered schema URIs; used by leak tests. */
export function registeredSchemaCount() {
  return schemas.size;
}

const schemaRegistry = Object.freeze({
  /**
   * Calls `listener(list)` now and after every change, with entries shaped
   * like Monaco's `{ uri, fileMatch, schema }`. Returns an unsubscribe function.
   */
  subscribe(listener) {
    schemaListeners.add(listener);
    listener(schemaList());
    return () => schemaListeners.delete(listener);
  },
});

/** The schema registry, for modules that provide language services. */
export function getSchemaRegistry() {
  return schemaRegistry;
}

// Feeds the registry to the bundled JSON service, keeping schemas that the
// application configured directly through `jsonDefaults`.
function installJsonSchemas() {
  const managed = new Set();
  schemaListeners.add((list) => {
    const current = monaco.jsonDefaults.diagnosticsOptions;
    const foreign = (current.schemas ?? []).filter(({ uri }) => !managed.has(uri));
    list.forEach(({ uri }) => managed.add(uri));
    monaco.jsonDefaults.setDiagnosticsOptions({ ...current, schemas: [...foreign, ...list] });
  });
}

function workerKind(label) {
  switch (label) {
    case "editorWorkerService":
      return "editor";
    case "json":
      return "json";
    default:
      return null;
  }
}

function workerUrl(kind) {
  let url = workerUrls.get(kind);
  if (url === undefined) {
    const blob = new Blob([WORKER_SOURCES[kind]], { type: "text/javascript" });
    url = URL.createObjectURL(blob);
    workerUrls.set(kind, url);
  }
  return url;
}

function installEnvironment() {
  const existing = globalThis.MonacoEnvironment;
  if (existing !== undefined) {
    if (existing && existing[ENVIRONMENT_MARKER]) {
      return;
    }
    throw new Error(
      "monaco-wasm: a foreign MonacoEnvironment is already defined. " +
        "The bundled runtime cannot share a page with a separately configured Monaco.",
    );
  }
  globalThis.MonacoEnvironment = {
    [ENVIRONMENT_MARKER]: true,
    getWorker(_moduleId, label) {
      const factory = moduleWorkers.get(label);
      if (factory) return factory();
      const kind = workerKind(label);
      if (kind === null) {
        throw new Error(`monaco-wasm: no bundled worker for label "${label}"`);
      }
      return new Worker(workerUrl(kind), { name: label });
    },
  };
}

function installStyles() {
  const style = document.createElement("style");
  style.setAttribute("data-monaco-wasm", "");
  style.textContent = MONACO_CSS;
  document.head.appendChild(style);
}

/**
 * Initializes the runtime on first use and returns the `monaco.editor` API.
 * Throws if the page is not a browser document or the environment conflicts.
 */
export function getEditorApi() {
  if (editorApi !== null) {
    return editorApi;
  }
  if (typeof document === "undefined" || typeof Worker === "undefined") {
    throw new Error("monaco-wasm: a browser document with Web Worker support is required");
  }
  installEnvironment();
  installStyles();
  monaco = loadMonaco();
  editorApi = monaco.editor;
  installJsonSchemas();
  return editorApi;
}

/**
 * Forwards model content changes to `callback(versionId, isFlush)` from a
 * microtask, in FIFO order. After `detach()`, queued and future events are
 * dropped and the callback reference is released.
 */
export class ChangeRelay {
  constructor(callback) {
    this.callback = callback;
    this.active = true;
    activeRelays += 1;
  }

  subscribe(model) {
    return model.onDidChangeContent((event) => {
      if (!this.active) {
        return;
      }
      const versionId = event.versionId;
      const isFlush = event.isFlush;
      queueMicrotask(() => {
        const callback = this.callback;
        if (this.active && callback !== null) {
          callback(versionId, isFlush);
        }
      });
    });
  }

  detach() {
    if (this.active) {
      this.active = false;
      this.callback = null;
      activeRelays -= 1;
    }
  }
}

/** Number of relays not yet detached; used by leak tests. */
export function activeRelayCount() {
  return activeRelays;
}

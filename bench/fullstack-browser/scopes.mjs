import ts from "../typescript.mjs";
import { createHash, randomUUID } from "node:crypto";
import { nuxtSubmitBasis, nuxtSubmitCode } from "./navigation.mjs";

const hash = (source) => createHash("sha256").update(source).digest("hex");
const primitives = new Set(["String", "encodeURIComponent"]);
// The browser registers this exact installResourceObserver wrapper, not its captured callback.
const resourceListenerSha256 = "1e87ba4c3289d40f2f6ef9075effebe0535fc0d5726a6fd124c58fa8b5b84540";
const resourceFetchSha256 = "86f79db6a994131c6551605af469903f27ff0c3397976d69bcc99a1ecead049f";
// Exact call sites relative to Chromium's FunctionLocation for the pinned
// single-line functions. Order is the synchronous native Fetch stack.
const nuxtCallOffsets = { forward: 11, raw: 1398, request: 19, helper: 118, listener: 23 };

// Reads a mounted callback; it never calls a submit handler or installs one.
function mountedHandler() {
  const form = document.querySelector(".marketplace__alert form");
  if (!form) return null;
  const key = Object.keys(form).find((value) => value.startsWith("__reactProps$"));
  return key && form[key]?.onSubmit;
}

function mountedNuxtForm(origin, action) {
  const forms = document.querySelectorAll(".marketplace__alert form");
  const form = forms[0];
  if (forms.length !== 1 || !(form instanceof HTMLFormElement) || form.method !== "post") return null;
  const url = new URL(form.action);
  return url.origin === origin && url.pathname === action ? form : null;
}

export function parseNativeFunction(source) {
  const file = ts.createSourceFile("native-function.js", `(${source})`, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
  return file.parseDiagnostics.length ? null : file;
}
function visit(node, fn) { fn(node); ts.forEachChild(node, (child) => visit(child, fn)); }
function unparenthesized(node) {
  while (node && ts.isParenthesizedExpression(node)) node = node.expression;
  return node;
}
function functionRoot(file) {
  const root = unparenthesized(file.statements[0]?.expression);
  return root && ts.isFunctionLike(root) ? root : null;
}
function calls(file) {
  const result = [];
  const root = functionRoot(file);
  if (!root) return result;
  const scan = (node) => {
    if (node !== root && ts.isFunctionLike(node)) return;
    if (ts.isCallExpression(node)) result.push(node);
    ts.forEachChild(node, scan);
  };
  scan(root);
  return result;
}
function explicitPost(node) {
  const options = node.arguments[1];
  if (!options || !ts.isObjectLiteralExpression(options)
    || !options.properties.every((p) => ts.isShorthandPropertyAssignment(p)
      || ts.isPropertyAssignment(p) && (ts.isIdentifier(p.name) || ts.isStringLiteralLike(p.name)))) return false;
  const methods = options.properties.filter((p) => p.name.text === "method");
  return methods.length === 1 && ts.isPropertyAssignment(methods[0])
    && ts.isStringLiteralLike(methods[0].initializer) && methods[0].initializer.text === "POST";
}
function identifiers(node) {
  const names = new Set();
  visit(node, (value) => {
    if (ts.isIdentifier(value) && !(ts.isPropertyAccessExpression(value.parent) && value.parent.name === value)) names.add(value.text);
  });
  return names;
}
function localBindings(reference) {
  const names = new Set();
  const collect = (name) => {
    if (ts.isIdentifier(name)) names.add(name.text);
    else if (ts.isObjectBindingPattern(name) || ts.isArrayBindingPattern(name)) {
      for (const value of name.elements) if (ts.isBindingElement(value)) collect(value.name);
    }
  };
  const lexicalScope = (node) => ts.isBlock(node) || ts.isSourceFile(node) || ts.isCatchClause(node)
    || ts.isForStatement(node) || ts.isForInStatement(node) || ts.isForOfStatement(node) || ts.isCaseBlock(node);
  const scan = (node, root, hoisted) => {
    if (node !== root && ts.isFunctionLike(node)) {
      if (!hoisted && ts.isFunctionDeclaration(node) && node.name) collect(node.name);
      return;
    }
    if (!hoisted && node !== root && lexicalScope(node)) return;
    if (ts.isVariableDeclaration(node) && (!hoisted || ts.isVariableDeclarationList(node.parent) && !(node.parent.flags & ts.NodeFlags.BlockScoped))) collect(node.name);
    ts.forEachChild(node, (child) => scan(child, root, hoisted));
  };
  for (let node = reference.parent; node; node = node.parent) {
    if (ts.isFunctionLike(node)) {
      for (const parameter of node.parameters) collect(parameter.name);
      if (node.name && ts.isIdentifier(node.name)) collect(node.name);
      if (node.body) scan(node.body, node.body, true);
    }
    if (lexicalScope(node)) scan(node, node, false);
    if (ts.isCatchClause(node) && node.variableDeclaration) collect(node.variableDeclaration.name);
  }
  return names;
}

// A small, pure expression reader, not eval. Unsupported syntax stays unresolved.
export function resolveNativeURL(node, variables) {
  if (ts.isStringLiteralLike(node)) return node.text;
  if (ts.isIdentifier(node)) return variables.get(node.text);
  if (ts.isPropertyAccessExpression(node) && ["params", "id", "locale"].includes(node.name.text)) return resolveNativeURL(node.expression, variables)?.[node.name.text];
  if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.PlusToken) {
    const left = resolveNativeURL(node.left, variables), right = resolveNativeURL(node.right, variables);
    if (typeof left === "string" && typeof right === "string") return left + right;
  }
  if (ts.isTemplateExpression(node)) {
    let result = node.head.text;
    for (const span of node.templateSpans) {
      const value = resolveNativeURL(span.expression, variables);
      if (typeof value !== "string") return undefined;
      result += value + span.literal.text;
    }
    return result;
  }
  if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && primitives.has(node.expression.text) && node.arguments.length === 1) {
    const value = resolveNativeURL(node.arguments[0], variables);
    if (typeof value === "string") return node.expression.text === "String" ? value : encodeURIComponent(value);
  }
  return undefined;
}

export function scopedDestination(app, value, base, action) {
  if (typeof value !== "string") return null;
  let url, form;
  try { url = new URL(value, base); form = new URL(action, base); } catch { return null; }
  if (url.origin !== form.origin || url.origin !== new URL(base).origin || url.username || url.password || url.hash) return null;
  if (app === "tanstack-start") return /^\/_serverFn\/[a-f0-9]{64}$/.test(url.pathname) && !url.search ? url.pathname : null;
  const match = /^\/marketplace\/(en-US|fr-FR|de-DE)\/(item_[1-9]\d*)$/.exec(form.pathname);
  return app === "nuxt" && match && url.pathname === `/api/marketplace/${match[2]}` && !url.search ? url.pathname : null;
}

export async function inspectScopedBinding(cdp, app, base, action, window = null) {
  const group = `native-binding-${randomUUID()}`, trace = [], seen = new Set();
  const sites = {};
  const evaluate = async (expression) => (await cdp.send("Runtime.evaluate", {
    expression, objectGroup: group, returnByValue: false, silent: true,
    ...(window ? { uniqueContextId: window.native.uniqueId } : {}),
  })).result;
  const call = async (id, declaration) => (await cdp.send("Runtime.callFunctionOn", {
    objectId: id, functionDeclaration: declaration, returnByValue: true, silent: true,
  })).result?.value;
  const source = (id) => call(id, "function(){return Function.prototype.toString.call(this)}");
  const binding = async (id, name) => {
    const properties = await cdp.send("Runtime.getProperties", { objectId: id, ownProperties: true });
    const scopes = properties.internalProperties?.find((entry) => entry.name === "[[Scopes]]")?.value?.objectId;
    if (!scopes) return null;
    const list = await cdp.send("Runtime.getProperties", { objectId: scopes, ownProperties: true });
    for (const slot of list.result.filter((entry) => /^\d+$/.test(entry.name)).slice(0, 8)) {
      if (!slot.value?.objectId) continue;
      const values = await cdp.send("Runtime.getProperties", { objectId: slot.value.objectId, ownProperties: true });
      const value = values.result.find((entry) => entry.name === name)?.value;
      if (value) return value;
    }
    return null;
  };
  const sameObject = async (left, right) => (await cdp.send("Runtime.callFunctionOn", {
    objectId: left, arguments: [{ objectId: right }],
    functionDeclaration: "function(other){return this===other}", returnByValue: true, silent: true,
  })).result?.value === true;
  const nuxtRegistration = async () => {
    const form = await evaluate(`(${mountedNuxtForm.toString()})(${JSON.stringify(new URL(base).origin)},${JSON.stringify(action)})`);
    if (!form?.objectId) return null;
    const { node } = await cdp.send("DOM.describeNode", { objectId: form.objectId });
    if (window && node.backendNodeId !== window.form.backendNodeId) return null;
    const { listeners } = await cdp.send("DOMDebugger.getEventListeners", { objectId: form.objectId, depth: 0, pierce: false });
    const submits = listeners.filter((row) => row.type === "submit");
    if (submits.length !== 1) return null;
    const [row] = submits;
    if (row.backendNodeId !== node.backendNodeId || row.useCapture || row.passive || row.once
      || row.originalHandler?.type !== "function" || !row.originalHandler.objectId) return null;
    return { handler: row.originalHandler.objectId, form: form.objectId, node: node.backendNodeId };
  };
  const nuxtSubmit = async (id, file, form) => {
    // The mounted listener prevents the default and calls its lexical helper with
    // this form and the lifetime signal. A handler for another form is not evidence.
    const root = functionRoot(file), body = root?.body, event = root?.parameters[0]?.name;
    if (!body || !event || !ts.isIdentifier(event)) return null;
    const expressions = ts.isBlock(body)
      ? body.statements.map((s) => ts.isExpressionStatement(s) ? unparenthesized(s.expression) : null)
      : [unparenthesized(body)];
    const [first] = expressions;
    const effects = expressions.length === 1 && first && ts.isBinaryExpression(first) && first.operatorToken.kind === ts.SyntaxKind.CommaToken
      ? [first.left, first.right] : expressions;
    const prevent = unparenthesized(effects[0]), next = unparenthesized(effects[1]);
    const submit = next && ts.isVoidExpression(next) ? unparenthesized(next.expression) : next;
    if (effects.length !== 2 || !prevent || !submit || !ts.isCallExpression(prevent) || !ts.isCallExpression(submit)
      || !ts.isPropertyAccessExpression(prevent.expression) || !ts.isIdentifier(prevent.expression.expression)
      || prevent.expression.expression.text !== event.text || prevent.expression.name.text !== "preventDefault" || prevent.arguments.length
      || !ts.isIdentifier(submit.expression) || submit.arguments.length !== 2) return null;
    const [target, signal] = submit.arguments, locals = localBindings(submit);
    if (!ts.isIdentifier(target) || locals.has(target.text) || locals.has(submit.expression.text)
      || !ts.isPropertyAccessExpression(signal) || signal.name.text !== "signal") return null;
    const captured = await binding(id, target.text);
    if (!captured?.objectId || !await sameObject(captured.objectId, form)) return null;
    const helper = await binding(id, submit.expression.text);
    return helper?.type === "function" ? helper.objectId : null;
  };
  const recordSite = async (id, name) => {
    if (!window) return true;
    const { internalProperties } = await cdp.send("Runtime.getProperties", { objectId: id, ownProperties: true });
    const location = internalProperties?.find((p) => p.name === "[[FunctionLocation]]")?.value?.value;
    if (!location || !/^\d{1,16}$/.test(location.scriptId) || ![location.lineNumber, location.columnNumber]
      .every((n) => Number.isSafeInteger(n) && n >= 0)) return false;
    sites[name] = { scriptId: location.scriptId, lineNumber: location.lineNumber, columnNumber: location.columnNumber + nuxtCallOffsets[name] };
    return true;
  };
  const matches = async (id, name) => {
    const text = id && await source(id);
    return typeof text === "string" && hash(text) === nuxtSubmitCode[name] && await recordSite(id, name);
  };
  const lexicalFunction = async (id, name) => {
    const value = await binding(id, name);
    return value?.type === "function" ? value.objectId : null;
  };
  const nuxtRequest = async (request) => {
    if (!await matches(request, "request")) return false;
    // These lexical slots belong to the exact emitted bodies above, not arbitrary functions with similar names.
    const raw = await lexicalFunction(request, "a");
    if (!await matches(raw, "raw")) return false;
    const forward = await lexicalFunction(raw, "t");
    if (!await matches(forward, "forward")) return false;
    const receiver = await binding(forward, nuxtSubmitCode.receiver), global = await evaluate("globalThis");
    if (!receiver?.objectId || !global?.objectId || !await sameObject(receiver.objectId, global.objectId)) return false;
    const fetch = (await cdp.send("Runtime.callFunctionOn", {
      objectId: receiver.objectId, functionDeclaration: 'function(){return Object.getOwnPropertyDescriptor(this,"fetch")?.value}',
      objectGroup: group, returnByValue: false, silent: true,
    })).result;
    if (fetch?.type !== "function" || !fetch.objectId) return false;
    const text = await source(fetch.objectId);
    if (text === "function fetch() { [native code] }") return true;
    if (typeof text !== "string" || hash(text) !== resourceFetchSha256) return false;
    const native = await lexicalFunction(fetch.objectId, "fetch");
    return Boolean(native && await source(native) === "function fetch() { [native code] }");
  };
  const nuxtEndpoint = async (id) => {
    const text = id && await source(id);
    // Bind control flow before reading the URL; POST-shaped syntax alone proves nothing.
    if (typeof text !== "string" || hash(text) !== nuxtSubmitCode.helper || !await recordSite(id, "helper")) return null;
    const file = parseNativeFunction(text);
    if (!file) return null;
    const posts = calls(file).filter(explicitPost);
    if (posts.length !== 1 || !ts.isIdentifier(posts[0].expression)) return null;
    const [post] = posts, variables = new Map();
    for (const name of identifiers(post.arguments[0])) {
      if (primitives.has(name)) continue;
      const value = await binding(id, name);
      if (value?.type === "string") variables.set(name, value.value);
      else if (value?.objectId) variables.set(name, await call(value.objectId,
        'function(){return {params:{id:typeof this.params?.id==="string"?this.params.id:null}}}'));
    }
    const path = scopedDestination(app, resolveNativeURL(post.arguments[0], variables), base, action);
    if (!path || !await nuxtRequest(await lexicalFunction(id, post.expression.text))) return null;
    trace.push({ sha256: nuxtSubmitCode.helper, depth: 1, parentSha256: nuxtSubmitCode.listener });
    return { path, transport: "fetch", basis: nuxtSubmitBasis, endpointSha256: hash(new URL(path, base).href),
      requestFunctionSha256: nuxtSubmitCode.request, rawFunctionSha256: nuxtSubmitCode.raw,
      forwardFunctionSha256: nuxtSubmitCode.forward, trace: [...trace] };
  };
  const walk = async (id, depth, edge = {}) => {
    if (!id || seen.has(id) || depth > 3 || seen.size >= 24) return null;
    seen.add(id);
    const text = await source(id);
    if (typeof text !== "string" || text.includes("[native code]")) return null;
    const file = parseNativeFunction(text);
    if (!file) return null;
    const sha256 = hash(text);
    trace.push({ sha256, depth, ...edge });
    const serverPath = app === "tanstack-start"
      ? scopedDestination(app, await call(id, 'function(){return typeof this.url==="string"?this.url:null}'), base, action) : null;
    if (serverPath) return { path: serverPath, transport: "fetch", basis: "mounted-handler-call-graph-native-server-function-url", trace: [...trace] };
    for (const node of calls(file)) {
      if (!ts.isIdentifier(node.expression) || localBindings(node).has(node.expression.text) || primitives.has(node.expression.text) || node.expression.text === "fetch") continue;
      const value = await binding(id, node.expression.text);
      if (value?.type === "function") {
        const result = await walk(value.objectId, depth + 1, { parentSha256: sha256, callee: node.expression.text });
        if (result) return result;
      }
    }
    return null;
  };
  try {
    let observed = null;
    if (app === "nuxt") {
      const registration = await nuxtRegistration();
      if (registration) {
        let id = registration.handler, text = await source(id);
        if (typeof text === "string" && hash(text) === resourceListenerSha256) {
          const callback = await binding(id, "callback");
          id = callback?.type === "function" ? callback.objectId : null;
          text = id ? await source(id) : null;
        }
        const file = typeof text === "string" && hash(text) === nuxtSubmitCode.listener && parseNativeFunction(text);
        const helper = file && await nuxtSubmit(id, file, registration.form);
        if (helper && await recordSite(id, "listener")) {
          trace.push({ sha256: nuxtSubmitCode.listener, depth: 0 });
          const candidate = await nuxtEndpoint(helper);
          const current = candidate && await nuxtRegistration();
          if (current && current.node === registration.node && await sameObject(current.handler, registration.handler)) observed = candidate;
        }
      }
    } else {
      const remote = await evaluate(`(${mountedHandler.toString()})()`);
      if (remote?.type === "function") observed = await walk(remote.objectId, 0);
    }
    return { binding: observed, trace, reason: observed ? null : "No supported endpoint resolved from the mounted native handler",
      ...(observed && window && app === "nuxt" ? { sites: Object.keys(nuxtCallOffsets).map((name) => sites[name]) } : {}) };
  } finally { await cdp.send("Runtime.releaseObjectGroup", { objectGroup: group }); }
}

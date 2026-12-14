import { patchOf, snapshotOf } from "./feed.js";
export function start(shared,baseURIOf,trustedHTML,queryAll,attrOf,styleOf,modulesOf,idOf,hasAttr,parentElementOf,holds,elementOwn,localNameOf,serve,childNodesOf,markCurrent,sweep,PART_AGAIN,matchesOf,childrenOf,inPage,fromHere,readLater,queryOne,anchorOf,named,served,drawn,markupOf,stateOf,markTyped,focusOn,formCall,deferWholeRead,reload,notePart,partSent,textOf,navigation,typedIn,scrolledIn,sideways,readAgainLater,closestOf,tagsIn,outerOf,frameOf,comparable,drew,refName,attributesOf,scan,refChanges,nodeNameOf,scrollOf,NAV) {
function subscribe(url, handlers, { signal } = {}) {
  if (signal?.aborted) return;
  // A retained subscription must keep its feed when a same-document navigation changes the URL.
  const base = baseURIOf(document);
  /** @type {EventSource | null} */
  let source = null;
  /** @type {AbortController | null} */
  let request = null;
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let timer;
  let seq = 0;
  let failures = 0;
  let quick = true;
  // Snapshots in a row whose own cursor the stream refused as it opened.
  let refused = 0;
  // Snapshots in a row whose stream then sent a patch that is not one.
  let rejected = 0;
  const status = handlers.status ?? (() => {});
  signal?.addEventListener(
    "abort",
    () => {
      clearTimeout(timer);
      request?.abort();
      source?.close();
    },
    { once: true },
  );

  /** @param {() => void} next @param {number} ms */
  function later(next, ms) {
    if (signal?.aborted) return;
    clearTimeout(timer);
    timer = setTimeout(next, ms);
  }

  /** Runs `next` after a backoff that grows with `times`. @param {() => void} next @param {number} times */
  function wait(next, times, jitter = 0) {
    later(next, Math.min(30_000, 500 * 2 ** times + jitter));
  }

  /**
   * Runs `next` after a backoff that doubles every second failure in a row: 1, 1, 1, 2, 2, 4, 4 s
   * and on to 30 s, for a failed snapshot and a failed stream alike.
   * @param {() => void} next
   */
  function retry(next) {
    // A restart can drop everyone together. Spread retries only after the immediate one.
    wait(next, Math.max(1, (failures += 1) >> 1), quick ? 0 : Math.random() * 250);
  }

  /** Keep credit for quiet live time when a new snapshot is needed. @param {number} age */
  function rearm(age) {
    if (age >= 1000) {
      failures = 0;
      quick = true;
    }
  }

  /** @param {boolean} [shown] the status already says `syncing` */
  async function sync(shown = false) {
    source?.close();
    source = null;
    request?.abort();
    if (signal?.aborted) return;
    if (!shown) status("syncing");
    if (signal?.aborted) return;
    const current = (request = new AbortController());
    try {
      const res = await fetch(new URL(url, base), { headers: { accept: "application/json" }, signal: current.signal });
      if (!res.ok) throw new Error(`corten: feed ${url} answered ${res.status}`);
      const snap = snapshotOf(await res.json());
      if (!snap) throw new Error(`corten: feed ${url} sent no snapshot`);
      // A resnapshot after a quick retry is not proof that its stream made progress.
      if (quick) failures = 0;
      seq = snap.seq;
      // The rows are the server's own type, which the runtime does not check (`Row` is erased).
      handlers.snapshot(/** @type {Row[]} */ (snap.rows), snap.seq, snap.epoch);
      listen(`${url}/live?since=${encodeURIComponent(`${snap.epoch}-${snap.seq}`)}`, true);
    } catch (error) {
      if (current.signal.aborted) return;
      console.error(error);
      retry(() => sync(true));
    }
  }

  /** @param {string} liveUrl @param {boolean} [fresh] its cursor is the snapshot's just loaded */
  function listen(liveUrl, fresh = false) {
    if (signal?.aborted) return;
    const address = new URL(liveUrl, base);
    const es = new EventSource(address.href);
    source = es;
    let cursor = address.searchParams.get("since") ?? "";
    /** @type {number | undefined} */
    let opened;
    es.addEventListener("open", () => {
      opened = performance.now();
      status("live");
    });
    // Use the same retry policy for a dropped stream and an HTTP error. Close before EventSource
    // can retry on its own, and resume at the last applied cursor without another snapshot.
    es.addEventListener("error", () => {
      if (source !== es || signal?.aborted) return;
      es.close();
      source = null;
      const resume = () => listen(`${url}/live?since=${encodeURIComponent(cursor)}`);
      // A patch or a second of quiet live time earns another quick retry. Repeated opens
      // that end immediately without delivering anything must not keep retrying quickly.
      if (opened !== undefined && (quick || performance.now() - opened >= 1000)) {
        quick = false;
        failures = 0;
        later(resume, 0);
      } else retry(resume);
      status("reconnecting");
    });
    // A stream that answers the cursor the snapshot just gave with `sync` as it first opens
    // refuses it (the URL serves more than one feed, say): load the snapshot again after a
    // backoff that grows, not straight away in a loop. A `sync` later, or after a reconnect (a
    // reset), loads it at once. 900 ms leaves room for a task that delays the event.
    es.addEventListener("sync", () => {
      const age = opened === undefined ? 0 : performance.now() - opened;
      if (!fresh || age > 900) {
        rearm(age);
        refused = 0;
        return void sync();
      }
      es.close();
      source = null;
      status("syncing");
      wait(() => sync(true), (refused += 1));
    });
    es.addEventListener("patch", (event) => {
      const receivedAt = performance.now();
      const batch = patchOf(/** @type {MessageEvent<string>} */ (event).data);
      if (batch && batch.seq <= seq) return;
      if (batch?.seq !== seq + 1) {
        rearm(receivedAt - (opened ?? receivedAt));
        if (batch) return void sync();
        // Not a patch: back off before resnapshotting, even if the stream had stayed live.
        console.error(new Error(`corten: feed ${url} sent a bad patch`));
        es.close();
        source = null;
        status("syncing");
        return void wait(() => sync(true), (rejected += 1));
      }
      seq = batch.seq;
      quick = true;
      failures = 0;
      fresh = false;
      refused = 0;
      rejected = 0;
      cursor = /** @type {MessageEvent<string>} */ (event).lastEventId;
      handlers.patch(/** @type {FeedChange<Row>[]} */ (batch.changes), batch.seq, receivedAt);
    });
  }

  sync();
}
function parse(text, own = () => {}) {
  const template = document.createElement("template");
  // lib.dom types this sink as string only; own requests carry text, patch() carries TrustedHTML.
  template.innerHTML = trustedHTML(text, own);
  for (const noscript of Array.from(template.content.querySelectorAll("noscript"))) noscript.replaceChildren();
  own && own(template.content);
  return template.content;
}
function setVars(root) {
  const found = Array.from(queryAll(root, "[data-vars], template"));
  for (const el of root instanceof Element ? [root, ...found] : found) {
    // A template's markup gets its values too, so they move with it when a script puts its content
    // in the page (`rows.append(rest.content)`).
    if (el instanceof HTMLTemplateElement) setVars(el.content);
    const vars = attrOf(el, "data-vars");
    if (!vars || !(el instanceof HTMLElement || el instanceof SVGElement)) continue;
    for (const one of vars.split(";")) {
      const at = one.indexOf(":");
      // Custom properties only: the server writes nothing else here.
      if (one.startsWith("--") && at > 2) styleOf(el).setProperty(one.slice(0, at), one.slice(at + 1), "important");
    }
  }
}
async function apply(html, signal, sent, took, own, asked, within) {
  const content = parse(html, own);
  // A stylesheet that fails to load leaves the patch unstyled rather than lose a write's answer;
  // the next patch that links it tries again.
  await Promise.all([modulesOf(content), stylesOf(content)]);
  if (signal?.aborted) return;
  /** The elements this patch puts on the page. @type {Element[]} */
  const put = [];
  let again;
  // Whether it removes a nav link, which can leave another of its nav current.
  let navs = false;
  shared.v0 = 1;
  try {
    for (const el of Array.from(content.children)) {
      // Read from the attribute, as `target.id` is a control named id when the target is a form.
      const id = idOf(el) ?? "";
      const target = id && document.getElementById(id);
      if (hasAttr(el, "data-corten-read-again")) again = el;
      else if (el instanceof HTMLTemplateElement && hasAttr(el, "data-remove")) {
        if (target) {
          // Focus in it goes to the nearest element around it that can take focus.
          const parent = parentElementOf(target);
          const up = holds(target, document.activeElement) && parent;
          navs ||= holdsNav(target);
          if (parent) changedIn(parent, ["x", id, []]);
          shared.v1?.set(target, null);
          elementOwn.remove.call(target);
          if (up) focusNear(up);
        }
      } else if (!target) console.error(`corten: patch element <${localNameOf(el)}> needs an id that exists on the page`, el);
      else if (el instanceof HTMLTemplateElement && hasAttr(el, "data-append")) {
        put.push(...Array.from(el.content.children));
        serve(el.content);
        changedIn(target, ["a", id, Array.from(childNodesOf(el.content))]);
        elementOwn.append.call(target, el.content);
      } else {
        navs ||= holdsNav(target);
        const parent = parentElementOf(target);
        if (parent) changedIn(parent, ["r", id, [el]]);
        shared.v1?.set(target, el);
        replaceKeeping(target, el, sent, took, true, within);
        put.push(el);
      }
    }
    // The server marked a nav link in the patch against the request that made it (a form's action),
    // not this page: mark it as a navigation would. A patch can also take away a winner without
    // drawing any nav links. Only look across the page if the patch changed some.
    if (navs || put.some(holdsNav)) markCurrent();
    for (const el of put) setVars(el);
  } finally {
    // A ref read would normally already have swept. End those lives before the observer wires
    // later replacements, but only now that the whole chain of replacement roots is available.
    try {
      if (shared.v0 === 2) {
        // Later connects can read refs before the deferred observer counts their changes.
        shared.v2 = new WeakMap();
        sweep();
      }
    } finally {
      shared.v0 = 0;
    }
  }
  if (again) {
    const beside = asked?.isConnected ? asked : partTagBeside(put);
    if (beside) beside.replaceWith(again);
    readPatchAgain(again, put);
  }
}
function partTagBeside(put) {
  for (const el of put) {
    const parent = parentElementOf(el);
    if (!idOf(el) || !parent) continue;
    const tag = Array.from(childrenOf(parent)).find((sibling) => matchesOf(sibling, PART_AGAIN));
    if (tag) return tag;
  }
}
function readPatchAgain(tag, put) {
  const page = shared.v3;
  const here = () => page === shared.v3 && put.every(inPage);
  readLater(Number(tag.getAttribute("data-corten-read-again")), here, async () => {
    for (;;) {
      // Read when it is sent: a script may have changed it since (corten-ui's rows::sort keeps a
      // part's order in it).
      const from = /** @type {string} */ (tag.getAttribute("data-from"));
      // Offline or unreachable: the part stays as it is.
      const res = await fetch(from, { headers: { corten: "action" } }).catch(() => {});
      if (!res?.headers.has("corten-patch") || !fromHere(res.url)) {
        // A success that is not a patch is the app's mistake (the route answered its page).
        if (res?.ok) console.error("corten: ReadAgain needs a patch from this origin, at", from, res);
        return;
      }
      const html = await res.text();
      if (!here()) return;
      // Changed while the read was on its way: its answer is drawn for what was, so read again.
      if (tag.isConnected && tag.getAttribute("data-from") !== from) continue;
      await apply(html, undefined, null, undefined, undefined, tag);
      return;
    }
  });
}
function readPartsAgain(main) {
  for (const tag of Array.from(queryAll(main, PART_AGAIN))) {
    readPatchAgain(tag, [tag, ...Array.from(childrenOf(/** @type {Element} */ (parentElementOf(tag)))).filter((el) => idOf(el))]);
  }
}
function counterpart(root, fresh, el, exact, ids) {
  if (el === root) return fresh;
  const id = idOf(el);
  if (id) return ids ? ids(id) : queryOne(fresh, `#${CSS.escape(id)}`);
  const anchor = anchorOf(root, el);
  const home = anchor === root ? fresh : counterpart(root, fresh, anchor, false, ids);
  const name = attrOf(el, "name");
  if (!home) return null;
  if (name) {
    const selector = named(el, name);
    const theirs = queryAll(home, selector);
    if (theirs.length === 1 && queryAll(anchor, selector).length === 1) return theirs.item(0);
  }
  if (exact) return null;
  /** @type {Element | undefined} */
  let found = home;
  for (let at = el, path = []; ; at = /** @type {Element} */ (parentElementOf(at))) {
    if (at === anchor) {
      for (const i of path) found = found && childrenOf(found)[i];
      return found && localNameOf(found) === localNameOf(el) ? found : null;
    }
    path.unshift(Array.prototype.indexOf.call(childrenOf(/** @type {Element} */ (parentElementOf(at))), at));
  }
}
function idsIn(fresh) {
  /** @type {Map<string, Element> | null} */
  let byId = null;
  return (id) => {
    if (!byId) {
      byId = new Map();
      for (const el of Array.from(queryAll(fresh, "[id]"))) {
        const at = /** @type {string} */ (idOf(el));
        if (!byId.has(at)) byId.set(at, el);
      }
    }
    return byId.get(id) ?? null;
  };
}
function opened(root, fresh, ids, within) {
  /** @type {(() => void)[]} */
  const later = [];
  for (const el of [root, ...Array.from(queryAll(root, "details, dialog, [popover]"))]) {
    const dialog = el instanceof HTMLDialogElement;
    const toggles = dialog || el instanceof HTMLDetailsElement;
    const popover = hasAttr(el, "popover");
    const shown = popover && matchesOf(el, ":popover-open");
    const now = toggles && /** @type {HTMLDialogElement} */ (el).open;
    // Left as the server sent it, and not a shown popover: the fresh markup says, so its
    // counterpart is not looked up (a lookup is a query of `fresh`; most patches open nothing).
    if (!shown && (!toggles || (served.has(el) && served.get(el) === now))) continue;
    // A dialog or popover only by id: by place, another row's could open over the page.
    const to = counterpart(root, fresh, el, dialog || popover, ids);
    if (!to || localNameOf(to) !== localNameOf(el)) continue;
    if (shown && hasAttr(to, "popover")) later.push(() => HTMLElement.prototype.showPopover.call(to));
    if (!toggles) continue;
    const drawnOpen = /** @type {HTMLDialogElement} */ (to).open;
    // Unchanged since the server sent it (or unknown, markup a script added): the fresh markup
    // says. Changed by the user: theirs, which is also what a server that changed it now says.
    // Closed by the user and drawn open in answer to a press outside it: the answer's.
    if (now === (served.has(el) ? served.get(el) : drawnOpen) || (el === root && within && !now && drawnOpen && !within.has(attrOf(root, "id") ?? ""))) continue;
    if (!dialog) /** @type {HTMLDetailsElement} */ (to).open = now;
    else if (!now) to.removeAttribute("open");
    else {
      const modal = el.matches(":modal");
      const dialogTo = /** @type {HTMLDialogElement} */ (to);
      // Modal again, not just open: the top layer, the backdrop and the rest of the page inert.
      later.push(() => {
        if (!modal) return dialogTo.show();
        dialogTo.removeAttribute("open");
        dialogTo.showModal();
      });
    }
  }
  return () => {
    for (const open of later) {
      try {
        open();
      } catch {}
    }
  };
}
function replaceKeeping(root, fresh, sent, took, focus = true, within) {
  // A layout element keeps its place in the layout a write's page is compared with.
  if (drawn.has(root)) drawn.set(fresh, markupOf(fresh));
  serve(fresh);
  // Every lookup until `fresh` is in the page, where a script may change it.
  const ids = idsIn(fresh);
  const reopen = opened(root, fresh, ids, within);
  const focused = document.activeElement;
  const inside = focus && focused && focused !== document.body && holds(root, focused);
  const next = inside ? counterpart(root, fresh, focused, false, ids) : null;
  /** File inputs of `fresh` and the files to give them once they are in the page. @type {[HTMLInputElement, FileList | null][]} */
  const files = [];
  for (const f of [root, ...Array.from(queryAll(root, "input, textarea, select"))]) {
    // A submit key stays the form's own: renewed in place once an answer took the write, and kept
    // as sent after a 5xx (which may hide a write that applied), whatever key the answer drew.
    if (f instanceof HTMLInputElement && hasAttr(f, "data-submit")) {
      const to = counterpart(root, fresh, f, true, ids);
      if (to instanceof HTMLInputElement && hasAttr(to, "data-submit")) to.value = f.value;
      continue;
    }
    const now = stateOf(f);
    // Only a field found by id or name gets the user's text: by place, rows that moved could
    // put it into another row's field.
    const field = /** @type {HTMLInputElement} */ (f);
    const file = f instanceof HTMLInputElement && field.type === "file";
    const to = now !== undefined && (now !== (sent?.has(f) ? sent.get(f) : stateOf(f, true)) || (file && !took)) && counterpart(root, fresh, f, true, ids);
    if (!to || localNameOf(to) !== localNameOf(f)) continue;
    markTyped(to);
    // An input, as `f` is: the names are the same.
    if (file) files.push([/** @type {HTMLInputElement} */ (to), field.files]);
    else if (f instanceof HTMLSelectElement) {
      // Every chosen option, by value, so a multiple select keeps them all.
      const chosen = new Set(Array.from(f.selectedOptions, (o) => o.value));
      for (const o of Array.from(/** @type {HTMLSelectElement} */ (to).options)) o.selected = chosen.has(o.value);
    } else if (/^(checkbox|radio)$/.test(field.type)) /** @type {HTMLInputElement} */ (to).checked = field.checked;
    else /** @type {HTMLInputElement} */ (to).value = field.value;
  }
  elementOwn.replaceWith.call(root, fresh);
  for (const [to, chosen] of files) to.files = chosen;
  reopen();
  if (next instanceof HTMLElement) {
    focusOn(next);
    try {
      if (focused instanceof HTMLInputElement || focused instanceof HTMLTextAreaElement) {
        const { selectionStart, selectionEnd, selectionDirection } = focused;
        if (selectionStart !== null) /** @type {HTMLInputElement} */ (next).setSelectionRange(selectionStart, selectionEnd, selectionDirection ?? undefined);
      }
    } catch {}
  }
  // The focused element went with the patch, or its counterpart cannot take focus.
  if (inside && document.activeElement === document.body) focusNear(focused, root, fresh);
}
function focusNear(el, root, fresh) {
  while (el && el !== document.body) {
    const to = fresh ? counterpart(/** @type {Element} */ (root), fresh, el) : el;
    if (to instanceof HTMLElement) {
      const made = !hasAttr(to, "tabindex");
      if (made) to.tabIndex = -1;
      // Through focusOn: `to` may be a form around the element that left.
      focusOn(to);
      if (document.activeElement === to) {
        if (made) {
          const off = () => document.activeElement !== to && (elementOwn.removeAttribute.call(to, "tabindex"), formCall(to, "removeEventListener", "blur", off));
          formCall(to, "addEventListener", "blur", off);
        }
        return;
      }
      if (made) elementOwn.removeAttribute.call(to, "tabindex");
    }
    if (fresh && el === root) {
      el = parentElementOf(fresh);
      fresh = undefined;
    } else el = parentElementOf(el);
  }
}
async function swapPage(html, signal, stay, notice = null, layout = null, content = parse(html), wholePoll, drew) {
  preload(content);
  const [, styled] = await Promise.all([modulesOf(content), stylesOf(content)]);
  signal?.throwIfAborted();
  if (deferWholeRead(wholePoll)) return false;
  if (!styled) {
    reload(notice);
    return false;
  }
  const main = document.querySelector("main");
  if (!main) throw new Error("corten: the shell must render a <main> element");
  // The layout's elements that are the page's (`page` in `html!`, a section's nav), each for the
  // one on screen with its id, taken out of the answer so what is left is `<main>`'s children,
  // which the user's place is found in by position. One the page lacks is another layout's: the
  // page loads in full. One a patch replaced has no `page` mark, and is still the one to replace.
  // An app without them skips the walk: a search of the text costs less than one of the answer.
  /** @type {[Element, Element][]} */
  const parts = [];
  if (html.includes(" data-corten-page")) {
    for (const part of Array.from(content.children)) {
      if (!hasAttr(part, "data-corten-page")) continue;
      const id = idOf(part);
      notePart(part);
      const old = id ? document.getElementById(id) : null;
      if (!old || main.contains(old)) {
        reload(notice);
        return false;
      }
      elementOwn.remove.call(part);
      // One the server drew as the one on screen is left as it is: its scroll, its scripts' state
      // and the focus in it, as a write's page leaves a layout element that did not change. Compared
      // as layout elements are, so a nav link's `aria-current` (`req.nav`), which `markCurrent`
      // moves, does not count.
      const markup = markupOf(part);
      if (partSent.get(old) === markup) continue;
      partSent.set(part, markup);
      parts.push([old, part]);
    }
  }
  const draw = () => {
    const title = content.querySelector("title");
    if (title) {
      document.title = textOf(title) ?? "";
      title.remove();
    }
    const tags = Array.from(content.querySelectorAll("[data-corten-head]"));
    for (const old of Array.from(document.head.querySelectorAll("[data-corten-head]"))) old.remove();
    document.head.append(...tags);
    const view = stay ? viewOf(main, content) : null;
    // The page being left, as it is now, under the entry it was drawn for: a replace keeps the entry
    // (a link that redirects replaces the entry it pushed, not the one left), and so does a read again.
    // Back or forward records it too when it is the entry's own (Back before a link's page came).
    const traverse = navigation?.transition?.navigationType === "traverse";
    const key = navigation?.currentEntry?.key;
    if (key && shared.v4 && (shared.v4 !== key || traverse)) remember(shared.v4, main);
    if (key) shared.v4 = key;
    shared.v5 = shared.v6 = undefined;
    // Back or forward to an entry: what the user typed there and had not sent, put in before the
    // page joins, so a component that reads its fields as it connects reads them.
    const typed = traverse ? typedIn.get(key ?? "") : undefined;
    if (typed) putTyped(content, typed);
    serve(content);
    const [x, y] = [scrollX, scrollY];
    for (const [old, part] of parts) {
      // One inside an element the layout drew changes what a write's page is compared with, as a
      // patch there does; one that is such an element takes its place (`replaceKeeping`).
      const parent = parentElementOf(old);
      if (!drawn.has(old) && parent) changedIn(parent, ["r", /** @type {string} */ (idOf(part)), [part]]);
      // A link followed moves the focus as one in the header does; a read again keeps it.
      replaceKeeping(old, part, null, false, !!stay);
    }
    main.replaceChildren(content);
    // A page that sets no value skips the walk: a search of the text costs less than one of the DOM.
    if (html.includes("data-vars")) for (const el of [main, ...parts.map(([, part]) => part)]) setVars(el);
    layout?.apply();
    scrolledIn.clear();
    sideways.clear();
    const kept = view?.() ?? [];
    if (stay) scrollTo(x, y);
    shared.v3 = html;
    shared.v7 = "";
    shared.v8 = notice?.has("d") ? (notice.get("m") ?? "") : null;
    markCurrent(kept);
    readAgainLater();
    readPartsAgain(main);
  };
  if (drew === undefined || drew === shared.v9) draw();
  else {
    // A connecting component can press an arriving form, a retained form, or one that another
    // part of this same draw is about to replace. Send immediately; settle just these presses
    // by element identity once the whole synchronous draw has finished.
    const presses = shared.v10 = /** @type {[HTMLFormElement, Turn][]} */ ([]);
    try {
      draw();
      shared.v9 = drew;
      shared.v11 = { n: shared.v11.n + 1 };
      for (const [form, turn] of presses) if (holds(document, form)) turn.n = shared.v11.n;
    } finally {
      shared.v10 = null;
    }
  }
  return true;
}
function changedIn(el, [how, id, nodes]) {
  partSent.delete(/** @type {Element} */ (closestOf(el, "[data-corten-page]")));
  for (let up = /** @type {Element | null} */ (el); up; up = parentElementOf(up)) {
    const was = drawn.get(up);
    if (was === undefined) continue;
    // Parsed at the first patch into it, not at load.
    const copy = typeof was !== "string" ? was.copy : was.startsWith("\0") ? null : parse(was).firstElementChild;
    const at = copy && queryOne(copy, `[id="${CSS.escape(id)}"]`);
    if (!copy || !at) {
      // No markup is the marker, and none is another's.
      drawn.set(up, `\0${(patched += 1)}`);
      return;
    }
    const fresh = nodes.map((n) => Node.prototype.cloneNode.call(n, true));
    if (how === "x") elementOwn.remove.call(at);
    else if (how === "a") elementOwn.append.call(at, ...fresh);
    else elementOwn.replaceWith.call(at, ...fresh);
    // Appends a script trims on the page (a feed in the header) would grow the copy without end:
    // once it holds well more than the element does, the marker takes its place, and the next
    // write's page draws the element again.
    const held = tagsIn(copy, "*").length;
    drawn.set(up, how === "a" && held > 2 * tagsIn(up, "*").length + 64 ? `\0${(patched += 1)}` : { copy });
    return;
  }
}
let patched = 0;
function drawnAs(was) {
  if (typeof was !== "string") return outerOf(was.copy);
  return was.startsWith("\0") ? null : was;
}
function layoutChanges(doc, notice, covers) {
  const said = notice?.has("d") ? notice.get("m") || null : null;
  const parts = frameOf(doc);
  const sent = parts.join("\n");
  if (shared.v12.sent === null ? !parts.every((part) => shared.v12.parts.has(part)) : sent !== shared.v12.sent) return null;
  /** @type {[Element, Element, string | Patched | undefined][]} */
  const changed = [];
  let here = document.querySelector("main");
  let there = doc.querySelector("main");
  while (here && there && here !== document.body) {
    const up = parentElementOf(here);
    const upThere = parentElementOf(there);
    if (!up || !upThere || localNameOf(up) !== localNameOf(upThere)) return null;
    const mine = Array.from(childrenOf(up)).filter((el) => el === here || drawn.has(el));
    const theirs = Array.from(childrenOf(upThere));
    if (mine.length !== theirs.length || mine.indexOf(here) !== theirs.indexOf(there)) return null;
    for (const [i, el] of mine.entries()) {
      const their = theirs[i];
      if (el === here) continue;
      if (!their || localNameOf(el) !== localNameOf(their)) return null;
      const was = drawn.get(el);
      const before = was === undefined ? "" : typeof was !== "string" ? markupOf(was.copy) : was.startsWith("\0") ? null : comparable(was);
      if (before === null || before !== markupOf(their) || shows(their, said)) changed.push([el, their, was]);
    }
    here = up;
    there = upThere;
  }
  if (here !== document.body || there !== doc.body) return null;
  return {
    fresh: changed.map(([, el]) => el),
    apply() {
      // An entry the load had and this page lacks stays: the runtime cannot tell the server's (a
      // theme it stopped writing) from a script's or an extension's (a theme set before first paint).
      shared.v12 = { parts: shared.v12.parts, sent };
      drew(covers);
      for (const [old, el, was] of changed) {
        // One a patch replaced, or changed inside, while the page was on its way is newer than the
        // page: it stays.
        if (!inPage(old) || drawn.get(old) !== was) continue;
        const markup = markupOf(el);
        // The server's markup of each page's part in it, before drawing adds what the user had
        // (a <details> they opened) or a focus move's tabindex.
        const parts = [el, ...Array.from(queryAll(el, "[data-corten-page]"))]
          .filter((part) => hasAttr(part, "data-corten-page"))
          .map((part) => /** @type {const} */ ([part, part === el ? markup : markupOf(part)]));
        const as = was === undefined ? null : drawnAs(was);
        drawLayout(old, el, as === null ? null : parse(as).firstElementChild, said);
        const now = inPage(old) ? old : el;
        drawn.set(now, markup);
        // A page's part the write's page drew anew is what the next navigation compares with.
        if (now !== old) for (const [part, sent] of parts) partSent.set(part, sent);
        setVars(now);
      }
    },
  };
}
const LIVE = '[role="status"], [role="alert"], [aria-live]';
const shows = (el, said) =>
  said !== null && [...(matchesOf(el, LIVE) ? [el] : []), ...Array.from(queryAll(el, LIVE))].some((live) => textOf(live)?.includes(said));
function drawLayout(old, fresh, before, said, inside = false) {
  if (localNameOf(old) !== localNameOf(fresh) || !(inside || matchesOf(old, LIVE) || queryOne(old, LIVE))) return replaceKeeping(old, fresh, null);
  // Changed in place: a page's part that is or holds it is drawn by the next navigation.
  partSent.delete(/** @type {Element} */ (closestOf(old, "[data-corten-page]")));
  const wiring = () => ["data-on", "data-ref", "data-scope"].map((a) => attrOf(old, a)).join("\n");
  const was = wiring();
  // The ref it had too, whose holders look again.
  const names = new Set();
  refName(old, names);
  // What the user opened or closed stays as they left it, as a patch keeps it ({@link opened}).
  const toggles = old instanceof HTMLDetailsElement || old instanceof HTMLDialogElement;
  for (const a of Array.from(attributesOf(old))) if (!hasAttr(fresh, a.name) && !(toggles && a.name === "open")) elementOwn.removeAttribute.call(old, a.name);
  for (const a of Array.from(attributesOf(fresh))) if (attrOf(old, a.name) !== a.value && !(toggles && a.name === "open")) elementOwn.setAttribute.call(old, a.name, a.value);
  if (toggles) {
    const [now, want] = [old.open, hasAttr(fresh, "open")];
    // Left as the server sent it: the server's state now. A modal one closes by `close()`, which
    // also ends the rest of the page being inert; taking away its `open` would not.
    if ((!served.has(old) || served.get(old) === now) && now !== want) {
      if (!(old instanceof HTMLDialogElement)) old.open = want;
      else if (want) old.show();
      else old.close();
    }
    served.set(old, want);
  }
  // Its new handlers are listened for and its refs found again, as for an element that joined; a
  // kept element's `on:connect` does not run again.
  if (wiring() !== was) {
    scan(old, names);
    for (const name of names) refChanges.set(name, ++shared.v13);
  }
  if (matchesOf(old, LIVE)) {
    const content = document.createDocumentFragment();
    content.append(...Array.from(childNodesOf(fresh)));
    serve(content);
    elementOwn.replaceChildren.call(old, content);
    return;
  }
  const [mine, theirs] = [Array.from(childNodesOf(old)), Array.from(childNodesOf(fresh))];
  if (mine.length !== theirs.length || mine.some((n, i) => nodeNameOf(n) !== (theirs[i] ? nodeNameOf(theirs[i]) : undefined))) return replaceKeeping(old, fresh, null);
  const then = before && childNodesOf(before).length === theirs.length ? childNodesOf(before) : null;
  mine.forEach((n, i) => {
    const [there, was] = [theirs[i], then?.[i]];
    // The same length as `mine`, checked above.
    if (!there) return;
    if (!(n instanceof Element)) {
      if (was?.nodeValue !== there.nodeValue && n.nodeValue !== there.nodeValue) n.nodeValue = there.nodeValue;
      return;
    }
    const fresh = /** @type {Element} */ (there);
    const same = was instanceof Element && localNameOf(was) === localNameOf(n) && markupOf(was) === markupOf(fresh);
    if (!same || shows(fresh, said)) drawLayout(n, fresh, was instanceof Element ? was : null, said, true);
  });
}
async function swapDocument(html, signal, notice, again, stay, own, covers, drew) {
  const doc = new DOMParser().parseFromString(trustedHTML(html), "text/html");
  // Parsed with scripting off, as `parse` does, so a `<noscript>`'s content would be live.
  for (const noscript of Array.from(doc.querySelectorAll("noscript"))) noscript.replaceChildren();
  const main = doc.querySelector("main");
  const layout = main && layoutChanges(doc, again ? null : notice, covers);
  if (!main || (!layout && !own)) {
    reload(notice);
    return false;
  }
  preload(doc.head);
  await Promise.all((layout?.fresh ?? []).map(modulesOf));
  signal.throwIfAborted();
  // What a navigation's answer holds: the title, the page's head tags, the section stylesheets and
  // the page.
  const head = [doc.querySelector("title"), ...Array.from(doc.head.querySelectorAll("[data-corten-head], link[data-corten-style]"))].filter(
    (el) => el !== null,
  );
  // A write's own page whose frame differs swaps in what a navigation's answer holds, the layout's
  // elements that are the page's (`page` in `html!`, a section's nav) included ({@link swapPage}).
  // With the layout drawn, they are drawn with it.
  const marked = Array.from(doc.body.querySelectorAll("[data-corten-page]"));
  // With the layout drawn, its parts are the page's from now on ({@link partIds}).
  for (const el of marked) notePart(el);
  const parts = layout ? [] : marked.filter((el) => {
    const parent = parentElementOf(el);
    return !parent || !closestOf(parent, "[data-corten-page]");
  });
  const text = head.map((el) => outerOf(el)).join("") + parts.map((el) => outerOf(el)).join("") + main.innerHTML;
  // Read again with nothing new in the page: it stays as it is, with what the user typed and its
  // live streams, and only what changed around it (a count the layout reads) is drawn.
  if (again && layout && text === shared.v7) {
    if (deferWholeRead(true)) return false;
    if (layout.fresh.length === 0) {
      readAgainLater();
      return false;
    }
    // Its section stylesheets are the page's, which are on the page already.
    layout.apply();
    readAgainLater();
    return true;
  }
  // The nodes parsed above, not the text parsed again.
  const content = document.createDocumentFragment();
  content.append(...head, ...parts, ...Array.from(childNodesOf(main)));
  const swappedIn = await swapPage(text, signal, stay, notice, layout, content, again, drew);
  // The layout not drawn, the write's own page among the writes it has not drawn: the next
  // navigation reads the page whole, as after a write that redirected.
  if (swappedIn && layout) shared.v7 = text;
  return swappedIn;
}
function viewOf(root, fresh) {
  const to = /** @type {Element} */ (/** @type {unknown} */ (fresh));
  /** @type {[HTMLDetailsElement, boolean][]} */
  const open = [];
  for (const el of /** @type {HTMLDetailsElement[]} */ (Array.from(queryAll(root, "details")))) {
    if (!(el.open || served.get(el))) continue;
    const there = counterpart(root, to, el);
    if (there instanceof HTMLDetailsElement) open.push([there, el.open]);
  }
  /** @type {[Element, number, number][]} */
  const scrolled = [];
  /** The rows the user scrolled sideways, back to their start too. @type {Element[]} */
  const rows = [];
  const around = new Set(scrolledIn);
  for (let el = document.activeElement; el && el !== root; el = parentElementOf(el)) around.add(el);
  for (const el of around) {
    const top = scrollOf(el, "scrollTop");
    const left = scrollOf(el, "scrollLeft");
    if (!holds(root, el) || !(top || left || sideways.has(el))) continue;
    const there = counterpart(root, to, el);
    if ((there ? localNameOf(there) : undefined) !== localNameOf(el)) continue;
    if (top || left) scrolled.push([/** @type {Element} */ (there), top, left]);
    // Scrolled sideways now, or before (back to its start too): a scroll in the same frame as the
    // swap has not had its event yet.
    if (left || sideways.has(el)) rows.push(/** @type {Element} */ (there));
  }
  return () => {
    for (const [el, now] of open) el.open = now;
    // A restored scroll's event comes later too, and the next swap may come first.
    for (const [el, top, left] of scrolled) elementOwn.scrollTo.call(el, left, top), scrolledIn.add(el);
    for (const el of rows) scrolledIn.add(el), sideways.add(el);
    // A nav row's current link stays where the user left it.
    return rows;
  };
}
const loadingStyles = new Map();
async function stylesOf(content) {
  const links = /** @type {NodeListOf<HTMLLinkElement>} */ (content.querySelectorAll("link[data-corten-style]"));
  if (!links.length) return true;
  const have = Array.from(document.head.querySelectorAll("link[data-corten-style]"), (link) => link.getAttribute("href"));
  const loads = Array.from(links, (link) => {
    link.remove();
    const href = link.getAttribute("href") ?? "";
    const loading = loadingStyles.get(href);
    if (loading) return loading;
    if (have.includes(href)) return true;
    document.head.append(link);
    /** @type {Promise<boolean>} */
    const load = new Promise((resolve) => {
      link.onload = () => {
        loadingStyles.delete(href);
        resolve(true);
      };
      link.onerror = () => {
        loadingStyles.delete(href);
        link.remove();
        resolve(false);
      };
    });
    loadingStyles.set(href, load);
    return load;
  });
  return (await Promise.all(loads)).every(Boolean);
}
function preload(content) {
  for (const link of Array.from(queryAll(content, 'link[rel="modulepreload"]:not([data-corten-head])'))) {
    link.remove();
    const href = link.getAttribute("href");
    if (href && !document.head.querySelector(`link[rel="modulepreload"][href="${CSS.escape(href)}"]`)) document.head.append(link);
  }
}
const holdsNav = (el) => matchesOf(el, NAV) || !!queryOne(el, NAV);
function unkept(f) {
  const field = /** @type {HTMLInputElement} */ (f);
  const form = field.form;
  const auto = f.getAttribute("autocomplete")?.trim() || (form && attrOf(form, "autocomplete")?.trim());
  return /^(password|file)$/.test(field.type) || f.hasAttribute("data-submit") || auto?.toLowerCase() === "off";
}
const fieldDrawn = (f) => {
  const field = /** @type {HTMLInputElement} */ (f);
  const more = f instanceof HTMLSelectElement ? Array.from(f.options, (o) => `\0${o.value}`).join("") : /^(checkbox|radio)$/.test(field.type) ? `\0${field.value}` : "";
  return `${localNameOf(f)}\0${field.type}\0${stateOf(f, true)}${more}`;
};
function remember(key, main) {
  const candidates = shared.v6?.map((ref) => ref.deref()) ?? (shared.v5 ? queryAll(main, "input, textarea, select") : []);
  /** @type {[Element, string, string, string][]} */
  const fields = [];
  for (const f of candidates) {
    // Through matchesOf: `f` is any target of an input or change event, a form among them.
    if (!f || (!shared.v6 && !shared.v5?.has(f)) || !matchesOf(f, "input, textarea, select") || !main.contains(f) || unkept(f)) continue;
    const now = stateOf(f);
    const name = f.getAttribute("name");
    const at = f.id ? `#${CSS.escape(f.id)}` : name ? named(f, name) : "";
    if (now === undefined || now === stateOf(f, true) || !at) continue;
    fields.push([f, at, f.id || /** @type {string} */ (name), now]);
  }
  const found = fieldsAt(main, new Map(fields.map(([, at, key]) => [at, key])));
  /** @type {Typed[]} */
  const typed = fields.map(([f, at, key, now]) => [at, key, /** @type {Element[]} */ (found.get(at)).indexOf(f), now, fieldDrawn(f)]);
  // The entry as it is now: a replace since the page was drawn made a new one with the same key.
  const entry = navigation?.entries().find((e) => e.key === key);
  if (!typed.length || !entry) return void typedIn.delete(key);
  typedIn.set(key, typed);
  entry.addEventListener("dispose", forget);
}
function forget(event) {
  const key = /** @type {NavigationHistoryEntry} */ (event.target).key;
  // A replace disposes the entry it replaces and gives the new one its key.
  const entry = navigation?.entries().find((e) => e.key === key);
  if (entry) entry.addEventListener("dispose", forget);
  else typedIn.delete(key);
}
function putTyped(content, typed) {
  const found = fieldsAt(content, new Map(typed.map(([at, key]) => [at, key])));
  for (const [at, , nth, state, drawn] of typed) {
    const f = found.get(at)?.[nth];
    if (!f || unkept(f) || fieldDrawn(f) !== drawn) continue;
    if (f instanceof HTMLSelectElement) Array.from(f.options, (o, i) => (o.selected = state[i] === "1"));
    else if (/^(checkbox|radio)$/.test(/** @type {HTMLInputElement} */ (f).type)) /** @type {HTMLInputElement} */ (f).checked = state === "true";
    else /** @type {HTMLInputElement} */ (f).value = state;
    markTyped(f);
  }
}
function fieldsAt(root, wanted) {
  /** @type {Map<string, Element[]>} */
  const found = new Map();
  if (wanted.size <= 64) {
    for (const at of wanted.keys()) found.set(at, Array.from(root.querySelectorAll(at)).filter((el) => matchesOf(el, "input, textarea, select")));
    return found;
  }
  const ids = new Set();
  const names = new Set();
  for (const [at, key] of wanted) {
    found.set(at, []);
    (at[0] === "#" ? ids : names).add(key);
  }
  for (const el of root.querySelectorAll("input, textarea, select")) {
    const name = el.getAttribute("name");
    if (ids.has(el.id)) found.get(`#${CSS.escape(el.id)}`)?.push(el);
    if (name && names.has(name)) found.get(named(el, name))?.push(el);
  }
  return found;
}
function liveStatus(el, status) {
  el.setAttribute("status", status);
  el.dispatchEvent(new Event("corten-status", { bubbles: true }));
}
function connect(){const src = this.getAttribute("src");
      if (!src) throw new Error("corten: <corten-live> needs a src attribute");
      // `since` is the app's cursor the page was rendered at: the first connection sends it, so
      // the server only sends what changed after it. A reconnect sends the last fragment's id as
      // Last-Event-ID, which the server reads first.
      const since = this.getAttribute("since");
      const url = new URL(src, location.href);
      if (since) url.searchParams.set("since", since);
      // The connection shows on the element, for CSS and scripts: `status` is connecting, live,
      // reconnecting (the browser retries), closed (it gave up) or ended (the server finished), and
      // `stale-since` is when a live stream dropped, until it is live again. Each change of
      // `status` dispatches `corten-status`.
      // Its fields are written through `LiveFields`, not `this`: checked JavaScript takes a property a
      // method sets first as declared (docs/design.md#choice-handlers-checked-where-called).
      const source = (/** @type {LiveFields} */ (this).source = new EventSource(url));
      liveStatus(this, "connecting");
      source.addEventListener("open", () => {
        this.removeAttribute("stale-since");
        liveStatus(this, "live");
      });
      source.addEventListener("error", () => {
        if (this.getAttribute("status") === "ended") return;
        if (this.getAttribute("status") === "live") this.setAttribute("stale-since", new Date().toISOString());
        liveStatus(this, source.readyState === EventSource.CLOSED ? "closed" : "reconnecting");
      });
      source.addEventListener("patch", (event) => {
        const { data, origin } = /** @type {MessageEvent<string>} */ (event);
        // The origin the stream came from, after any redirect: another's fragment is not drawn, nor
        // an event a script dispatched.
        if (!event.isTrusted || origin !== location.origin) return console.error("corten: <corten-live> draws only fragments its stream brought from this origin, not", event.isTrusted ? origin : "an event a script dispatched");
        /** @type {LiveFields} */ (this).applied = this.applied.then(() => apply(data, undefined, null)).catch(reportError);
      });
      // The server's stream finished: stay as it is instead of reconnecting.
      source.addEventListener("end", () => {
        source.close();
        liveStatus(this, "ended");
      });
}

return {apply,swapPage,swapDocument,subscribe,readPartsAgain,connect};
}

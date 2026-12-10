// Read the framework registry without invoking a component action or altering its markup.
export function readLivewireForm(root, { form, expected }) {
  const forms = root.querySelectorAll(".marketplace__alert form");
  if (forms.length !== 1 || forms[0] !== form) return null;
  const owner = form.closest("[wire\\:id]");
  const component = owner?.getAttribute("wire:id") ?? expected;
  const connected = root.isConnected;
  if (!/^[a-z0-9_-]{1,80}$/i.test(component ?? "") || form.getAttribute("wire:submit") !== "save" || form.method !== "post"
    || (expected === null ? !connected || !owner?.isConnected : connected || component !== expected)
    || typeof globalThis.Livewire?.find !== "function") return null;
  const registered = globalThis.Livewire.find(component);
  if (connected && registered?.$el !== owner) return null;
  return { component, connected, registered: registered !== undefined };
}

export function probeRetainedLivewireSubmit(root, { form, scope }) {
  const getSubmit = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "onsubmit")?.get;
  const requireNoHandler = () => {
    const forms = root.querySelectorAll(".marketplace__alert form");
    if (root.isConnected || forms.length !== 1 || forms[0] !== form || form.isConnected)
      throw new Error("Retired Livewire form is not the exact detached element");
    if (!getSubmit || form.getRootNode() instanceof ShadowRoot)
      throw new Error("Retired Livewire submit path is not observable");
    for (let target = form; target; target = target.parentElement) {
      if (!(target instanceof HTMLElement) || target.assignedSlot)
        throw new Error("Retired Livewire submit path is not observable");
      if (getSubmit.call(target) !== null) throw new Error("Retired Livewire form path retains a native submit handler");
    }
  };
  // A callback can remove itself. Observe the bubbling path before either
  // probe dispatches and again just before submit in the same turn.
  requireNoHandler();
  const probe = globalThis.__fullstackBrowserAudit.probe(scope);
  requireNoHandler();
  const event = new SubmitEvent("submit", { bubbles: true, cancelable: true });
  event.preventDefault();
  form.dispatchEvent(event);
  return { probe, submitted: root.outerHTML };
}

// Reads the retained native node, never reattaches it or builds oracle markup.
// Visibility checks belong to the connected-page reader; detached nodes are not visible.
export function readRetiredDOM(root, metadata) {
  const connected = metadata.leptos?.connected === true;
  if (root.isConnected !== connected || !root.matches("article.marketplace"))
    throw new Error(connected ? "Expected the actual connected marketplace root" : "Expected the actual detached marketplace root");
  const norm = (s) => s.replace(/[\u00a0\u202f]/g, " ").replace(/[\t\n\r\f ]+/g, " ").trim();
  const q = (selector) => { const nodes = root.querySelectorAll(selector); if (nodes.length !== 1) throw new Error(`Retired ${selector}: expected one, got ${nodes.length}`); return nodes[0]; };
  const texts = (selector) => [...root.querySelectorAll(selector)].map((node) => norm(node.textContent));
  const rows = (selector, attribute) => [...q(selector).querySelectorAll("tbody tr")].map((row) => ({ id: row.getAttribute(attribute), cells: [...row.querySelectorAll("td")].map((cell) => norm(cell.textContent)) }));
  const links = (selector) => [...q(selector).querySelectorAll("ul li")].map((node) => {
    const anchors = node.querySelectorAll("a"); if (anchors.length !== 1) throw new Error("Retired related link is ambiguous");
    return { href: anchors[0].getAttribute("href"), text: norm(node.textContent) };
  });
  const label = (name) => {
    const input = q(`[name="${name}"]`), owner = [...root.querySelectorAll("label")].find((node) => node.contains(input) || node.htmlFor && node.htmlFor === input.id);
    if (!owner) throw new Error(`Retired ${name} label absent`);
    const copy = owner.cloneNode(true); copy.querySelectorAll("input,select").forEach((node) => node.remove()); return norm(copy.textContent);
  };
  const filter = q(".marketplace__listings form"), form = q(".marketplace__alert form");
  const action = new URL(form.action), method = form.method.toUpperCase();
  if (action.pathname !== metadata.path) throw new Error("Retired native form action changed");
  let enhancement = null;
  if (metadata.leptos) {
    const { document, action: expectedAction } = metadata.leptos;
    const original = new URL(document), owner = root.ownerDocument;
    const marker = form.getAttribute("data-leptos-alert-action");
    // This records the form's declaration, not a listener or a dispatched write.
    if (owner.location.origin !== original.origin || action.origin !== original.origin || owner.documentElement.lang !== metadata.locale
      || connected && owner.location.href !== original.href
      || !form.hasAttribute("action") || action.href !== expectedAction || method !== "POST" || marker !== "/api/marketplace-alert")
      throw new Error("Retired Leptos form declaration changed");
    if (connected) return action.href;
    enhancement = { path: marker, transport: "fetch" };
  }
  const react = Object.keys(form).find((key) => key.startsWith("__reactProps$"));
  const vue = Object.getOwnPropertySymbols(form).find((key) => key.description === "_vei");
  const otherEnhanced = typeof form[react]?.onSubmit === "function" || typeof form[vue]?.onSubmit?.value === "function"
    || metadata.livewireForm && typeof form.onsubmit === "function";
  const wire = [...form.attributes].filter((attribute) => attribute.name.startsWith("wire:submit"));
  const components = [...root.querySelectorAll("[wire\\:id]")]; if (root.hasAttribute("wire:id")) components.push(root);
  const ancestor = root.parentElement?.closest("[wire\\:id]"); if (ancestor) components.push(ancestor);
  const fields = q(".marketplace__details dl"), names = [...fields.querySelectorAll("dt")], values = [...fields.querySelectorAll("dd")];
  if (names.length !== values.length) throw new Error("Retired details are unpaired");
  return { path: metadata.path, error: null, components: [...new Set(components.map((node) => node.getAttribute("wire:id")))],
    ...(metadata.leptos ? { leptosActionHref: action.href } : {}),
    ...(metadata.livewireForm && !otherEnhanced && wire.length === 1 && wire[0].name === "wire:submit" && wire[0].value === "save"
      ? { livewireDeclaration: true } : {}),
    enhancementUnavailable: otherEnhanced || wire.length > 0,
    form: { method, action: action.pathname, fields: [...form.elements].map((node) => node.name).filter(Boolean), enhancement },
    page: { locale: metadata.locale, title: norm(q("h1").textContent), subtitle: root.querySelector(".marketplace__subtitle") ? norm(q(".marketplace__subtitle").textContent) : null,
      categories: texts(".marketplace__categories a"), badges: texts(".marketplace__badges li"),
      images: [...root.querySelectorAll(".marketplace__image")].map((node) => ({ src: node.getAttribute("data-src"), label: norm(node.getAttribute("aria-label")) })),
      summary: texts(".marketplace__summary > span"), headings: texts("section h2"), listingHeaders: texts(".marketplace__listings thead th"), listings: rows(".marketplace__listings table", "data-listing-id"),
      offerHeaders: texts(".marketplace__offers thead th"), offers: rows(".marketplace__offers table", "data-offer-id"), more: root.querySelector(".marketplace__more") ? norm(q(".marketplace__more").textContent) : null,
      controls: { filterLabel: label("seller"), sortLabel: label("sort"), emailLabel: label("email"), targetLabel: label("target_price"), apply: norm(filter.querySelector('[type="submit"]').textContent),
        submit: norm(form.querySelector('[type="submit"]').textContent), options: [...q('[name="sort"]').options].map((option) => norm(option.textContent)) },
      description: norm(q(".marketplace__details > p").textContent), fields: names.map((name, i) => ({ name: norm(name.textContent), value: norm(values[i].textContent) })), tags: texts(".marketplace__details > ul li"),
      contents: links(".marketplace__contents"), included: links(".marketplace__included"), message: norm(q(".marketplace__message").textContent) },
  };
}

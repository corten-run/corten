import { driverStep, base, check, withPage } from "./helpers.mjs";

/**
 * The buttons that open a dialog or a popover with no script (`command`, `commandfor`), in a browser
 * without Invoker Commands (js/commands.js). Playwright's browsers have them, so the page is made
 * one that does not: `commandForElement` is gone before the runtime runs, and the browser's own
 * command is refused at its `command` event, which is trusted as the module's is not. A browser that
 * has them fetches none of it.
 * @param {import("@playwright/test").Browser} browser
 */
export async function commandFallback(browser) {
  /** @param {import("@playwright/test").Page} page @param {string} path */
  const open = async (page, path) => {
    /** @type {string[]} */
    const fetched = [];
    page.on("requestfinished", (r) => /^\/corten\/[^/]+\/commands\.js$/.test(new URL(r.url()).pathname) && fetched.push(r.url()));
    await page.goto(`${base}${path}`);
    await page.waitForLoadState("load");
    return fetched;
  };
  const without = (/** @type {import("@playwright/test").Page} */ page) => driverStep("command fallback: take the commands away", page.addInitScript(() => {
    Reflect.deleteProperty(HTMLButtonElement.prototype, "commandForElement");
    addEventListener("command", (event) => event.isTrusted && event.preventDefault(), true);
  }));

  await withPage(browser, "browser with commands", async (page) => {
    const fetched = await open(page, "/news");
    await page.waitForTimeout(300);
    const has = await page.evaluate(() => "commandForElement" in HTMLButtonElement.prototype);
    check("a browser with Invoker Commands fetches no module for them", has && fetched.length === 0, `${has} ${fetched.join()}`);
  });

  for (const path of ["/news", "/smoke/handlers"]) await withPage(browser, `browser without commands: ${path}`, async (page) => {
    await without(page);
    const fetched = await open(page, path);
    for (let waited = 0; fetched.length === 0 && waited < 5000; waited += 50) await page.waitForTimeout(50);
    // Added after the runtime started, as a patch adds one.
    await page.evaluate(() => {
      const add = (/** @type {Element} */ to, /** @type {string} */ tag, /** @type {Record<string, string>} */ attrs, text = "") => {
        const el = document.createElement(tag);
        for (const [name, value] of Object.entries(attrs)) el.setAttribute(name, value);
        el.textContent = text;
        to.append(el);
        return el;
      };
      const main = /** @type {HTMLElement} */ (document.querySelector("main"));
      const button = (/** @type {Element} */ to, /** @type {string} */ id, /** @type {string} */ command, /** @type {string} */ target, attrs = {}) =>
        add(to, "button", { id, type: "button", command, commandfor: target, ...attrs }, id);
      const dialog = add(main, "dialog", { id: "cmd-dialog" });
      button(main, "cmd-open", "show-modal", "cmd-dialog");
      button(main, "cmd-missing", "show-modal", "cmd-nowhere");
      button(main, "cmd-own", "--Mine", "cmd-dialog");
      button(main, "cmd-unknown", "constructor", "cmd-popover");
      button(main, "cmd-off", "show-modal", "cmd-dialog", { disabled: "" });
      button(main, "cmd-refused", "show-modal", "cmd-dialog").addEventListener("click", (event) => event.preventDefault());
      button(main, "cmd-stopped", "show-modal", "cmd-dialog").addEventListener("click", (event) => event.stopImmediatePropagation());
      button(dialog, "cmd-close", "close", "cmd-dialog", { value: "kept" });
      button(dialog, "cmd-ask", "request-close", "cmd-dialog", { value: "asked" });
      add(main, "div", { id: "cmd-popover", popover: "" }, "popover");
      for (const command of ["show-popover", "hide-popover", "toggle-popover"]) button(main, `cmd-${command}`, command, "cmd-popover");
    });
    const state = () => page.evaluate(() => {
      const dialog = /** @type {HTMLDialogElement} */ (document.querySelector("#cmd-dialog"));
      return { modal: dialog.matches(":modal"), open: dialog.open, value: dialog.returnValue, focus: document.activeElement?.id };
    });
    /** Presses a button by the keyboard, which every engine focuses, and reads the dialog once the press is done. @param {string} id */
    const press = async (id) => {
      await driverStep(`command fallback: press ${id}`, page.locator(`#${id}`).press("Enter"), 5000);
      await page.evaluate(() => new Promise((resolve) => setTimeout(() => setTimeout(resolve))));
      return state();
    };
    const opened = await press("cmd-open");
    const closed = await press("cmd-close");
    check(
      `without Invoker Commands a button opens its dialog as a modal and closes it with its value, and focus goes back to the button (${path})`,
      fetched.length === 1 && opened.modal && !closed.open && closed.value === "kept" && closed.focus === "cmd-open",
      JSON.stringify({ fetched: fetched.length, opened, closed }),
    );
    if (path !== "/news") return;
    // The `command` event: an app's own command reaches its target, and a target may refuse one.
    await page.evaluate(() => {
      const dialog = /** @type {HTMLElement} */ (document.querySelector("#cmd-dialog"));
      dialog.addEventListener("command", (/** @type {any} */ event) => {
        if (event.isTrusted) return;
        dialog.dataset.said = `${dialog.dataset.said ?? ""}${event.command} from ${event.source.id};`;
        if (dialog.dataset.refuse) event.preventDefault();
      });
      dialog.dataset.refuse = "yes";
    });
    const kept = await press("cmd-open");
    await press("cmd-own");
    const said = await page.evaluate(() => {
      const { dataset } = /** @type {HTMLElement} */ (document.querySelector("#cmd-dialog"));
      delete dataset.refuse;
      return dataset.said;
    });
    check(
      "without Invoker Commands the target still gets the command event, an app's own included, and may refuse it",
      !kept.open && said === "show-modal from cmd-open;--Mine from cmd-own;",
      JSON.stringify({ kept, said }),
    );
    const quiet = [await press("cmd-missing"), await press("cmd-own"), await press("cmd-refused")];
    // `click()` does nothing on a disabled button, so the event is sent to it.
    await page.evaluate(() => {
      document.querySelector("#cmd-off")?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
      return new Promise((resolve) => setTimeout(resolve));
    });
    quiet.push(await state());
    check("a command for nothing, an app's own, a click its page refused and a disabled button open nothing", quiet.every((s) => !s.open), JSON.stringify(quiet));
    /** @type {string[]} */
    const thrown = [];
    page.on("pageerror", (error) => thrown.push(String(error)));
    await page.evaluate(() => {
      const dialog = /** @type {HTMLDialogElement} */ (document.querySelector("#cmd-dialog"));
      dialog.popover = "manual";
      dialog.showPopover();
    });
    const asPopover = await press("cmd-open");
    await page.evaluate(() => document.querySelector("#cmd-dialog")?.removeAttribute("popover"));
    check("show-modal on a dialog that is open as a popover does nothing", !asPopover.open && thrown.length === 0, JSON.stringify({ asPopover, thrown }));
    const stopped = await press("cmd-stopped");
    await page.evaluate(() => document.querySelector("#cmd-dialog")?.addEventListener("cancel", (event) => event.preventDefault(), { once: true }));
    const refused = await press("cmd-ask");
    const asked = await press("cmd-ask");
    check(
      "a click another listener stopped still opens it, and request-close asks the page, which may refuse",
      stopped.modal && refused.open && !asked.open && asked.value === "asked",
      JSON.stringify({ stopped, refused, asked }),
    );
    // As in a browser from before `requestClose()`.
    await page.evaluate(() => {
      Reflect.deleteProperty(HTMLDialogElement.prototype, "requestClose");
      const dialog = /** @type {HTMLDialogElement} */ (document.querySelector("#cmd-dialog"));
      dialog.returnValue = "";
      dialog.addEventListener("cancel", (event) => event.preventDefault(), { once: true });
    });
    await press("cmd-open");
    const older = [await press("cmd-ask"), await press("cmd-ask")];
    check("request-close asks the page where the browser has no requestClose()", Boolean(older[0]?.open && !older[1]?.open && older[1]?.value === "asked"), JSON.stringify(older));
    // A browser with the commands never runs `popovertarget` on a button with `commandfor`, so what
    // is checked is that the button was made one, before it is pressed.
    const popovers = [];
    for (const command of ["show-popover", "hide-popover", "toggle-popover"]) {
      popovers.push(await page.locator(`#cmd-${command}`).evaluate((el) => {
        el.dispatchEvent(new PointerEvent("pointerover", { bubbles: true, composed: true }));
        const button = /** @type {HTMLButtonElement} */ (el);
        return `${button.popoverTargetElement?.id} ${button.popoverTargetAction}`;
      }));
    }
    check("a popover's button becomes the platform's own before it is pressed", popovers.join() === "cmd-popover show,cmd-popover hide,cmd-popover toggle", popovers.join());
    // A button with that `popovertarget` and no `commandfor` is what an old browser runs.
    const shown = [];
    for (const id of ["show-popover", "hide-popover", "toggle-popover", "toggle-popover", "unknown"]) {
      const button = page.locator(`#cmd-${id}`);
      await button.dispatchEvent("pointerover");
      await button.evaluate((el) => {
        const { popoverTargetElement, popoverTargetAction } = /** @type {HTMLButtonElement} */ (el);
        document.querySelector("#cmd-as-old")?.remove();
        el.after(Object.assign(document.createElement("button"), { id: "cmd-as-old", type: "button", textContent: "old", popoverTargetElement, popoverTargetAction }));
      });
      await driverStep(`command fallback: press ${id} as an old browser has it`, page.locator("#cmd-as-old").press("Enter"), 5000);
      shown.push(await page.evaluate(() => document.querySelector("#cmd-popover")?.matches(":popover-open")));
    }
    check("and pressing it shows, hides and toggles the popover, and an unknown command does nothing", shown.join() === "true,false,true,false,false", shown.join());
    const left = await page.locator("#cmd-toggle-popover").evaluate((el) => {
      const button = /** @type {HTMLButtonElement} */ (el);
      const now = () => {
        button.dispatchEvent(new PointerEvent("pointerover", { bubbles: true, composed: true }));
        return button.popoverTargetElement?.id ?? "none";
      };
      const seen = [now()];
      for (const [name, value] of [["commandfor", "cmd-nowhere"], ["command", "constructor"], ["command", "show-modal"]]) {
        const was = button.getAttribute(name) ?? "";
        button.setAttribute(name, value);
        seen.push(now());
        button.setAttribute(name, was);
        seen.push(now());
      }
      button.removeAttribute("commandfor");
      seen.push(now());
      button.setAttribute("commandfor", "cmd-popover");
      return seen.join();
    });
    check(
      "a button that stops naming a popover's command stops opening that popover",
      left === "cmd-popover,none,cmd-popover,none,cmd-popover,none,cmd-popover,none",
      left,
    );
    // A `popovertarget` in the page's markup stays, and one the module set goes with the command. No
    // pointer comes over the button here: a press by key brings none. A browser with the commands
    // runs `popovertarget` only once `commandfor` has gone.
    const owned = await page.evaluate(async () => {
      const other = Object.assign(document.createElement("div"), { id: "cmd-other", popover: "auto", textContent: "other" });
      const popover = /** @type {HTMLElement} */ (document.querySelector("#cmd-popover"));
      popover.after(other);
      const button = /** @type {HTMLButtonElement} */ (document.querySelector("#cmd-toggle-popover")?.cloneNode(true));
      for (const name of ["popovertarget", "popovertargetaction"]) button.removeAttribute(name);
      button.id = "cmd-owned";
      popover.after(button);
      /** Clicks it, and says what it has then and which popover that opened. */
      const press = () => {
        button.click();
        const open = [popover, other].filter((el) => el.matches(":popover-open"));
        for (const el of open) el.hidePopover();
        return `${button.popoverTargetElement?.id ?? "none"} ${button.getAttribute("popovertargetaction")} opened ${open.map((el) => el.id).join("+") || "none"}`;
      };
      const seen = [press()];
      button.removeAttribute("commandfor");
      seen.push(press());
      button.setAttribute("commandfor", "cmd-popover");
      button.setAttribute("command", "hide-popover");
      seen.push(press());
      button.setAttribute("popovertarget", "cmd-other");
      button.setAttribute("popovertargetaction", "toggle");
      seen.push(press());
      button.setAttribute("popovertargetaction", "show");
      seen.push(press());
      button.removeAttribute("commandfor");
      seen.push(press());
      other.remove();
      button.remove();
      return seen.join();
    });
    check(
      "a button keeps a popovertarget of the page's own, and gives back only the module's",
      owned === "cmd-popover toggle opened none,none null opened none,cmd-popover hide opened none,cmd-other toggle opened none,cmd-other show opened none,cmd-other show opened cmd-other",
      owned,
    );
    const late = await page.evaluate(async () => {
      const main = /** @type {HTMLElement} */ (document.querySelector("main"));
      const add = (/** @type {Element} */ to, /** @type {string} */ tag, /** @type {Record<string, string>} */ attrs) => {
        const el = document.createElement(tag);
        for (const [name, value] of Object.entries(attrs)) el.setAttribute(name, value);
        to.append(el);
        return el;
      };
      const box = add(main, "section", {});
      add(box, "dialog", { id: "cmd-late" });
      add(box, "p", { id: "cmd-plain" });
      const form = add(box, "form", { id: "cmd-form", popover: "" });
      for (const name of ["dispatchEvent", "hasAttribute", "popover"]) add(form, "input", { name });
      const button = /** @type {HTMLButtonElement} */ (add(box, "button", { type: "button" }));
      /** @type {string[]} */
      const said = [];
      const listen = (/** @type {any} */ event) => event.isTrusted || said.push(`${event.command} to ${event.target.id}`);
      addEventListener("command", listen, true);
      const names = (/** @type {string} */ command, /** @type {string} */ target) => {
        button.setAttribute("command", command);
        button.setAttribute("commandfor", target);
      };
      const press = async () => {
        button.click();
        await new Promise((resolve) => setTimeout(() => setTimeout(resolve)));
      };
      names("show-popover", "cmd-form");
      await press();
      if (button.popoverTargetElement !== form) said.push("not the form's");
      names("show-popover", "cmd-plain");
      await press();
      // Only an own command is for an element that is not HTML.
      box.append(Object.assign(document.createElementNS("http://www.w3.org/2000/svg", "svg"), { id: "cmd-svg" }));
      names("show-popover", "cmd-svg");
      await press();
      names("close", "cmd-dialog");
      button.addEventListener("click", () => names("show-modal", "cmd-late"), { once: true });
      await press();
      const open = [...document.querySelectorAll("dialog[open]")].map((el) => el.id).join();
      removeEventListener("command", listen, true);
      box.remove();
      return `${said.join()}; open: ${open}`;
    });
    check(
      "a form whose fields hide its members and an element that is no popover get the event, and a click listener may change what the button names",
      late === "show-popover to cmd-form,show-popover to cmd-plain,show-modal to cmd-late; open: cmd-late",
      late,
    );
    const sent = await page.evaluate(() => {
      const popover = /** @type {HTMLElement} */ (document.querySelector("#cmd-popover"));
      const button = /** @type {HTMLButtonElement} */ (document.querySelector("#cmd-toggle-popover"));
      /** @type {string[]} */
      const said = [];
      const press = () => button.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
      popover.addEventListener("command", (/** @type {any} */ event) => {
        if (event.isTrusted) return;
        said.push(`${event.command} from ${event.source.id}`);
        if (popover.dataset.refuse) event.preventDefault();
      });
      said.push(`went ${press()}`);
      popover.dataset.refuse = "yes";
      said.push(`went ${press()}`);
      // One already refused, by a listener that ran before the module's, asks nothing.
      const early = new MouseEvent("click", { bubbles: true, cancelable: true });
      early.preventDefault();
      button.dispatchEvent(early);
      return said.join();
    });
    check(
      "a popover gets the command event too, and refusing it refuses the click that would toggle it",
      sent === "toggle-popover from cmd-toggle-popover,went true,toggle-popover from cmd-toggle-popover,went false",
      sent,
    );
  });
}

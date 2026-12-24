import { base, check, engine, skip } from "./helpers.mjs";

/** @typedef {import("@playwright/test").Page} Page */

const at = `${base}/packing`;
const saidAt = "[role=status] > p";
/** The tasks, in the page's order. @param {Page} page */
const tasks = (page) => page.locator("form li [class*=name]").allTextContents();
/** @param {string[]} order @param {number} from @param {number} to */
const placed = (order, from, to) => {
  const rest = order.filter((_, i) => i !== from);
  return [...rest.slice(0, to), order[from], ...rest.slice(to)].join();
};
/** The middle of row `n`'s handle. @param {Page} page @param {number} n */
const handleAt = async (page, n) => {
  const box = await page.locator("form li").nth(n).locator("[aria-hidden]").boundingBox();
  if (!box) throw new Error(`row ${n} has no handle`);
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
};
/** Drags row `from` by its handle to the place of row `to`. @param {Page} page @param {number} from @param {number} to */
const drag = async (page, from, to, steps = 8) => {
  const [start, end] = [await handleAt(page, from), await handleAt(page, to)];
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y + Math.sign(to - from) * 6, { steps });
  await page.mouse.up();
};
/** Whether it shows within 5 s, so a check that waits for it fails by its name. @param {import("@playwright/test").Locator} what */
const shown = (what) =>
  what.waitFor({ timeout: 5000 }).then(
    () => true,
    () => false,
  );
/** The posts `page` sends, and whether they are `n` once the last is answered. @param {Page} page */
const counted = (page) => {
  /** @type {string[]} */
  const posts = [];
  page.on("request", (r) => r.method() === "POST" && posts.push(r.postData() ?? ""));
  /** @param {number} n */
  const posted = async (n) => {
    for (let i = 0; i < 50 && posts.length < n; i += 1) await page.waitForTimeout(20);
    await page.waitForFunction(() => !document.querySelector("form[aria-busy]"));
    // One more would have been sent by now.
    await page.waitForTimeout(100);
    return posts.length === n;
  };
  return { posts, posted };
};
const REFUSED = "The saved order is not the one this page had.";
/** What a full load shows: the saved order. @param {Page} page */
const saved = async (page) => {
  await page.reload();
  return (await tasks(page)).join();
};

/** @param {import("@playwright/test").Browser} browser */
export async function packing(browser) {
  // An order saved by dragging and with buttons.
  const page = await (await browser.newContext({ viewport: { width: 900, height: 700 } })).newPage();
  const { posts, posted } = counted(page);
  await page.goto(at);
  await page.waitForLoadState("networkidle");
  let order = await tasks(page);

  const still = await handleAt(page, 2);
  await page.mouse.click(still.x, still.y);
  await page.locator("form li").nth(2).click({ position: { x: 120, y: 20 } });
  check("a list put in order: a click on a handle or a row sends nothing", (await posted(0)) && (await tasks(page)).join() === order.join());

  await drag(page, 3, 1);
  let sent = await posted(1);
  const want = placed(order, 3, 1);
  const said = await page.locator(saidAt).first().textContent();
  check(
    "a list put in order: a dragged row is saved, and its new place is said",
    sent && (await tasks(page)).join() === want && said === `${order[3]} is now 2 of 5.` && (await saved(page)) === want,
    `${posts.length} post(s), ${said}`,
  );

  posts.length = 0;
  order = await tasks(page);
  await page.waitForLoadState("networkidle");
  await drag(page, 4, 0, 1);
  sent = await posted(1);
  check("a list put in order: a drag of one long step passes every row on its way", sent && (await saved(page)) === placed(order, 4, 0), `${posts.length} post(s)`);

  // Three drags while the first one's answer is on its way.
  posts.length = 0;
  order = await tasks(page);
  let held = 0;
  await page.route(at, async (route) => {
    if (route.request().method() === "POST" && held++ === 0) await new Promise((done) => setTimeout(done, 1500));
    await route.continue();
  });
  await page.waitForLoadState("networkidle");
  await drag(page, 0, 2);
  await drag(page, 4, 3);
  await drag(page, 1, 0);
  const quick = (await tasks(page)).join();
  await page.waitForTimeout(1600);
  sent = await posted(2);
  await page.unroute(at);
  check(
    "a list put in order: drags made before the answer to the first are all kept",
    sent && quick !== order.join() && (await tasks(page)).join() === quick && (await saved(page)) === quick,
    `${posts.length} post(s)`,
  );

  // The keyboard: the button keeps the focus while its row moves, and the row takes it at the top.
  posts.length = 0;
  order = await tasks(page);
  await page.waitForLoadState("networkidle");
  check("a list put in order: the first row offers no move", (await page.locator("form li").first().getByRole("button").count()) === 0);
  await page.getByRole("button", { name: `Move up: ${order[2]}` }).focus();
  await page.keyboard.press("Enter");
  sent = await posted(1);
  const kept = await page.evaluate(() => document.activeElement?.getAttribute("aria-label"));
  await page.keyboard.press("Enter");
  sent = (await posted(2)) && sent;
  const top = await page.evaluate(() => document.activeElement === document.querySelector("form li"));
  check(
    "a list put in order: a button moves its row from the keyboard and focus stays with it",
    sent && kept === `Move up: ${order[2]}` && top && (await saved(page)) === placed(order, 2, 0),
    `${posts.length} post(s), focus on ${kept}, then the row ${top}`,
  );

  // Someone else's order: a page only looked at leaves it, and a move made on the old one is refused.
  const other = await page.context().newPage();
  const { posted: otherPosted } = counted(other);
  await other.goto(at);
  await other.waitForLoadState("networkidle");
  await drag(page, 1, 3);
  await posted(3);
  const theirs = (await tasks(page)).join();
  const looked = await handleAt(other, 1);
  await other.mouse.click(looked.x, looked.y);
  const left = (await otherPosted(0)) && (await saved(page)) === theirs;
  await drag(other, 4, 0);
  const refused = await shown(other.locator(saidAt, { hasText: REFUSED }));
  check(
    "a list put in order: an order saved meanwhile is kept, and drawn where a move was refused",
    left && refused && (await tasks(other)).join() === theirs && (await saved(page)) === theirs,
  );
  await other.close();

  // A post that never arrives: the toaster says so, and the next move sends both.
  order = await tasks(page);
  await page.waitForLoadState("networkidle");
  await page.route(at, (route) => (route.request().method() === "POST" ? route.abort() : route.continue()));
  await drag(page, 0, 1);
  const failed = await shown(page.getByText("That did not go through"));
  await page.unroute(at);
  await drag(page, 4, 3);
  const both = (await tasks(page)).join();
  const next = await shown(page.locator(saidAt, { hasText: "is now 4 of 5." }));
  check(
    "a list put in order: a move that never arrived is said, and saved with the next",
    failed && next && both !== order.join() && (await saved(page)) === both,
  );

  // One that was saved and whose answer is lost: the next is refused, on the order that has the first.
  order = await tasks(page);
  await page.waitForLoadState("networkidle");
  await page.route(at, async (route) => {
    if (route.request().method() !== "POST") return route.continue();
    await route.fetch();
    await route.abort();
  });
  await drag(page, 0, 1);
  const lost = await shown(page.getByText("That did not go through"));
  await page.unroute(at);
  const first = placed(order, 0, 1);
  await drag(page, 4, 3);
  const again = await shown(page.locator(saidAt, { hasText: REFUSED }));
  const drawn = (await tasks(page)).join();
  await drag(page, 4, 3);
  const third = await shown(page.locator(saidAt, { hasText: "is now 4 of 5." }));
  check(
    "a list put in order: after a saved move whose answer is lost, the next is refused once and that move is kept",
    lost && again && drawn === first && third && (await saved(page)) === placed(first.split(","), 4, 3),
    `${lost} ${again} ${drawn === first} ${third}`,
  );
  await page.context().close();

  const byTouch = "a list put in order: a finger drags a row by its handle, and scrolls or taps without sending";
  const cancelled = "a list put in order: a drag the browser cancels puts the row back and sends nothing";
  const twoFingers = "a list put in order: a second finger on the handle leaves the drag to the first";
  const twoRows = "a list put in order: a row that another finger's drag passed can still be dragged";
  if (engine === "chromium") {
    const touch = await (await browser.newContext({ viewport: { width: 390, height: 420 }, hasTouch: true, isMobile: true })).newPage();
    const { posts: sends, posted: answered } = counted(touch);
    await touch.goto(at);
    await touch.waitForLoadState("networkidle");
    const cdp = await touch.context().newCDPSession(touch);
    /** @param {{ x: number, y: number }} from @param {number} dy */
    const swipe = async ({ x, y }, dy) => {
      await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
      for (let i = 1; i <= 10; i += 1) await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x, y: y + (dy * i) / 10 }] });
      await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    };
    const was = await tasks(touch);
    const handle = await handleAt(touch, 1);
    await swipe({ x: handle.x + 120, y: handle.y }, -80);
    await touch.waitForTimeout(300); // until the scroll rests
    const scrolled = await touch.evaluate(() => scrollY);
    const now = await handleAt(touch, 1);
    await touch.touchscreen.tap(now.x + 120, now.y);
    await touch.touchscreen.tap(now.x, now.y);
    const quiet = (await answered(0)) && (await tasks(touch)).join() === was.join();
    const early = sends.length;
    const [start, end] = [await handleAt(touch, 1), await handleAt(touch, 2)];
    await swipe(start, end.y - start.y + 6);
    const once = await answered(1);
    check(
      byTouch,
      scrolled > 0 && quiet && once && (await saved(touch)) === placed(was, 1, 2),
      `scrolled ${scrolled}, ${early} post(s) before the drag, ${sends.length} after`,
    );

    // Each starts with a finger that has dragged the second row past the next.
    /** @param {"touchStart" | "touchMove" | "touchEnd" | "touchCancel"} type @param {{ x: number, y: number, id: number }[]} touchPoints */
    const finger = (type, touchPoints) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints });
    const held = async () => {
      sends.length = 0;
      const [from, past] = [await handleAt(touch, 1), await handleAt(touch, 2)];
      const name = (await tasks(touch))[1];
      await finger("touchStart", [{ ...from, id: 0 }]);
      await finger("touchMove", [{ x: from.x, y: past.y + 6, id: 0 }]);
      await shown(touch.locator("form li").nth(2).filter({ hasText: name }));
      return { x: from.x, y: past.y + 6, id: 0 };
    };
    await touch.waitForLoadState("networkidle");
    let before = await tasks(touch);
    await held();
    const moved = (await tasks(touch)).join() === placed(before, 1, 2);
    await finger("touchCancel", []);
    const back = (await answered(0)) && (await tasks(touch)).join() === before.join();
    // The row it was above is gone by then: it has no place to go back to.
    await held();
    await touch.locator("form li").nth(1).evaluate((row) => row.remove());
    await finger("touchCancel", []);
    const unsent = await answered(0);
    check(cancelled, moved && back && unsent && (await saved(touch)) === before.join(), `moved ${moved}, back ${back}, nothing sent ${unsent}`);
    await touch.waitForLoadState("networkidle");

    before = await tasks(touch);
    const one = await held();
    const two = { x: one.x + 4, y: one.y - 4, id: 1 };
    await finger("touchStart", [one, two]);
    await finger("touchMove", [one, { ...two, y: two.y - 120 }]);
    await finger("touchEnd", [{ ...two, y: two.y - 120 }]);
    const waited = await answered(0);
    await finger("touchEnd", [one]);
    const sent = await answered(1);
    check(twoFingers, waited && sent && (await saved(touch)) === placed(before, 1, 2), `${waited}, ${sends.length} post(s)`);

    await touch.waitForLoadState("networkidle");
    before = await tasks(touch);
    sends.length = 0;
    const [mine, passed] = [await handleAt(touch, 1), await handleAt(touch, 2)];
    const [a, b] = [{ ...mine, id: 0 }, { ...passed, id: 1 }];
    await finger("touchStart", [a]);
    await finger("touchStart", [a, b]);
    const past = { ...a, y: b.y + 6 };
    await finger("touchMove", [past, b]);
    await finger("touchEnd", [past]);
    await finger("touchEnd", [b]);
    const crossed = await answered(1);
    // The passed row is the second now.
    const [from, to] = [await handleAt(touch, 1), await handleAt(touch, 3)];
    await swipe(from, to.y - from.y + 6);
    const both = await answered(2);
    check(twoRows, crossed && both && (await saved(touch)) === placed(placed(before, 1, 2).split(","), 1, 3), `${sends.length} post(s)`);
    await touch.context().close();
  } else {
    for (const name of [byTouch, cancelled, twoFingers, twoRows]) skip(name, "Playwright drags by touch in Chromium alone");
  }

  const plain = await (await browser.newContext({ javaScriptEnabled: false })).newPage();
  await plain.goto(at);
  order = await tasks(plain);
  // The form posts back to the page's own address, so what only the next page shows says that it is there.
  /** @param {Page} on @param {string} task @param {import("@playwright/test").Locator} next */
  const pressed = async (on, task, next) => {
    await on.getByRole("button", { name: `Move up: ${task}` }).click();
    const there = await shown(next);
    await on.waitForLoadState();
    return there;
  };
  /** Row `n`, once it is `task`. @param {Page} on @param {number} n @param {string} task */
  const row = (on, n, task) => on.locator("form li").nth(n).filter({ hasText: task });
  const up = await pressed(plain, order[3], row(plain, 2, order[3]));
  check("a list put in order, no script: the button moves its row", up && (await tasks(plain)).join() === placed(order, 3, 2) && plain.url() === at);
  const toldPlain = "a list put in order, no script: the page says where the row is now";
  // The notice rides in a `__Host-` cookie, which must be Secure.
  if (engine === "webkit") skip(toldPlain, "Playwright's WebKit never sends a Secure cookie back over http");
  else check(toldPlain, await shown(plain.getByText(`${order[3]} is now 3 of 5.`)));

  // The order changes under a page: its refusal is above the list.
  const under = await plain.context().newPage();
  await under.goto(at);
  const second = (await tasks(under))[1];
  const changed = await pressed(under, second, row(under, 0, second));
  const theirsNow = (await tasks(under)).join();
  const text = (await pressed(plain, (await tasks(plain))[4], plain.getByText(REFUSED))) ? await plain.getByText(REFUSED).boundingBox() : null;
  const list = await plain.locator("form ol").boundingBox();
  check(
    "a list put in order, no script: a refusal is said above the list, which is the saved order",
    changed && text !== null && list !== null && text.y + text.height <= list.y && (await tasks(plain)).join() === theirsNow,
  );
  await plain.context().close();
}

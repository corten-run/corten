import { base, engine, skip, check } from "./helpers.mjs";

export async function steps(orders) {
  // Steps: counted, a Done step drawn with a check mark a screen reader does not read (its words
  // are, and are not shown), the current one filled, and a step with no page a <span>, numbered
  // but not a link.
  const draft = await orders.context().newPage();
  await draft.goto(`${base}/`);
  const steps = await draft.evaluate(() =>
    [...document.querySelectorAll("nav[class*='steps__steps'] li")].map((li) => {
      const step = /** @type {HTMLElement} */ (li.firstElementChild);
      const mark = getComputedStyle(step, "::before");
      const status = step.querySelector("[class*='steps__status']");
      return {
        tag: step.tagName,
        checked: mark.content.includes("\u2713"),
        numbered: mark.content.startsWith("counter(kit-step)") && mark.width === mark.height && parseFloat(mark.width) > 20,
        blocked: mark.content.startsWith('"!"'),
        fill: mark.backgroundColor,
        line: getComputedStyle(li, "::after").backgroundColor,
        hidden: status ? status.getBoundingClientRect().width <= 1 : null,
      };
    }),
  );
  const [done, now, blocked, later] = steps;
  check(
    "Steps: the done step is drawn with a check mark, the current filled, a blocked one with ! in its own color, the others numbered",
    steps.length === 4 &&
      done.checked && !now.checked && !later.checked && now.numbered && later.numbered && !done.numbered &&
      blocked.blocked && !blocked.numbered && !blocked.checked && !later.blocked &&
      done.fill !== now.fill && now.fill !== later.fill && blocked.fill !== later.fill && blocked.fill !== now.fill && done.line !== now.line,
    JSON.stringify(steps),
  );
  // A description is shown under its step's name, not part of the link's name; on a phone it is
  // read and not shown.
  const described = () =>
    draft.evaluate(() =>
      [...document.querySelectorAll("nav[class*='steps__steps'] li")].map((li) => {
        const note = li.querySelector("[class*='steps__description']");
        if (!note) return null;
        const name = /** @type {HTMLElement} */ (li.firstElementChild).getBoundingClientRect();
        // The name's own text, which ends where its column should (the element stretches to it).
        const words = document.createRange();
        words.selectNodeContents(/** @type {Node} */ (li.firstElementChild?.firstChild));
        const text = words.getBoundingClientRect();
        const box = note.getBoundingClientRect();
        // The line to the next step starts by the name, not past the description.
        const line = li.matches(":last-child") ? null : getComputedStyle(li, "::after").width;
        return {
          text: note.textContent,
          below: box.top >= name.bottom - 1,
          shown: box.width > 1 && box.height > 1,
          inLink: !!note.closest("a"),
          marked: getComputedStyle(note, "::before").content !== "none",
          top: Math.round(li.getBoundingClientRect().top),
          gap: Math.round(li.getBoundingClientRect().right - text.right - (line === null ? 0 : parseFloat(line))),
        };
      }),
    );
  const notes = await described();
  // Each step on a row starts at its top, a step with a description or not.
  const tops = await draft.evaluate(() => [...document.querySelectorAll("nav[class*='steps__steps'] li")].map((li) => Math.round(li.getBoundingClientRect().top)));
  // A long description wraps inside the step, and the step's name does not.
  const longNote = await draft.evaluate(() => {
    const note = /** @type {HTMLElement} */ (document.querySelector("nav[class*='steps__steps'] [class*='steps__description']"));
    const was = note.textContent;
    note.textContent = "Price, quantity and condition, and a note to the buyer on the card's centering and edges";
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
    const out = { lines: Math.round(note.getBoundingClientRect().height / parseFloat(getComputedStyle(note).lineHeight)), width: note.getBoundingClientRect().width / rem };
    note.textContent = was;
    return out;
  });
  const flow = draft.getByRole("navigation", { name: "Listing steps" });
  const named = await flow.getByRole("link").evaluateAll((all) => all.map((a) => a.getAttribute("aria-current") ?? ""));
  check(
    "Steps: a screen reader hears the done and blocked steps' status, the page does not show it, and a step not reachable is no link",
    (await flow.getByRole("link", { name: "Read the guide (done)", exact: true }).count()) === 1 &&
      (await flow.getByRole("link", { name: "Draft", exact: true }).count()) === 1 &&
      named.join() === ",step" &&
      done.hidden === true &&
      blocked.tag === "SPAN" &&
      blocked.hidden === true &&
      later.tag === "SPAN" &&
      later.hidden === true,
    JSON.stringify({ named, done, blocked, later }),
  );
  check(
    "Steps: a description is shown under its step's name, outside the link, with no mark of its own, and the line starts by the name",
    notes.length === 4 && notes[0] === null && notes[3] === null && [notes[1], notes[2]].every((n) => n && n.below && n.shown && !n.inLink && !n.marked && n.gap <= 10),
    JSON.stringify(notes),
  );
  // Tops within a step's height of each other are one row; a wrapped row starts well below.
  const rowsAligned = tops.every((t, i) => i === 0 || t === tops[i - 1] || t - tops[i - 1] > 30);
  check("Steps: the steps of a row share a top, and a long description wraps", rowsAligned && longNote.lines >= 2 && longNote.width <= 16.01, JSON.stringify({ tops, longNote }));
  await draft.setViewportSize({ width: 320, height: 640 });
  await draft.waitForFunction(() => innerWidth === 320, null, { timeout: 5000 }).catch(() => {});
  const fits = await draft.evaluate(() => ({ fits: document.documentElement.scrollWidth <= innerWidth, width: innerWidth }));
  check("Steps: on a phone they fit the page", fits.fits && fits.width === 320, JSON.stringify(fits));
  const phoneNotes = await described();
  check(
    "Steps: on a phone a description is not shown and is still in the page",
    [phoneNotes[1], phoneNotes[2]].every((n) => n && !n.shown && n.text),
    JSON.stringify(phoneNotes),
  );
  const mobileRows = await draft.evaluate(() => {
    const flow = /** @type {HTMLElement} */ (document.querySelector("nav[class*='steps__steps']"));
    const list = /** @type {HTMLElement} */ (flow.querySelector("ol"));
    const line = (li) => {
      const style = getComputedStyle(li, "::after");
      if (style.display === "none" || style.content === "none" || parseFloat(style.width) <= 0) return null;
      const box = li.getBoundingClientRect();
      const width = parseFloat(style.width);
      const left = parseFloat(style.left);
      const right = parseFloat(style.right);
      const start = Number.isFinite(left) ? box.left + left : box.right - right - width;
      return { start, end: start + width };
    };
    const read = (root) => [...root.querySelectorAll(":scope > li")].map((li) => ({
      box: li.getBoundingClientRect(),
      mark: li.firstElementChild.getBoundingClientRect(),
      line: line(li),
    }));
    const four = read(list);
    const extra = /** @type {HTMLElement} */ (flow.cloneNode(true));
    const extraList = /** @type {HTMLElement} */ (extra.querySelector("ol"));
    const originals = [...extraList.children];
    for (let i = 0; extraList.children.length < 7; i++) extraList.append(originals[i % originals.length].cloneNode(true));
    extra.style.position = "absolute";
    extra.style.inlineSize = `${flow.getBoundingClientRect().width}px`;
    extra.style.visibility = "hidden";
    document.body.append(extra);
    const seven = read(extraList);
    const rows = (items) => {
      const grouped = [];
      for (const item of items) {
        const row = grouped.find((same) => Math.abs(same[0].box.top - item.box.top) <= 1);
        if (row) row.push(item);
        else grouped.push([item]);
      }
      return grouped;
    };
    const noLoose = (items, bounds) => rows(items).every((row) => {
      const first = row[0];
      const last = row[row.length - 1];
      const firstHasNoLine = first.line === null;
      const markCenter = (last.mark.left + last.mark.right) / 2;
      const lastHasNoTail = last.line === null || (direction === "rtl" ? last.line.start >= markCenter - 1 : last.line.end <= markCenter + 1);
      return firstHasNoLine && lastHasNoTail && row.every((item) => !item.line || (item.line.start >= bounds.left - 1 && item.line.end <= bounds.right + 1));
    });
    const rowItems = rows(seven);
    const direction = getComputedStyle(list).direction;
    const extraBounds = extraList.getBoundingClientRect();
    const noLooseEnds = noLoose(seven, extraBounds);
    const source = [...list.children];
    const variants = [1, 2, 3, 5].map((count) => {
      const sample = /** @type {HTMLElement} */ (flow.cloneNode(true));
      const sampleList = /** @type {HTMLElement} */ (sample.querySelector("ol"));
      while (sampleList.children.length > count) sampleList.lastElementChild.remove();
      for (let i = sampleList.children.length; i < count; i++) sampleList.append(source[i % source.length].cloneNode(true));
      sample.style.position = "absolute";
      sample.style.inlineSize = `${flow.getBoundingClientRect().width}px`;
      sample.style.visibility = "hidden";
      document.body.append(sample);
      const items = read(sampleList);
      const bounds = sampleList.getBoundingClientRect();
      const result = {
        count,
        rowLengths: rows(items).map((row) => row.length),
        noLooseEnds: noLoose(items, bounds),
        pageWidth: document.documentElement.scrollWidth <= innerWidth,
        secondRowFirstLine: rows(items)[1]?.[0]?.line ?? null,
        centers: items.map((item) => (item.mark.left + item.mark.right) / 2),
      };
      sample.remove();
      return result;
    });
    const longWord = /** @type {HTMLElement} */ (flow.cloneNode(true));
    const longWordList = /** @type {HTMLElement} */ (longWord.querySelector("ol"));
    const longWordText = [...longWordList.firstElementChild.firstElementChild.childNodes].find((node) => node.nodeType === Node.TEXT_NODE);
    longWordText.textContent = "ANameWithNoSpacesThatMustBreakInsideItsColumn";
    longWord.style.position = "absolute";
    longWord.style.inlineSize = `${flow.getBoundingClientRect().width}px`;
    longWord.style.visibility = "hidden";
    document.body.append(longWord);
    const longWordFits = document.documentElement.scrollWidth <= innerWidth && longWordList.getBoundingClientRect().width <= innerWidth;
    longWord.remove();
    // Four names of a few words, long enough to fill their columns: the space between neighbours on
    // each line, and whether each connector still ends at its own mark, read from either side.
    const names = /** @type {HTMLElement} */ (flow.cloneNode(true));
    const namesList = /** @type {HTMLElement} */ (names.querySelector("ol"));
    names.style.position = "absolute";
    names.style.insetInlineStart = "0";
    names.style.inlineSize = `${flow.getBoundingClientRect().width}px`;
    names.style.visibility = "hidden";
    document.body.append(names);
    const words = ["Prepare the file", "Download it", "Upload it to TCGplayer", "Confirm the upload"].map((name, i) => {
      const text = /** @type {Text} */ ([...namesList.children[i].firstElementChild.childNodes].find((node) => node.nodeType === Node.TEXT_NODE));
      text.data = name;
      const range = document.createRange();
      range.selectNodeContents(text);
      return range;
    });
    const named = ["ltr", "rtl"].map((dir) => {
      names.dir = dir;
      const lines = words.map((range) => [...range.getClientRects()]);
      const gaps = lines.slice(1).flatMap((own, i) =>
        own.flatMap((line) => lines[i].filter((before) => Math.abs(before.top - line.top) < 4)
          .map((before) => Math.max(line.left - before.right, before.left - line.right))),
      );
      const marks = read(namesList);
      const connectors = marks.slice(1).every((item, i) => {
        const [from, to] = [marks[i].mark, item.mark].map((mark) => (mark.left + mark.right) / 2).sort((a, b) => a - b);
        return item.line && Math.abs(item.line.start - from - 14) <= 1 && Math.abs(to - item.line.end - 14) <= 1;
      });
      return { dir, gaps, connectors, mirrored: marks[0].mark.left > marks[1].mark.left };
    });
    names.remove();
    extra.remove();
    // The issue's repro has a 16px root and 16px page gutters, unlike this gallery's compact
    // theme. Keep that measurement explicit so the test catches the padding regression in the
    // app-author dimensions that caused it.
    const wordCase = /** @type {HTMLElement} */ (flow.cloneNode(true));
    const wordList = /** @type {HTMLElement} */ (wordCase.querySelector("ol"));
    const rootSize = document.documentElement.style.fontSize;
    document.documentElement.style.fontSize = "16px";
    wordCase.style.position = "absolute";
    wordCase.style.insetInlineStart = "0";
    wordCase.style.inlineSize = `${innerWidth - 32}px`;
    wordCase.style.setProperty("--control-font-size", ".875rem");
    wordCase.style.visibility = "hidden";
    document.body.append(wordCase);
    const downloadText = /** @type {Text} */ ([...wordList.children[1].firstElementChild.childNodes].find((node) => node.nodeType === Node.TEXT_NODE));
    downloadText.data = "Download";
    const download = document.createRange();
    download.selectNodeContents(downloadText);
    const downloadFits = download.getClientRects().length === 1;
    wordCase.remove();
    document.documentElement.style.fontSize = rootSize;
    const centers = four.map((item) => (item.mark.left + item.mark.right) / 2);
    const even = centers.every((center, i) => i === 0 || Math.abs(center - centers[i - 1] - (centers[1] - centers[0])) <= 1);
    const first = rowItems[0] ?? [];
    const second = rowItems[1] ?? [];
    const aligned = second.length === 3 && second.every((item, i) => Math.abs((item.mark.left + item.mark.right) / 2 - (first[i].mark.left + first[i].mark.right) / 2) <= 1);
    return {
      fourRows: new Set(four.map((item) => Math.round(item.box.top))).size,
      even,
      aligned,
      noLooseEnds,
      rowLengths: rowItems.map((row) => row.length),
      pageWidth: document.documentElement.scrollWidth <= innerWidth,
      variants,
      longWordFits,
      named,
      downloadFits,
      doneAtWrappedRowStartHasNoLine: variants.at(-1).secondRowFirstLine === null,
      mark5UnderMark1: Math.abs(variants.at(-1).centers[4] - variants.at(-1).centers[0]) <= 1,
    };
  });
  check(
    "Steps: on a 320px phone four marks share an even line, seven marks align their second row, connectors have no loose ends, and the page does not scroll sideways",
    mobileRows.fourRows === 1 && mobileRows.even && mobileRows.aligned && mobileRows.noLooseEnds && mobileRows.pageWidth &&
      JSON.stringify(mobileRows.variants.map((variant) => variant.rowLengths)) === JSON.stringify([[1], [2], [3], [4, 1]]) &&
      mobileRows.variants.every((variant) => variant.noLooseEnds && variant.pageWidth) && mobileRows.longWordFits && mobileRows.downloadFits &&
      mobileRows.doneAtWrappedRowStartHasNoLine && mobileRows.mark5UnderMark1,
    JSON.stringify(mobileRows),
  );
  check(
    "Steps: on a 320px phone neighbouring names that fill their columns keep a space between them, and each connector reaches from mark to mark, right to left too",
    mobileRows.named.every((row) => row.gaps.length >= 3 && row.gaps.every((gap) => gap >= 3.5) && row.connectors && row.mirrored === (row.dir === "rtl")),
    JSON.stringify(mobileRows.named),
  );
  await draft.setViewportSize({ width: 390, height: 640 });
  await draft.waitForFunction(() => innerWidth === 390, null, { timeout: 5000 }).catch(() => {});
  const touchNames = await draft.evaluate(() => {
    const flow = /** @type {HTMLElement} */ (document.querySelector("nav[class*='steps__steps']"));
    const names = /** @type {HTMLElement} */ (flow.cloneNode(true));
    const list = /** @type {HTMLElement} */ (names.querySelector("ol"));
    const values = ["Address", "Shipping", "Payment", "Review"];
    const rootSize = document.documentElement.style.fontSize;
    document.documentElement.style.fontSize = "16px";
    names.style.position = "absolute";
    names.style.insetInlineStart = "0";
    names.style.inlineSize = `${innerWidth - 32}px`;
    names.style.setProperty("--control-font-size", "1rem");
    names.style.visibility = "hidden";
    document.body.append(names);
    const ranges = values.map((value, i) => {
      const text = /** @type {Text} */ ([...list.children[i].firstElementChild.childNodes].find((node) => node.nodeType === Node.TEXT_NODE));
      text.data = value;
      const range = document.createRange();
      range.selectNodeContents(text);
      return { text, range };
    });
    const lines = ranges.map(({ range }) => [...range.getClientRects()]);
    const gaps = lines.slice(1).flatMap((own, i) => own.flatMap((line) => lines[i]
      .filter((before) => Math.abs(before.top - line.top) < 4)
      .map((before) => Math.max(line.left - before.right, before.left - line.right))));
    const shipping = ranges[1].text;
    const word = document.createRange();
    word.setStart(shipping, 0);
    word.setEnd(shipping, shipping.data.length);
    const box = names.getBoundingClientRect();
    const out = { gaps, shippingFits: word.getClientRects().length === 1, pageWidth: box.left >= 0 && box.right <= innerWidth && names.scrollWidth <= innerWidth };
    names.remove();
    document.documentElement.style.fontSize = rootSize;
    return out;
  });
  check(
    "Steps: at 390px with a 1rem control font, neighbouring names keep a space and Shipping stays whole",
    touchNames.gaps.length >= 3 && touchNames.gaps.every((gap) => gap >= 3.5) && touchNames.shippingFits && touchNames.pageWidth,
    JSON.stringify(touchNames),
  );
  await draft.setViewportSize({ width: 320, height: 640 });
  await draft.waitForFunction(() => innerWidth === 320, null, { timeout: 5000 }).catch(() => {});
  const zoomedNames = await draft.evaluate(() => {
    const flow = /** @type {HTMLElement} */ (document.querySelector("nav[class*='steps__steps']"));
    const names = /** @type {HTMLElement} */ (flow.cloneNode(true));
    const list = /** @type {HTMLElement} */ (names.querySelector("ol"));
    const values = ["Download receipt", "Shipping information", "Payment method", "Review and confirm"];
    const before = document.documentElement.style.fontSize;
    document.documentElement.style.fontSize = "32px";
    names.dir = "rtl";
    names.style.position = "absolute";
    names.style.insetInlineStart = "0";
    names.style.inlineSize = `${flow.getBoundingClientRect().width}px`;
    names.style.visibility = "hidden";
    document.body.append(names);
    for (const [i, value] of values.entries()) {
      const text = /** @type {Text} */ ([...list.children[i].firstElementChild.childNodes].find((node) => node.nodeType === Node.TEXT_NODE));
      text.data = value;
    }
    const box = names.getBoundingClientRect();
    const out = { pageWidth: box.left >= 0 && box.right <= innerWidth && names.scrollWidth <= innerWidth, listWidth: list.scrollWidth <= list.clientWidth };
    names.remove();
    document.documentElement.style.fontSize = before;
    return out;
  });
  check(
    "Steps: longer right-to-left names stay inside the page at 200% text size",
    zoomedNames.pageWidth && zoomedNames.listWidth,
    JSON.stringify(zoomedNames),
  );
  // A timeline (the orders page's payout): one step per row down the page, on a phone too, each
  // description shown beside its mark, the line from each mark down to the next, and a failed step
  // drawn with a cross in a color of its own, its words read and not shown.
  const payout = await orders.context().newPage();
  await payout.setViewportSize({ width: 390, height: 800 });
  await payout.goto(`${base}/orders`);
  const timeline = await payout.getByRole("list", { name: "Payout" }).evaluate((nav) =>
    [...nav.querySelectorAll("li")].map((li) => {
      const step = /** @type {HTMLElement} */ (li.firstElementChild);
      const mark = getComputedStyle(step, "::before");
      const note = /** @type {HTMLElement} */ (li.querySelector("[class*='steps__description']"));
      const line = getComputedStyle(li, "::after");
      const box = li.getBoundingClientRect();
      const status = step.querySelector("[class*='steps__status']");
      return {
        left: Math.round(box.left),
        top: Math.round(box.top),
        bottom: Math.round(box.bottom),
        note: note.checkVisibility() && note.getBoundingClientRect().width > 50 && note.getBoundingClientRect().right <= innerWidth,
        line: li.matches(":last-child") ? null : { width: line.width, height: parseFloat(line.height) },
        crossed: mark.content.includes("\u2715"),
        fill: mark.backgroundColor,
        hidden: status ? status.getBoundingClientRect().width <= 1 : null,
      };
    }),
  );
  const failedName = await payout.getByRole("list", { name: "Payout" }).locator("li").last().locator("span").first().textContent();
  // A name that wraps keeps its mark beside its first line, and the line down starts under the mark.
  // So with a theme's larger control font, whose line is taller than the mark.
  const wrapped = await payout.getByRole("list", { name: "Payout" }).evaluate((list) => {
    const li = /** @type {HTMLElement} */ (list.querySelector("li"));
    const step = /** @type {HTMLElement} */ (li.firstElementChild);
    const text = /** @type {Text} */ ([...step.childNodes].find((n) => n.nodeType === Node.TEXT_NODE));
    text.textContent = "Provider transfer submitted and waiting on the bank to answer";
    // A reference with no place to break, which must not widen the page (measured below).
    /** @type {HTMLElement} */ (li.querySelector("[class*='steps__description']")).textContent = `Reference ${"0123456789abcdef".repeat(4)}`;
    const measure = () => {
      const range = document.createRange();
      range.selectNodeContents(text);
      const lines = range.getClientRects();
      const first = lines[0];
      const mark = getComputedStyle(step, "::before");
      const top = step.getBoundingClientRect().top + parseFloat(getComputedStyle(step).paddingTop) + parseFloat(mark.marginTop);
      const foot = top + parseFloat(mark.height);
      const after = getComputedStyle(li, "::after");
      const line = li.getBoundingClientRect().top + parseFloat(after.top);
      const end = li.getBoundingClientRect().bottom - parseFloat(after.bottom);
      const next = /** @type {HTMLElement} */ (/** @type {Element} */ (li.nextElementSibling).firstElementChild);
      const head = next.getBoundingClientRect().top + parseFloat(getComputedStyle(next).paddingTop) + parseFloat(getComputedStyle(next, "::before").marginTop);
      return {
        lines: new Set([...lines].map((r) => Math.round(r.top))).size,
        beside: Math.abs((first.top + first.bottom) / 2 - (top + foot) / 2) <= 2,
        under: Math.abs(line - foot) <= 0.5,
        reaches: Math.abs(end - head) <= 0.5,
      };
    };
    const plain = measure();
    list.style.setProperty("--control-font-size", "1.5rem");
    const large = measure();
    list.style.removeProperty("--control-font-size");
    return { plain, large };
  });
  const fitsPayout = await payout.evaluate(() => document.documentElement.scrollWidth <= innerWidth);
  // A history is a list named by its label, not a navigation landmark: it goes nowhere. Exact,
  // as the payouts card's pager below it is a navigation named "Payouts".
  const payoutLandmarks = await payout.getByRole("navigation", { name: "Payout", exact: true }).count();
  // Under forced colors the line down keeps the text's color and a failed step its cross.
  const forcedTimeline = engine === "webkit" ? null : await (async () => {
    await payout.emulateMedia({ forcedColors: "active" });
    const out = await payout.getByRole("list", { name: "Payout" }).evaluate((list) => {
      const items = [...list.querySelectorAll("li")];
      const last = /** @type {Element} */ (items[items.length - 1].firstElementChild);
      return { line: getComputedStyle(items[0], "::after").backgroundColor, text: getComputedStyle(items[0]).color, cross: getComputedStyle(last, "::before").content };
    });
    await payout.emulateMedia({ forcedColors: "none" });
    return out;
  })();
  await payout.close();
  const [payStep1, payStep2, payStep3] = timeline;
  check(
    "Steps as a timeline: one step per row down the page on a phone, each description shown, a line down from each mark",
    timeline.length === 3 &&
      timeline.every((s) => s.left === payStep1.left && s.note) &&
      payStep2.top >= payStep1.bottom - 1 && payStep3.top >= payStep2.bottom - 1 &&
      [payStep1, payStep2].every((s) => s.line && s.line.width === "1px" && s.line.height > 10) &&
      fitsPayout,
    JSON.stringify({ timeline, fitsPayout }),
  );
  check(
    "Steps as a timeline: a name that wraps keeps its mark by its first line, the line running from its foot to the next mark, with a larger control font too",
    [wrapped.plain, wrapped.large].every((w) => w.lines > 1 && w.beside && w.under && w.reaches),
    JSON.stringify(wrapped),
  );
  check("Steps as a timeline: a list named by its label, not a navigation landmark", payoutLandmarks === 0, String(payoutLandmarks));
  const forcedTimelineName = "Steps as a timeline: under forced colors the line keeps the text's color and a failed step its cross";
  if (forcedTimeline) check(forcedTimelineName, forcedTimeline.line === forcedTimeline.text && forcedTimeline.cross.includes("\u2715"), JSON.stringify(forcedTimeline));
  else skip(forcedTimelineName, "Playwright's WebKit does not emulate forced colors");
  check(
    "Steps: a failed step is drawn with a cross in its own color, told from blocked and done, its words read and not shown",
    payStep3.crossed && !payStep1.crossed && payStep3.fill !== payStep1.fill && payStep3.fill !== blocked.fill && payStep3.hidden === true && failedName === "Paid(failed)",
    JSON.stringify({ payStep3, blocked: blocked.fill, failedName }),
  );
  // Under forced colors, which drop fills and shadows: the lines between steps keep the text's
  // color, the current step's mark is the system's highlight, and the current link is underlined.
  const forcedMarks = "Steps and NavBar: under forced colors the lines, the current and blocked steps and the current link are drawn";
  return { draft, forcedMarks };
}

// @ts-check
// GuestFollower (smoke.rs): a subscription the layout's own script holds, beside `<main>`.

/** Shows each line the asking guest is sent, for as long as the element is on the page. @param {HTMLElement} target @param {string} url @param {AbortSignal} signal */
export function follow(target, url, signal) {
  const source = new EventSource(url);
  signal.addEventListener("abort", () => source.close());
  const line = target.querySelector("p");
  source.addEventListener("patch", (event) => {
    if (line) line.textContent = event.data.replace(/<[^>]*>/g, "");
  });
}
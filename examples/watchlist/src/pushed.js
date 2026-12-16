// @ts-check
// Pushed (smoke.rs): two elements with one `data-on` text and a JSON array argument. The browser
// test presses them and reads back each one's array.

/**
 * Adds to the JSON array it was given and writes it into the element: each element with the same
 * `data-on` text keeps its own array, so another's clicks do not show in it.
 * @param {HTMLElement} button
 * @param {unknown} list the markup gives a JSON array
 */
export function push(button, list) {
  if (!Array.isArray(list)) return;
  list.push(list.length);
  button.textContent = JSON.stringify(list);
}

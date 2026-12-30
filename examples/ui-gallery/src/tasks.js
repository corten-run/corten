/** Each row being dragged: its pointer, and the row that was below it. @type {WeakMap<Element, { pointer: number, below: Element | null }>} */
const held = new WeakMap();

/** @param {PointerEvent} event @param {HTMLSpanElement} handle @param {HTMLLIElement} row */
export function grab(event, handle, row) {
  const from = held.get(row);
  // One left from a drag is not in the way: a row another finger's drag moved gets no `lostpointercapture`.
  if (event.button !== 0 || (from && handle.hasPointerCapture(from.pointer))) return;
  event.preventDefault();
  handle.setPointerCapture(event.pointerId);
  held.set(row, { pointer: event.pointerId, below: row.nextElementSibling });
}

/** The rows it passes move, not the row, so the handle keeps the pointer. @param {PointerEvent} event @param {HTMLLIElement} row */
export function drag(event, row) {
  if (held.get(row)?.pointer !== event.pointerId) return;
  while (row.previousElementSibling && event.clientY < middle(row.previousElementSibling)) row.after(row.previousElementSibling);
  while (row.nextElementSibling && event.clientY > middle(row.nextElementSibling)) row.before(row.nextElementSibling);
}

/** The browser took the pointer: the row goes back, and nothing is sent. @param {PointerEvent} event @param {HTMLLIElement} row */
export function cancel(event, row) {
  const from = held.get(row);
  if (from?.pointer !== event.pointerId) return;
  held.delete(row);
  if (!from.below || from.below.isConnected) row.parentElement?.insertBefore(row, from.below);
}

/** @param {PointerEvent} event @param {HTMLLIElement} row @param {HTMLFormElement} form @param {HTMLInputElement} moved */
export function drop(event, row, form, moved) {
  const from = held.get(row);
  if (from?.pointer !== event.pointerId) return;
  held.delete(row);
  if (row.nextElementSibling !== from.below) send(row, form, moved);
}
/**
 * A row's button, which the first row does not show: focus stays on the row there.
 * @param {MouseEvent} event @param {HTMLLIElement} row @param {HTMLFormElement} form @param {HTMLInputElement} moved
 */
export function raise(event, row, form, moved) {
  event.preventDefault();
  const above = row.previousElementSibling;
  if (!above) return;
  row.after(above);
  if (!row.previousElementSibling) row.focus();
  send(row, form, moved);
}

/** @param {HTMLLIElement} row @param {HTMLFormElement} form @param {HTMLInputElement} moved */
function send(row, form, moved) {
  moved.value = row.querySelector("input")?.value ?? "";
  form.requestSubmit();
}

/** @param {Element} row */
function middle(row) {
  const { top, height } = row.getBoundingClientRect();
  return top + height / 2;
}

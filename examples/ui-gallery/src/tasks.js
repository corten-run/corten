/** The row below each grabbed one, to tell a move from a tap. @type {WeakMap<Element, Element | null>} */
const below = new WeakMap();

/** @param {PointerEvent} event @param {HTMLSpanElement} handle @param {HTMLLIElement} row */
export function grab(event, handle, row) {
  if (event.button !== 0) return;
  event.preventDefault();
  handle.setPointerCapture(event.pointerId);
  below.set(row, row.nextElementSibling);
}

/**
 * The rows it passes move, not the row, so the handle keeps the pointer.
 * @param {PointerEvent} event @param {HTMLSpanElement} handle @param {HTMLLIElement} row
 */
export function drag(event, handle, row) {
  if (!handle.hasPointerCapture(event.pointerId)) return;
  const { previousElementSibling: above, nextElementSibling: next } = row;
  if (above && event.clientY < middle(above)) row.after(above);
  else if (next && event.clientY > middle(next)) row.before(next);
}

/** @param {HTMLLIElement} row @param {HTMLFormElement} form @param {HTMLInputElement} moved */
export function drop(row, form, moved) {
  if (row.nextElementSibling !== below.get(row)) send(row, form, moved);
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

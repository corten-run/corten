// @ts-check
/** @param {HTMLElement} root */
export function press(root) {
  root.title = "Key pressed";
}

/** @param {HTMLElement} root */
export function release(root) {
  root.title = "Key released";
}

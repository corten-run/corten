/** @typedef {{ left: HTMLInputElement, right: HTMLInputElement }} A0 */

/** @param {A0} parts */
export function join(parts) {
  parts.left.value += parts.right.value;
}

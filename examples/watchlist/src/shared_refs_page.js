/** @param {HTMLParagraphElement} part @param {HTMLOutputElement} out */
export function show_part(part, out) {
  out.value = part.textContent ?? "";
}

/** @param {HTMLElement} owner */
export function mark(owner) {
  owner.title = "Owner handler ran";
}

/** @param {HTMLParagraphElement} part @param {HTMLOutputElement} out */
export function show_part(part, out) {
  out.value = part.textContent ?? "";
}

/** @param {HTMLElement} owner */
export function mark_owner(owner) {
  owner.title = "Borrowed handler ran";
}

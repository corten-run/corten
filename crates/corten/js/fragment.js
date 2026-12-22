// The DOM's potential indicated element for a URL fragment: the fragment as written first, then
// its percent-decoding as UTF-8, where invalid bytes become U+FFFD.
/** @param {string} fragment @returns {Element | undefined} */
export function fragmentOf(fragment) {
  const find = (/** @type {string} */ name) =>
    name ? (document.getElementById(name) ?? Array.from(document.getElementsByName(name)).find((el) => el.localName === "a")) : undefined;
  const bytes = fragment.replace(/%([\da-f]{2})/gi, (_, hex) => String.fromCharCode(parseInt(hex, 16)));
  return find(fragment) ?? find(new TextDecoder(undefined, { ignoreBOM: true }).decode(Uint8Array.from(bytes, (c) => c.charCodeAt(0))));
}

- Elements that carry the same `data-on` text, as a list's rows drawn from one template do, share
  one parse of it, so 1,000 such rows no longer hold 1,000 copies; a text with a JSON object or
  array argument is still parsed for each element.

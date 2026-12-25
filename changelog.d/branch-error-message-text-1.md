- `Errors::add`, `add_form` and `refuse` take a catalog message with arguments as it is,
  `errors.add(f.copies, t.copies_from_to(1, 3))`, as the forms guide always wrote it: it no longer
  needs `.to_string()`.

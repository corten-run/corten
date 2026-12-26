- A line break inside a feed row's raw JSON (`Box<RawValue>`) no longer cuts the patch: it leaves out the
  line breaks between that JSON's tokens, so every subscriber gets the row whole.

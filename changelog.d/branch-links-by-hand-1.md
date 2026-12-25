- A `Route` or `Href` written by hand writes its URL plain and may leave `html` unread: Corten escapes it
  wherever a page holds it, so a `&` or a quote in it is written as `&amp;` or `&quot;`, as in any other
  attribute. A type that writes its URL escaped even with `html` false is now escaped again: write it plain.

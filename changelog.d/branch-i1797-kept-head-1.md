- An implicit `HEAD` for a kept public page, JSON, text or file skips its handler on a hit.
  It sends the negotiated `GET` length without the body and keeps its validator even for
  identity. A `GET` that asks for neither a coding nor a tag still gets no generated tag.
  ([#1797 A HEAD for a kept page runs the handler](https://github.com/corten-run/corten/issues/1797))

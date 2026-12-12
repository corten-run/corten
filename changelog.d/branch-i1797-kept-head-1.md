- An implicit `HEAD` for a kept public page no longer runs the page's handler on a hit.
  It sends the kept `GET`'s headers, including its validator when eligible, even for identity.
  ([#1797 A HEAD for a kept page runs the handler](https://github.com/corten-run/corten/issues/1797))

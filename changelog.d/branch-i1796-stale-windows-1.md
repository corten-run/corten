- A `Public` answer the app keeps is now given past its lifetime: at once within
  `stale_while_revalidate`, while its handler makes it again, and in place of a failure within
  `stale_if_error`. Answers with `shared` are never given stale
  ([#1796 stale-while-revalidate and stale-if-error are not served from the kept page](https://github.com/corten-run/corten/issues/1796)).

- The HTTP/1 comparison test now keeps an exact refusal cut distinct from a change in its
  complete Date value. [#2470 The fixed HTTP comparison still fails across a one-second Date change when one writer lacks the earlier date witness](https://github.com/corten-run/corten/issues/2470)

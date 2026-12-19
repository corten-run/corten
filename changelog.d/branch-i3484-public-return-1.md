- A `Public` page is drawn from the browser's cache on Back, forward and a return within its `max_age`, with no request; the guide says how to choose its lifetimes.
  [Back and forward](https://github.com/corten-run/corten/blob/main/docs/guide/requests-and-forms.md#request-modes),
  [#3484 Back and forward always wait on a full server read, so a public page left a moment ago cannot be shown at once and read again](https://github.com/corten-run/corten/issues/3484),
  [#3483 Expose bounded navigation-prefetch readiness and reuse to applications](https://github.com/corten-run/corten/issues/3483)

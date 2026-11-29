- NumberField's End and Page Up keep the last reachable step on a fine decimal grid instead of submitting its off-step maximum.
  On an ordinary grid End can also reach the last step below the maximum, and Page Up keeps a valid signed zero when it cannot advance.
  See [#2339 NumberField End and PageUp can miss the last submittable step below an unaligned maximum](https://github.com/corten-run/corten/issues/2339).

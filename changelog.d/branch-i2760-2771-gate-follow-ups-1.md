- The HTTP/1.1 differential gate checks stricter refusals, refused `CONNECT` requests and
  requests answered after hyper closed against the bytes each connection's own pipe took
  ([#2760 Judge the gate's refusals by the bytes the judged connection took](https://github.com/corten-run/corten/issues/2760),
  [#2771 Differential gate follow-ups from the default flip's seventh reviews: a last request's body limits, control assertions and wording](https://github.com/corten-run/corten/issues/2771)).

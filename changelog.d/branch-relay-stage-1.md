- A relay can pass on writes from other sites to a server that checks them itself:
  `any = relay, unchecked_origin`. Without that server's own check any site can write to it as the
  visitor, so read the warnings first. Adding the word can stop an app from starting: where two
  of its routes have paths in common once case is ignored, even if neither is the relay
  ([the guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)).

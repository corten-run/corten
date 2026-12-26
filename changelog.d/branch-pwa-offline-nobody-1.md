- The service worker asks for the offline page without cookies or HTTP credentials, and deletes the copy
  an earlier worker kept. Behind a login proxy that refuses such a request, it installs with no offline
  page. Do not draw on that page who holds a client certificate: Chromium offers one even here.

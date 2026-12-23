- A WebSocket route that says `without(allowed_origins)` no longer opens for a page of the sites its
  API's `allow_origin` names. The app's own pages, the sites `Policy::allow_origin` names and clients
  that are not browsers open it as before.

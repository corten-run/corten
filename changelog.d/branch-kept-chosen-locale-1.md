- A kept page has a copy for each locale a middleware chose with `Req::set_locale`, so a visitor gets it
  in the locale chosen for them, not the one chosen for whoever asked first.

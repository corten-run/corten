- An app that names its hosts reads a `Host` of `127.0.0.1` as one word, as it reads
  `localhost`, and any other IPv4 address a part at a time rather than through the standard
  library's parser, with every host given the verdict it had before.
  [#3508 Read an IPv4 Host a part at a time, and 127.0.0.1 as one word](https://github.com/corten-run/corten/pull/3508)

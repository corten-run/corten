- Under `Policy::hsts`, an unstaged route's plain answer on Corten's own connection writes its
  security lines from one block prepared at startup, cutting the cost the line added. Answers are
  unchanged byte for byte.
  [#3228 Unstaged answers with hsts cost about 335 more instructions since Strict-Transport-Security was added to them](https://github.com/corten-run/corten/issues/3228)

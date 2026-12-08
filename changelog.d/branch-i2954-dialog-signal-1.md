- **Breaking:** Change `dialog::modal(target)` to `dialog::modal(target, signal)`. The connect handler
  now names the element lifetime it already used to clean up; modal behavior is unchanged.
  ([#2954 corten_ui::dialog::modal(target) passes the element's signal through corten::script::__private, so its call hides what it holds and no app could write the same wrapper](https://github.com/corten-run/corten/issues/2954)).

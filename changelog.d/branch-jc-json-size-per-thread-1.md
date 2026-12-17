- `Json` answers and `json::to_vec` size their buffer from what the type wrote before on the same worker thread, kept up to its larger values, instead of one size every thread wrote after each answer.
  [#3428 Keep each JSON type's size per worker thread, not in one shared atomic](https://github.com/corten-run/corten/pull/3428)

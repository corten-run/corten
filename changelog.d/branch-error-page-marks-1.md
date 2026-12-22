- The error page for a failure that is one visitor's stays private: when the failure says `private`
  or `no-store`, or was one visitor's in another Corten app relayed inline, the page in its place is
  sent `private` too, with no CDN caching header, whatever it says of caching itself
  ([Error pages](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages)).

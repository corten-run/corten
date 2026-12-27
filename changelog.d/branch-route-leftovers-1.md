- **Breaking:** A route's handler named through `Self` (`get = Self::show`) is refused: name its type (`get = Shop::show`).
  Where a trait gave every type a handler of that name, such a route compiled and served another type's handler, so an app
  that has one stops compiling ([#3756 Refuse Self as a route's handler, and test four rules no test failed without](https://github.com/corten-run/corten/pull/3756)).

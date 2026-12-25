- The deploy guide's nginx cache key has the name the app is sent, `$scheme://$http_host$request_uri`. With
  the former `$host`, a cache of pages under several names could give one name's page to another's
  ([#3705 Show a site for each customer's domain, and five more things app builders could not find in the guides](https://github.com/corten-run/corten/pull/3705)).

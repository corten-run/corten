- The deploy guide's nginx cache key has the name the app is sent, `$scheme://$http_host$request_uri`. With
  the former `$host`, a cache of pages under several names could give one name's page to another's.

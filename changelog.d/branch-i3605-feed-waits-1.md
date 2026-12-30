- Sending an update on a live feed takes the server less processor time, most of all with many
  cores, because open streams no longer wait on each other to set a timer for each update. What
  clients receive is the same
  ([#3605 Drogon delivers live updates about 1 ms sooner and with 8% less CPU than Corten at 1,000 clients](https://github.com/corten-run/corten/issues/3605)).

- Corten's default TCP listeners now ask the OS to queue 1,024 connections instead of 511, so larger bursts can connect without waiting for a retry. OS caps and custom listeners still apply.
  [#3153 A 1,024-connection burst overflows the 511 listen backlog, so the last clients wait a second for a SYN retry](https://github.com/corten-run/corten/issues/3153)

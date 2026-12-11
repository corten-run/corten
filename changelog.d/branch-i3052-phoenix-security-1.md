- Take the [Phoenix 1.8.18 socket memory fix](https://github.com/phoenixframework/phoenix/security/advisories/GHSA-mp48-9ff3-7rrv)
  and [OTP 29.2](https://github.com/erlang/otp/releases/tag/OTP-29.2) in both Phoenix benchmark apps.
  Previously measured runs retain their original inputs.
  [#3052 Both Phoenix benchmark apps lock Phoenix 1.8.17 on OTP 29.1.3 while Phoenix 1.8.18 fixes unbounded socket message memory (EEF-CVE-2026-121807) and OTP 29.2 fixes nine CVEs](https://github.com/corten-run/corten/issues/3052)

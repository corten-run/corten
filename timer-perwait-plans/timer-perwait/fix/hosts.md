# When each plan was posted and when its host was created

Times are UTC on 2026-12-19. The plan's tag date is the annotated tag's; the description's times
are the pull request's creation and its edit history on GitHub; a host's creation time is the
`created_at` the cloud provider's API returned for the VM, as the run's launcher recorded it.

| Run | Declared | Host created | Host deleted |
| --- | --- | --- | --- |
| First (`plan.json`, K = 82) | Tag `evidence/timer-perwait-plans` dated 08:26:42; the pull request opened with the plan in its description at 08:27:41 | 08:28:22 | 11:05:23, after 2.62 hours |
| Retry (`retry.json`, K = 123) | The retry's line added to the description by the edit of 11:50:19 | 11:50:31 | 15:48:10, after 3.96 hours |

The launcher asked for each host only after it had posted the declaration, so the request for the
first host went out at 08:28:17 and for the second at 11:50:26. The hosts' names, ids and addresses
are not kept.
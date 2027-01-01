# <a id="choice-no-server-vdom"></a>**No virtual DOM on the server.**

[Back to the design index](../design.md#choices)

Frameworks that build a view tree per request and then
serialize it pay for it in throughput (Leptos in the
[server benchmark](../performance.md#on-the-server)). `html!` writes straight to the
response buffer.

Stands on: measured, of whole frameworks only (the server benchmark, median of three load passes:
300 pages a second take 4.2% of a core in Corten and 25% in Leptos, which differs from Corten in
more than its view tree); reasoned (a tree built and then serialized is work a direct write does
not do).

Revisit when: a view tree measured alone (callgrind on the item page) costs within noise of
direct writes, or a feature needs the tree on the server, such as computing patches by diffing
two renders.

Last checked: 2026-11-06, round r16, three load passes, on `eea6adb`.

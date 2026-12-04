import type { Config } from "@react-router/dev/config";

// This small, fixed route table does not need a document-wide discovery observer.
export default { appDirectory: "app", ssr: true, routeDiscovery: { mode: "initial" } } satisfies Config;

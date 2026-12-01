export function runOptions(args, now = new Date()) {
  if (Object.hasOwn(args, "resources") && args.resources !== "1") throw new Error("use resources=1 to enable resource observations");
  const observe = args.resources === "1";
  const prefix = observe ? "failover-resources" : "failover";
  return { observe, output: args.out ?? `${prefix}-${now.toISOString().slice(0, 10)}.json` };
}

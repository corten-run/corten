export default defineNuxtPlugin(({ ssrContext }) => {
  const { pathname, search } = useRequestURL();
  if (!ssrContext || pathname !== "/" || search !== "?marketplace-cleanup=1") return;

  // This explicit document navigation must not start another client runtime.
  ssrContext.head.hooks?.hook("tags:resolve", (ctx) => {
    ctx.tags = ctx.tags.filter(({ tag, props }) => tag !== "script"
      && !(tag === "link" && (props.rel === "modulepreload" || props.rel === "prefetch"
        || props.rel === "preload" && ["script", "fetch"].includes(String(props.as)))));
  });
});

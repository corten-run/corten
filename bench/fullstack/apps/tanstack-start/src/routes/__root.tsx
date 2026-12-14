/// <reference types="vite/client" />
import { HeadContent, Outlet, Scripts, createRootRoute, useRouterState } from "@tanstack/react-router";
import { useEffect, type ReactNode } from "react";
import { cleanupHomeSearch } from "../cleanup-home";
import components from "../components.css?url";
import styles from "../style.css?url";

export const Route = createRootRoute({
  head: () => ({
    meta: [{ charSet: "utf-8" }, { name: "viewport", content: "width=device-width, initial-scale=1" }, { title: "Card Market" }],
    links: [{ rel: "stylesheet", href: styles }, { rel: "stylesheet", href: components }],
  }),
  shellComponent: Document,
  component: Root,
});

function Document({ children }: { children: ReactNode }) {
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const marketplaceLocale = pathname.match(/^\/marketplace\/(en-US|fr-FR|de-DE)\//)?.[1];
  return (
    <html lang={marketplaceLocale ?? "en"}>
      <head>
        <HeadContent />
      </head>
      <body>
        <header className="site-header__bar">
          <a href={marketplaceLocale ? `/${cleanupHomeSearch}` : "/"}>Card Market</a>
        </header>
        <main>{children}</main>
        <Scripts />
      </body>
    </html>
  );
}

function Root() {
  // Effects run after hydration commits; the browser benchmark reads this mark.
  useEffect(() => {
    (window as unknown as { __hydratedAt?: number }).__hydratedAt = performance.now();
  }, []);
  return <Outlet />;
}

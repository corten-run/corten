import type { AppProps } from "next/app";
import "../app/style.css";
import "../app/components.css";

export default function MarketplaceApp({ Component, pageProps, router }: AppProps) {
  const home = router.pathname.startsWith("/marketplace/") ? "/?marketplace-cleanup=1" : "/";
  return <><header className="site-header__bar"><a href={home}>Card Market</a></header>
    <main><Component {...pageProps} /></main></>;
}

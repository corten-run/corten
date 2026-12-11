import Head from "next/head";

export const config = { runtime: "nodejs", unstable_runtimeJS: false, unstable_JsPreload: false };

// A real HTML landing for the Marketplace cleanup journey. The Browser
// deployment's Home normally lists the first 50 numeric items by link.
const items = Array.from({ length: 50 }, (_, i) => i + 1);

export default function MarketplaceCleanupHome() {
  return <>
    <Head><title>Popular items | Card Market</title></Head>
    <h1>Popular items</h1>
    <ul className="item-list__list item-list__ids">
      {items.map((id) => <li key={id}><a href={`/items/item_${id}`}>{`Item ${id}`}</a></li>)}
    </ul>
  </>;
}

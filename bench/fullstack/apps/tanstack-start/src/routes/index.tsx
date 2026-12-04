import { Link, createFileRoute } from "@tanstack/react-router";
import { cleanupHomeSearch } from "../cleanup-home";
import { getShelf, type Card } from "../item-api";
import components from "../components.css?url";
import styles from "../style.css?url";

const numbers = Array.from({ length: 50 }, (_, index) => index + 1);

// Corten's home page: cards with items in memory, links by id from the item API.
export const Route = createFileRoute("/")({
  server: { handlers: {
    GET: async ({ request, next }) => {
      if (new URL(request.url).search !== cleanupHomeSearch) return next();
      // Start adds inline scroll and stream scripts even without <Scripts />.
      const { renderToStaticMarkup } = await import("react-dom/server");
      const cards = await getShelf();
      const html = renderToStaticMarkup(
        <html lang="en">
          <head>
            <meta charSet="utf-8" />
            <meta name="viewport" content="width=device-width, initial-scale=1" />
            <title>Popular items | Card Market</title>
            <link rel="stylesheet" href={styles} />
            <link rel="stylesheet" href={components} />
          </head>
          <body>
            <header className="site-header__bar"><a href="/">Card Market</a></header>
            <main><Shelf cards={cards} nativeLinks /></main>
          </body>
        </html>,
      );
      return new Response(`<!doctype html>${html}`, { headers: { "Content-Type": "text/html; charset=utf-8" } });
    },
  } },
  loader: () => getShelf(),
  head: () => ({ meta: [{ title: "Popular items | Card Market" }] }),
  component: Home,
});

function Home() {
  return <Shelf cards={Route.useLoaderData()} />;
}

function Shelf({ cards, nativeLinks = false }: { cards: Card[]; nativeLinks?: boolean }) {
  return (
    <>
      <h1>Popular items</h1>
      {cards.length > 0 ? (
        <ul className="item-list__list">
          {cards.map((card) => {
            const content = <>
              <strong>{card.title}</strong>
              {card.subtitle ? <span className="item-card__set">{card.subtitle}</span> : null}
              <span className="item-card__from">{card.from}</span>
            </>;
            return (
              <li key={card.id}>
                {nativeLinks ? <a className="item-card__card" href={`/items/${encodeURIComponent(card.id)}`}>{content}</a>
                  : <Link className="item-card__card" to="/items/$id" params={{ id: card.id }}>{content}</Link>}
              </li>
            );
          })}
        </ul>
      ) : (
        <ul className="item-list__list item-list__ids">
          {numbers.map((n) => (
            <li key={n}>
              {nativeLinks ? <a href={`/items/item_${n}`}>{`Item ${n}`}</a>
                : <Link to="/items/$id" params={{ id: `item_${n}` }}>{`Item ${n}`}</Link>}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

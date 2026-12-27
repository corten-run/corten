# The UI kit

[Back to the guides](../../README.md#documentation)

`corten-ui` is headless: it gives the browser's missing widgets their behavior and leaves their
look to the app. The kit is that look, ready-made: theme tokens and styled components that
`corten ui` copies into the app as source, so the app owns them, edits them like its own code, and
the framework keeps no styled API to version. The components are ordinary `#[component(css)]`s
and the tokens an ordinary `tokens!` file, so nothing here is a second way to write a view.

```sh
corten ui init            # the theme tokens and src/ui.rs
corten ui add button card # src/ui/button.rs, button.css, card.rs, card.css
corten ui list            # every component the kit has
corten ui diff            # how the copies differ from this command's kit
```

Each command works out every change first and writes them all or none: each file is written
beside its place first (`.<name>.corten-ui`, refused if the app has a file by that name), and
only when all are written does each take its place; when one cannot, those placed before it are
put back, so running it again starts over (a file that cannot be put back is named). It adds
`corten-ui` from where `corten` comes only when `corten`'s line in `Cargo.toml` says so on
that line, or takes it from the workspace (then editing the workspace's `Cargo.toml` too when its
`corten` line says so); otherwise it says to add it by hand, naming the manifest. When it edits a
manifest, it then updates `Cargo.lock` (`cargo update --workspace`, which moves no version the
lock already has), so `corten check`, which refuses a stale lock, passes after it. That update runs after the files and manifests are written, so
putting back on failure covers only the writing: when Cargo cannot resolve (offline, a registry
it cannot reach), the files and manifest edits stay and the command says so; fix what Cargo names
and run `cargo build` or `corten dev` to update the lock, rather than the command again, which
would refuse the files it wrote.

| Command | Writes |
|---|---|
| `corten ui init` | `tokens/ui.tokens.json` (light), `tokens/ui-dark.tokens.json` and `tokens/ui.resolver.json` (the theme modifier, following the system when the page chose no theme), `src/ui.rs` (the tokens and the `COMPONENTS` list), the page's colors at the end of `static/style.css` (unless it sets `color-scheme` already, when it says what to add); `pub mod ui;` among the crate root's `mod` lines (`src/lib.rs`, else `src/main.rs`) and `.components(ui::COMPONENTS)` on the crate's one `App::new(..)` line, in whichever file builds the `App` (`crate::ui::COMPONENTS` from another module), each Rust file laid out as the app's code (rustfmt with its `rustfmt.toml`, then `corten fmt`'s markup layout) unless the app had not laid out the file it edits, which keeps its layout; a file rustfmt cannot lay out is written as it is and named in one line. An app with colors of its own (a `tokens!` theme with a color token) keeps them: `init` writes only `src/ui.rs`, without the kit's tokens, and names the tokens the components read that the theme lacks ([below](#an-apps-own-theme)); `corten ui init --kit-theme` writes the kit's theme beside it instead. A binary that builds its `App` beside a `src/lib.rs` is told to add the line by hand. It refuses to run twice, and says what to do by hand when it cannot place a line |
| `corten ui add <name>..`, `--all` | each component's files in `src/ui/`, a Rust file laid out as the app's code (rustfmt with the app's `rustfmt.toml`, then `corten fmt`'s markup layout, written as the kit ships it when rustfmt cannot lay it out, and named in one line), so `corten check` passes straight after it, `pub mod <name>;` and the component in `src/ui.rs`'s `COMPONENTS`, laid out as the app's code too (the module in name order, before the next one's attributes and comments, with the attributes every module there has when it has two or more, such as `#[rustfmt::skip]`, never a `#[path]`; a `src/ui.rs` whose next module has an attribute over several lines is not laid out, and the command names each `pub mod` and entry to add by hand), as is a file with the `App` it edits, unless the app had not laid out the file, which then keeps its layout; for a component that styles a corten-ui widget, `corten-ui` in `Cargo.toml` from where `corten` comes (its line keyed `corten`, or `corten-run` as `cargo add corten-run` writes it; next to a local `corten`, the same Git repository and revision, else this command's release; for a workspace member whose `corten` is `corten.workspace = true` or `{ workspace = true }`, `corten-ui` from the workspace in the same form, and in the workspace's `[workspace.dependencies]` beside its `corten` when it has none) and `.components(corten_ui::COMPONENTS)` on the `App`, unless a file of the crate lists it already. A file that exists is refused, before anything is written, unless `--force` (which replaces it) or `--merge` (which takes the kit's changes since the copy and keeps the app's edits, marking a line both changed between `<<<<<<< this copy` and `>>>>>>> the kit`, and then failing, as git does, until the app resolves them; it refuses a copy without the stamp or from a kit newer than the command, and needs rustfmt to lay out a Rust file as the app does); so is a component the app has by the same name with a stylesheet of its own (a `Field` in `src/layout.rs`), naming the file, since the two would style one class prefix and the program would not link |
| `corten ui diff [name]..` | nothing: for each copied file (of the components named, or all of `src/ui/`), whether the app edited it and whether the kit changed it since the copy, each as its own unified diff from the kit's text the copy was made from: the app's edits, then the kit's changes. A copy `corten fmt` laid out with the app's `rustfmt.toml` is not edited; telling so runs rustfmt, so without it such a copy reads as edited. A file the kit changed and the app did not is the kit's to replace (`corten ui add --force`); one both changed takes `corten ui add --merge` |

Each file starts with the version of the command that copied it and a hash of the kit's text it was
copied from (`// corten ui 0.1.0: button 71f206bc167066a1`). The hash names the kit's text the copy was made
from: the command carries that text for every hash a kit file has had, so `corten ui diff` and
`corten ui add --merge` have the copy's base whichever kit it came from. A file without the line, or
with a hash from a kit newer than the command, is compared with the kit whole. The files are
embedded in the `corten` binary, so adding one needs no network, and a component is the one the
command's version ships.

## Theme

The token names are shadcn/ui's, so a theme made for it maps one variable to one token:
`--background`, `--foreground`, `--card`, `--popover`, `--primary`, `--secondary`, `--muted`,
`--accent`, `--destructive` (each with a `-foreground` for the text on it), `--border`,
`--input`, `--ring` and `--radius`, and three tones for status that shadcn/ui leaves to the app,
`--info`, `--success` and `--warning` (each with a `-foreground`), which `Badge`, `Alert` and
`Button` use. They are tokens at the top of the file, so each is a custom property with no Rust enum, and
none has a scale's name (`--color-accent`, `--radius-sm`), so the kit's theme and an app's can
be on one page without one replacing the other's values; only a token of the app's whose property has
one of these names would be the same property: `card` at the top of a file, a `card` group's
`$root`, or `muted.foreground` (`--muted-foreground`). Status tones have no `-soft` token: an
alert's tinted background is the tone mixed into `--card` in its stylesheet (`color-mix`), as
`destructive`'s is, so a theme sets one color per tone. To bring a theme over, write each of its
colors into `ui.tokens.json` (`:root`'s) and `ui-dark.tokens.json` (`.dark`'s) as the [styles
guide](styles.md#design-tokens) writes colors (sRGB with its hex, or `oklch`); the startup check
fails, naming the file and property, if a component reads one the theme lacks. The kit's own
look is warm grays with a weathering-steel orange as `--primary` and `--ring`. Its text meets
WCAG AA contrast in both themes, which a test of `corten ui` checks: each `-foreground` on its
color, each tone on a card (an alert's text), the page's text and the muted text on the page and
on a card and the chosen tab's text on the page 4.5:1, and `--input` (a field's border) and
`--primary` (a chosen radio's dot) 3:1 on the page and on a card.
`--tab-selected-color`, the text of the chosen tab or segmented choice (a `TabGroup` tab, a
`ChoiceGroup` option in a `Segmented`, a `SegmentedLinks` link, a `SegmentedRadio`), is a
reference rather than a value, `"{foreground}"` in both themes, so it follows the theme's text. A
design system whose chosen tab is in its brand color points it there, in each theme the app has
(`"tab-selected-color": { "$type": "color", "$value": "{primary}" }`); the raised choice's
surface stays `--background`, and under forced colors the chosen one is outlined as before.

A bordered control (an `Outline` `Button`, every field, a menu button, an unchecked checkbox or
radio, the current page in `Pagination`, a step's number) has no fill of its own, so it stands on
the page, a card or a dialog in that surface's color. Its text is `--foreground`, its border
`--input` (a step's, `--border`) and a chosen radio's dot `--primary`, so a theme keeps them
readable on `--card` too, and a surface of the app's that turns the page's colors around (a dark
card on a light page) sets them on itself. Over a picture,
give the control a class of the app's with a `background`. The parts drawn as raised, a chosen tab
and the thumb of a slider or switch, keep `--background`.

Sizes are tokens too, so a theme changes them in one place and the copied files stay the kit's:
`--control-height` (a button, field, select, menu button or page link of the default size, and the
label of a checkbox, radio or switch; 2.25rem),
`--control-height-sm` and `--control-height-lg` (2rem and 2.5rem: a small button and a tab, a
large button), `--control-padding` (the inline padding of a field, a small button and a tab;
.75rem), `--control-font-size` (the text of a field, select, combobox, textarea, tab, page link, menu
button and a default or large button, not a small one's, which stays .8125rem; .875rem),
`--control-width-sm`, `--control-width-md` and `--control-width-lg` (`ControlWidth`'s widths; 8, 16
and 24rem), `--card-padding` (a card's
padding and the gap between its parts; 1.5rem; a `CardSize::Sm` card's padding and gap two thirds
of it, its content's gap half), `--card-heading-font-size` (a card's heading; 1rem),
`--choice-list-gap` and `--choice-list-legend-gap` (the space between a `Checkboxes` or `RadioGroup`'s
choices and under its legend, in both groups at once; .25rem and .75rem; not a `Segmented` control's
choices or its `SegmentedRadios` legend, which keep their own), `--status-dot-size` (the width and
height of a `StatusDot` and a `LiveDot`, both at once; .5rem), `--tab-font-weight` (the weight
of every tab and segmented choice, chosen or not; 500),
a `Stats` figure's type (below) and `--toasts-inset-bottom` (how far `Toasts` sits above the bottom of the window; 1rem, plus the
home indicator's inset on a page whose viewport meta has `viewport-fit=cover`). A layout with a
fixed bar along the bottom (a phone's tab bar) sets it on `body` where the bar shows, so a toast
does not cover the bar: `@media (width < 48rem) { body { --toasts-inset-bottom: calc(1rem + 5.25rem); } }`
in the app's `static/style.css` (a component's scoped stylesheet does not take a `body` rule). Not on `:root`: the theme declares the token there, after the app's
stylesheet, so the same selector there loses. The value depends on the layout, not the theme, but
it is a token as every size the kit reads is, so the theme says what the kit expects.
A 44 px touch target for buttons, fields, selects, menu buttons, page links, tabs and the labels of
checkboxes, radios and switches is
`control-height`, `control-height-sm` and `control-height-lg` at 2.75rem (`"control-height": { "$type": "dimension",
"$value": { "value": 2.75, "unit": "rem" } }`). The tokens do not reach a menu item, a combobox
option, a slider, a meter's bar or a Stats figure's padding (its
own, not `--card-padding`), which keep their own sizes, nor the labels and items whose text
stays .875rem; a compact density is a modifier context of the app's that
sets the tokens lower. A size, weight or tracking is the same in both themes, so
`ui-dark.tokens.json` has none.

A `Stats` figure's type is the theme's too: `--stat-label-font-size` and `--stat-label-font-weight`
(.875rem, 500), `--stat-value-font-size` and `--stat-value-font-weight` (1.5rem, 600),
`--stat-value-font-size-narrow` (the value on a narrow screen, 1.25rem), and `--stat-label-tracking`
and `--stat-value-tracking` (0 and -0.01), `number` tokens in ems, since a DTCG dimension is px or
rem and tracking follows the text's size: `"stat-label-tracking": { "$type": "number", "$value": 0.05 }`.
A design system whose letter spacing is a DTCG dimension (a `typography` token's `letterSpacing`)
writes the number again rather than referring to it, as the types differ. Two are not in the kit's
theme, because no token's value says "the page's": the value's face, which is the page's until the
app declares `--stat-value-font-family` (a `fontFamily` token,
`"stat-value-font-family": { "$type": "fontFamily", "$value": "{font.display}" }`), and the label's
case, which is as written until the app declares `--stat-label-text-transform`, which DTCG has no
type for, so it goes with the fonts in `static/style.css`
(`:root { --stat-label-text-transform: uppercase; }`). The stylesheet reads each with a fallback,
so the startup check does not ask for them, and a name spelled wrong changes nothing. A page's
rule for `dt` or `dd` no longer gives the label its case or letter spacing, or the value its
face, since the kit sets those; one for the label's face still reaches it. A card's heading sets no face, so the app's own heading rule (`h2 { font-family: .. }`)
draws it.

An app set up by an older kit has a theme without the newer tokens: `corten ui add` names each
one a component it copies reads and the app declares nowhere (not in its theme or a stylesheet
under `static/`), and the app does not start until each is declared. A size comes with the kit's
line to add, at the kit's value; a copy the app edited to another value keeps it by taking the
kit's `var()` line when merging and declaring the token at its own value instead. A color the
kit's theme lacks comes with the kit's light and dark lines; one an app's own theme lacks, by
name, to give as a reference to one of the app's colors so it follows its dark theme too.
A theme keeps its own values when the kit later changes a default: no command reports it.
Upcoming changes to defaults are in the [pending changelog entries](../../changelog.d/).
Start at [CHANGELOG.md](../../CHANGELOG.md) for published changes, including links to archived releases.

A focused field's ring is a box shadow, which forced colors (Windows High Contrast) does not
paint, so each text control and menu item also has a transparent outline that forced colors
paints in the system's color: a field shows its focus in either, and so does a combobox's
highlighted option, which keeps the focus in the field.

Forced colors also paints every background as the page's, so a control whose state is a fill
would look the same either way. Under it a checked `Checkbox` and a `Switch` that is on are drawn
in the system's selection colors (a switch's thumb in the text color when off), a chosen `Radio`'s
dot in the selection color, and a disabled one in the system's gray (a mark on it in the page's
color). The current page in `Pagination` is underlined, which its focus ring leaves in place. A
`Slider`'s track is gray and its thumb in the button text color (gray when disabled); Firefox also
draws the part chosen in the selection color, which Chromium has no part for.

### An app's own theme

An app whose `tokens!` theme has colors when it runs `corten ui init` keeps it, and the components
read their tokens from it: `init` reads the theme's files and writes `src/ui.rs` with no tokens of
the kit, and names the tokens the components read that the theme lacks. (A theme with no colors, a
spacing scale alone, gets the kit's theme beside it, as an app with none does. With several
`tokens!` themes, the first with colors that `init` finds is the one it reads.) Declare each at the top of the app's token file, most as a reference to a token
the app has, so it follows the app's other themes (dark, a density) with nothing more:

```json
{
  "color": { "$type": "color", "surface": { "$value": { "colorSpace": "srgb", "components": [1, 1, 1], "hex": "#ffffff" } } },
  "card": { "$type": "color", "$value": "{color.surface}" }
}
```

The app does not start while a component reads a token no stylesheet declares, and the error names
the stylesheet and the token, so a missing one is found at the first run.

When a token the components read has the name of one of the theme's groups (a `radius` group for
`--radius-sm`), `init` says so: the group's `$root` is the group's own property, so
`"radius": { "$root": { "$value": "{radius.md}" }, "sm": .. }` declares `--radius` and keeps
`--radius-sm`. The same goes for a theme that writes the kit's sizes as a group (`"card": {
"padding": .. }`) beside the kit's set, whose `card` is a color: a token and a group of one name
do not compile, so the color goes in the group as its `$root` (with its own `$type`, since a
group's `$type` would make every size in it a color). A theme `init` cannot read (a file its resolver names
is missing) is reported, and nothing is written; `--kit-theme` takes the kit's theme instead,
beside the app's.

The components that lay themselves out for a phone (`NavBar`, `Stats`, `Steps`, `Table`) do so
below the theme's `wide` breakpoint (`@media not (--wide)`, [Breakpoints](styles.md#breakpoints)),
40rem in the kit's theme (`"wide": { "value": 40, "unit": "rem" }`).
An app's own theme makes `wide` on its root group, as a width or as the name of one of its own
breakpoints, so the copied files stay as the kit wrote them: a theme with Tailwind's names (`sm`
40rem, `md` 48rem) whose layout leaves a phone's at `md` writes
`"$extensions": { "run.corten": { "breakpoints": { "sm": .., "md": .., "wide": "{md}" } } }`.
One at a width the theme already makes names that one (`"wide": "{sm}"` for a theme an earlier `init`
wrote), since two breakpoints never share a width. `init` and `corten ui add` say when it is
missing, with the line to write, and the app does not start without it.
An app that takes the kit's theme beside its own (`--kit-theme`, or a theme with no colors) and
makes `wide` at another width does not start once one of these components is added, until one
width remains; `init` says so. The kit's theme makes no other breakpoint, so the app's own (`sm`,
`md`) are its own. A theme that already makes `wide` for another purpose (a desktop width) moves
the kit's phone layouts to it: give that one another name, or point `wide` at the right width.

A utility over the kit's tokens, a text color for each tone (`fg_success()`), lists them as its
values, which gives it a Rust enum as a group does:

```json
"$extensions": {
  "run.corten": {
    "utilities": {
      "fg": { "property": "color", "values": { "muted": "var(--muted-foreground)", "success": "var(--success)", "warning": "var(--warning)" } }
    }
  }
}
```

on the token file's root, as the [styles guide](styles.md#design-tokens) places utilities.

## Components

A component that only styles an element is a look ([styles guide](styles.md#looks)): its classes go
on the element the app writes, `<button class={Button { .. }}>`, so `html!` checks the element's
attributes as it checks any (`type`, `disabled`, `href={url::Home}`, `name={f.email}`,
`on:click`, `commandfor`), the element can be the one the page needs (a card as a `<section>`,
an `<li>` or a patch target, a badge with a `title`), and the page has no element of the kit's
around it, so a script's `parentElement` and a `:first-child` rule see the page as written. A
component that draws structure (a field's label and hint, a checkbox's label) or semantics (an
alert's role) renders its elements. A corten-ui widget whose button is its own takes the look as
its `class` (`<CopyButton .. class={Button { .. }} />`).

The kit's hover looks apply only where the device can hover, so a tap on a touch screen does not
leave a control looking hovered. If an app overrides a kit hover look, put that rule in the same
`@media (hover: hover)` query.

A custom theme that copies Card must define `--muted` even if every card uses
`CardSurface::Raised`: startup checks the whole stylesheet, not just the variants on a page.

```rust,ignore
use crate::ui::{button::*, card::*, field::*, input::*};

<section class={Card { size: CardSize::Md, surface: CardSurface::Raised }}>
    <header class={CardHeader {}}><h2>"Sign in"</h2><p>"Use the email you registered with."</p></header>
    <div class={CardContent {}}>
        <Field id={e.id(f.email)} label="Email" hint="" error={e.message(f.email)}>
            <input class={Input {}} type="email" required {..e.control(f.email)}>
        </Field>
    </div>
    <footer class={CardFooter {}}>
        <button class={Button { variant: ButtonVariant::Primary, size: ButtonSize::Md }}>"Sign in"</button>
        <a class={Button { variant: ButtonVariant::Link, size: ButtonSize::Md }} href={url::Reset}>"Forgot it?"</a>
    </footer>
</section>
```

A look's name is a plain noun (`Progress`, `Table`, `Stats`), which an app's domain may have too
(a job's `struct Progress`). The two meet only in a file that uses both. Imported by name, the
compiler refuses the second (E0252); with the kit's glob import (`progress::*`), the app's name
wins without a word and the error is on the app's type (`struct batches::Progress has no field
named size`, E0560; E0659 first if both are globs). That file imports the kit's under another name, or writes its module's path,
and the classes stay the kit's (`progress__progress`), since they follow the component, not the
name:

```rust,ignore
use crate::batches::Progress;
use crate::ui::progress::{Progress as KitProgress, ProgressSize, ProgressTone};

<progress class={KitProgress { size: ProgressSize::Md, tone: ProgressTone::Primary }} max={steps} value={done}></progress>
// or, with no import: class={crate::ui::progress::Progress { size: ProgressSize::Md, tone: ProgressTone::Primary }}
```

`corten ui add` names each type the app declares with the name of a component or prop type it
adds, as a note (a name imported from another crate is not seen); nothing is refused, since the
two do not meet until a file uses both.

Each component's keyframes start with its own name (`dialog-in`), as an `@page` name does, since
they are the whole page's.

| Component | Renders | Variants |
|---|---|---|
| `Button` | a look: the classes of the app's `<button>` or `<a>` (`class={Button { variant, size }}`), the same size either way. A label wider than the room wraps, centered, and the button grows taller, so a long action label does not push a narrow page sideways (WCAG reflow); a one-line label keeps its size's height (`--control-height` and its `-sm` and `-lg`), and an `Icon` button stays square. While it is `aria-busy="true"` (the runtime marks the button that sent a form, one outside it by `form=` too, and the link that started a navigation, until the answer is drawn) it draws a ring after its label in the text's color, turning unless the user asks for less motion, with a `progress` cursor; the ring and its gap widen the button while it is busy, so a button in a row whose neighbors must not move takes a `min-width` of the app's, and in an `Icon` button the ring takes the icon's `<svg>` place (its name, an `aria-label` or `VisuallyHidden` text, stays). A word is never broken to fit a row: a button is as narrow as its longest word, so a row or a table that shrinks to its content (a `Table`, a `CardFooter`, a flex row that does not wrap) puts a label's words on lines of their own before it scrolls, and a button that must stay on one line there takes a class of the app's with `white-space: nowrap`. A label that is one long token (a URL, an ID) is broken only by Firefox: Chromium and WebKit keep it whole, so the button grows past its box, or the label runs past the button where its width is set (in a `Stack`); a button whose label may be one, a class of the app's with `overflow-wrap: anywhere` breaks in every engine | `ButtonVariant`: `Primary`, `Secondary`, `Outline`, `Ghost`, `Info`, `Success`, `Warning`, `Destructive` (filled with the tone; each text meets WCAG AA in both themes), `Link`; `ButtonSize`: `Sm`, `Md`, `Lg`, `Icon` |
| `Icon` | an `<svg>` of one of Lucide's icons (ISC; the set's license is in the copied file) at the text's size (1em) and in its color, its lines drawn by `icon.css`, so it follows the theme, a hover and a disabled button: `<Icon glyph={icon::TRASH} />`. Each glyph is a constant, so a name the set lacks does not compile, and the page fetches nothing. The app adds one in a module of its own, so the copied `icon.rs` stays as the kit wrote it and takes the kit's updates without `--merge`: it copies the elements inside a Lucide `<svg>` into a constant, `pub const PACKAGE: Glyph = Glyph::new(r#"<path d=".."/>"#);`. A glyph whose fill says something (a rated star, a saved heart) is made with `Glyph::filled`, which fills it in the text's color too wherever it is drawn; whether a glyph fills is part of the glyph, not of the place that draws it, so the empty star is never drawn filled. A `Glyph` takes only a `&'static str`, as it is placed in the page as written, so text a request brought does not compile (only text the app keeps for the life of the process, leaked or in a static, would, as it would through `raw` itself). `Glyph::new(svg)` makes a glyph in lines, `Glyph::filled(svg)` a filled one. It is `aria-hidden`: the control carries the name (its text, an `aria-label` on the app's `<button>` or `<a>`, `VisuallyHidden` text where the kit draws the element), and an icon that says something on its own has text beside it. In a `ButtonSize::Icon` button it is centered; beside text, the button's gap spaces it and it sits on the text's middle. A segmented choice and a tab space it the same way: in a `SegmentedLinks` link it goes before the text, in a `SegmentedRadio` after the input (the label is text), and in a `ChoiceGroup` option or a `TabGroup` tab in a label that is a view (`label: &html! { <Icon glyph={icon::LIST} />"Listings" } as &dyn Render`). The kit's own marks (a menu's and an accordion's chevron, `Pagination`'s arrows, `Steps`' check and cross) stay drawn by their stylesheets, so a piece needs no other piece and a page writes no markup for them | |
| `Badge` | a look: the classes of the app's label element (`<span class={Badge { tone, emphasis }} title={..}>`); each tone and emphasis meets WCAG AA in both themes, which the kit's test checks. A badge is never wider than its box: a label that fits the room it is given stays on one line, and one wider wraps, between words, and inside a word only when one is wider than the room (a key, a hash, an ID, a URL), so a long value does not push a phone's page sideways. A badge is a block of its text (`inline-block`), and a dot or an icon in it (a `StatusDot`, an `Icon`) goes before its words, a quarter rem before them (an icon after the words, or a badge of a mark alone, takes a class of the app's on the badge for its margin, since `Icon` and `StatusDot` take no class: `.trailing > svg { margin-inline: .25rem 0 }`, `.alone > * { margin: 0 }`). Like a `Button`, a badge in a table that shrinks its columns before it scrolls can put its words on lines of their own; one that must stay on one line takes a class of the app's with `white-space: nowrap; max-width: none` (it grows past its box, so the row or table scrolls), and one that cuts a long value short takes `white-space: nowrap; overflow: hidden; text-overflow: ellipsis` with the whole value in its `title`, in a box with a width of its own (a `Scroll` table's cell grows instead, and the table scrolls) (a touch screen shows no title, so wrapping is the default). In a row that does not wrap, a badge holding a value with no break in it is as wide as the row and pushes what is beside it out, so put badges in a `Cluster` | `BadgeTone`: `Neutral`, `Primary`, `Info`, `Success`, `Warning`, `Destructive`; `BadgeEmphasis`: `Solid`, `Soft`, `Outline` |
| `Card`, `CardHeader`, `CardAction`, `CardContent`, `CardFooter`, `CardPanel` | looks: a surface and its parts, on the app's elements (`<section class={Card { size: CardSize::Md, surface: CardSurface::Raised }}>`, `<header class={CardHeader {}}>`); the heading and description in the header are the app's (`<h2>` or `<h3>`, as the page's outline needs, then `<p>`), and controls after the heading in a `CardAction` (`<div class={CardAction {}}>`) sit at the end of its row, wrapping under it when there is no room. A card around one block of content with no header or footer is one element, `<section class={CardPanel { size: CardSize::Md, surface: CardSurface::Raised }}>`: the surface and its padding on every side, with no layout, so the element's own class (a row of filters) or a `Stack` lays it out (a grid of the app's there gives its columns `minmax(0, 1fr)`, as `CardContent`'s one column is, so wide content other than a kit `Table`, an app's own table or a `<pre>`, scrolls rather than widening the card); `CardSize::Sm` on either (`class={Card { size: CardSize::Sm, surface: CardSurface::Raised }}`) is a denser card on a page that has roomy ones too (a theme sets every card's with `--card-padding`, and a dense one's follows it). Since a card's content column is no wider than the card, in a row that does not wrap a card can be narrower than its content, so let such a row wrap (`Cluster`) or give the card a `min-width` | `CardSize`: `Md` (the theme's `--card-padding`), `Sm` (two thirds of it); `CardSurface`: `Raised` (the original look), `Outline` (border only), `Muted` (tinted, no border or shadow) |
| `Alert` | a box whose role follows its variant, so a screen reader interrupts only for what needs the user now: `role="alert"` for `Warning` and `Destructive` (read at once when a patch brings it in), `role="status"` for `Success` (read politely; one brought in with its text is not read by every screen reader, so the result of an action is a toast, corten-ui's `Toaster`), none for `Neutral` and `Info` (read in the page's order). Its heading and text are yours: a `<h2>` to `<h6>` or `<strong>`, then a `<p>`, or an `<ol>` or `<ul>` for reasons or steps, which the alert spaces and colors as a paragraph. Its emphasis is separate, as a badge's is: a tint of the tone behind text in it, the tone's text on the card, or filled; each meets WCAG AA in both themes. An app whose alerts all have one emphasis gives it once, in a component of its own that renders `Alert`. A form's own message is `FormAlert { errors, emphasis }`, the destructive alert around `errors.form()` and nothing without one, never `errors.form_message()` (an alert of its own) inside an `Alert`. A dialog's text for a submit that got no answer (corten-ui's `dialog::failed`) is `FailedAlert { said, emphasis }` around that text: a live region with no look that stays rendered (out of the flow while its alert is hidden, so it adds no row or gap to a dialog's grid), and in it the destructive alert as `said`, hidden until the script shows it, so no empty box shows before a failure and no alert is inside another. A live region inside one that has a role (`form_message()`, or corten-ui's `CopyButton`, whose text is a polite region) is two, which a screen reader may read twice; `corten dev` names it in the console. A control with live text of its own (a secret shown once with its copy button) goes in an `Info` or `Neutral` alert, which has no role | `AlertVariant`: `Neutral`, `Info`, `Success`, `Warning`, `Destructive`; `AlertEmphasis`: `Soft`, `Outline` (the tone's text on the card inside its border), `Solid` |
| `Field` | a `<label for={id}>` naming the control: for a form field `e.id(f.email)` (`e` from `errors.within(FormId)`, or `Within::none(FormId)` for a form whose fields never have a message), which `{..e.control(f.email)}` writes on the control with its `name` and ARIA; otherwise a `#[derive(Id)]` type (a corten-ui widget takes `QtyId::NAME`). Then the control (a kit control or a corten-ui widget, its parts in one row), the hint (its id `HintId(&id)`, which `e.control(..).hint()` names in the control's description; give it always, as an empty hint describes nothing, or a corten-ui widget's `attrs` names it; a hint with text its control does not name is an error in a debug build), then the server's message for the field (`error={e.message(f.email)}`), drawn destructive; `""` draws none | |
| `Input`, `Textarea`, `Select`, `Slider` | looks: the classes of the app's `<input>`, `<textarea>`, `<select>` or `<input type="range">` (`class={Input {}}`), with the destructive border once the user has edited an invalid value (`:user-invalid`) or the server marked it (`aria-invalid`, which `e.aria(field)` writes); `Select` styles its arrow and the open list where the browser has `appearance: base-select`, and there a choice wider than the control stays inside it: a browser that wraps it (Chromium) makes the control taller, and one that does not (Safari) cuts it short. In a `Field` each control fills the field's row (a corten-ui `ComboBox` too), and a field is never wider than its column: in a column narrower than its control, an input, select, textarea or `ComboBox` (its select too, before its script runs) shrinks with it, while a `Stepper` keeps its width and full-size buttons (in a box sized to its smallest content, a table squeezed below its content, give the column a width); outside one an `Input` or `Select` has the browser's natural width (a select its widest option's), so a search box sits beside its button, while a `Textarea` fills its container | |
| `InputGroup`, `Adornment` | a text `<input>` with something inside its border: `InputGroup` is the look of a `<span>` around the input, which draws the box, its ring while the input has focus and its invalid and disabled states, and the input inside keeps its `Input` look without its own border; `<Adornment>"$"</Adornment>` is a sign or unit before or after the input, hidden from a screen reader, so the label or hint says it ("Lowest offer (USD)"); a button inside is a `Button` after the input (`Sm`, or `Icon` with hidden text), kept within the border. A unit beside corten-ui's `NumberField` is the `Stepper`'s `StepperUnit`, since a group holds a plain `<input>`; a click on an adornment does not focus the input, as on any element beside one. In a `Field` the input keeps the field's id and the group fills the row; `ControlWidth` goes on the group. A password's show and hide button is the app's: its script sets the input's `type` and the button's `aria-pressed` | |
| `ControlWidth` | a look beside an input's, select's or textarea's (`class={(Input {}, ControlWidth { width: Width::Md })}`): the theme's `--control-width-*`, never wider than its container, and a field's row grows the control only up to it (a postal code); `Full` fills the container. A widget's own parts (a `ComboBox`'s input, which fills its container, or in a row takes 12rem) are out of its reach | `Width`: `Sm`, `Md`, `Lg`, `Full` |
| `Checkbox`, `Switch` | a `<label>` with the `<input type="checkbox">` inside and its text after; a switch is `role="switch"` on the checkbox, so it posts as one, and only a checkbox with the role is drawn as a switch (one without it is a checkbox to a screen reader, so it is left to the browser's own checkbox look); `Checkbox` leaves a `role="switch"` input to the browser's own look, as it belongs in `Switch`. The label is the whole click and tap target, drawn as a button is: at least `--control-height` tall (border-box, so an app's own `min-height` on it adds nothing), one line of it that tall with the box on its middle, and a label that wraps grows, its box on the first line's middle. So a `Checkboxes` or `RadioGroup` puts `--control-height` and `--choice-list-gap` between one choice's top and the next (2.5rem with the kit's theme); a theme that wants its choices further apart sets `--choice-list-gap` higher, and a compact density lowers `--control-height` | |
| `RadioGroup`, `Radio` | a `<fieldset>` with its `<legend>`, and each `<input type="radio">` with its text, in a label drawn as a `Checkbox`'s is (`--control-height` tall on one line, the circle on the first line's middle) | |
| `Separator` | an `<hr>` | `Orientation`: `Horizontal`, `Vertical` |
| `Skeleton` | a placeholder's shape, hidden from screen readers, still under `prefers-reduced-motion` | `SkeletonShape`: `Line`, `Block`, `Circle` |
| `Table` | the look of the `<table>` inside it; `layout={TableLayout::Scroll}` scrolls sideways when it is wider than the page, positioned so what a cell places absolutely (an icon button's `VisuallyHidden` text) scrolls with it, also inside a wrapper (corten-ui's `ShownFor`, an app's `<div>`) in a card's content or a dialog, whose one column is no wider than they are, and wherever an app places it or a card holding it (a grid track, a flex row, a box as wide as its content): the table's width is never its box's least width, so no grid or flex item around it has to say `min-width: 0`. So beside other content in a flex row or `1fr` or `auto` columns, a table takes its share and scrolls; to keep it whole there, put it in an `auto` column beside a `1fr` one, or give its box a width (the table is always its box's width or wider, so a `width: auto` of the app's on the `<table>` does not make it narrower); `SortHeader` a column header whose link sorts by it (`ascending` and `descending` are the page sorted by it each way; the link is the one a click gives, the other way when sorted by it, else the way `first` says, `Sort::Descending` for a column read newest first), its arrow drawn from the header's `aria-sort`, so a script that sorts the rows in place sets `aria-sort` and the arrow follows; `on:sort` is the link's click handler, `None::<Handler>` where the server sorts (with `links={None}`), or the page's typed call naming the column where a script sorts in place (`on:sort={js::sortBy(event, target, rows, By::Total)}`); a table using `rows::sort` gives each header its `SortLinks` refs and binds `on:ReadSortLinks={rows::read(event, up, down)}` once on the referenced `<thead>` ([UI guide](ui.md)); `layout={TableLayout::Stack}`, for a table read a row at a time, makes each row a block of its cells on a phone (below the theme's `wide`, 40rem in the kit's theme, as the kit's other parts; elsewhere it scrolls as `Scroll` does), each cell led by the `CellLabel` in it (`<td><CellLabel>"Buyer"</CellLabel>{buyer}</td>`), with the rest of the cell beside it, where text wraps and each element starts a line as wide as its content and no wider than the column, so a `Button` or a pill stays its size (a block the app wants across the column, a `<div>` or an input, sets `width: 100%`; a tooltip, popover or dialog in the cell keeps its own place and size; wrap text and an element in one `<span>` to keep them on one); a row header (`<th scope="row">`) is laid out the same, and so is a number's cell (`TableNumeric`), its label and number at the start of their columns like every other cell's, and a cell without a label is a block of its content. Of the column headers, a phone draws only those that hold something to use, in a row: a `SortHeader`, so the table sorts by touch, or a "select all" checkbox, with a `CellLabel` after it for the words a phone shows (`<th scope="col"><label><input type="checkbox" aria-label="Select all orders"> <CellLabel>"Select all"</CellLabel></label></th>`). A control with `hidden` on it or around it, for a script to show, is not drawn until then (one hidden by a style of the app's still draws its header); a header that a script gives the focus is drawn while it holds it. It stays a table to a screen reader, which names each cell from its header and skips the label (checked in Chromium's accessibility tree; Firefox and WebKit are not checked by the smoke). Each column's name is written twice, in its header and its cells' labels | |
| `Meter` | a look: the classes of the app's `<meter>` (`class={Meter {}}`), named by a label as any control, its value as text the app formats in `aria-valuetext` (an amount, not "12375"); a plain measure in the primary color, and with `low` or `high` the state the browser works out, in the success, warning or destructive color, each 3:1 against the track in both themes (the kit's test); under forced colors, the fill in the system's highlight color on an outlined track, every state alike (no system color means good or bad), so an app whose state matters says it in words beside the meter, as color alone does not tell a status; progress through a task is a `<progress>` with `Progress` | |
| `Progress` | a look: the classes of the app's `<progress>` (`class={Progress { size: ProgressSize::Md, tone: ProgressTone::Primary }}`), named by a label as any control; the track in the border color and the fill in its tone's color, so it follows the theme in both schemes and stands out from the track by 3:1 (the kit's test): primary for a task under way (info where the primary color marks the screen's actions), and success, warning or destructive for how one ended (every line packed, an import that failed), which the label or the words beside the bar also say. With no `value` (how far along is not known yet) a band of the fill moves across the track, and stripes fill it under reduced motion. Under forced colors the track is outlined and the fill drawn in the system's highlight color, every tone alike. The text inside is what a browser without the element shows | `ProgressSize`: `Md`, `Sm` (half the height, for a bar nested under another); `ProgressTone`: `Primary`, `Info`, `Success`, `Warning`, `Destructive` |
| `Stats`, `Stat` | a look on the app's `<dl>` (`class={Stats { surface: StatsSurface::Cards }}`), as many figures to a row as fit and two on a phone, a figure never broken across lines (its card is at least as wide as it, so a long one takes a row of its own, and a card alone on a row takes its width), and each figure a term and its descriptions (`<Stat label="Late" value={late} note="Past the ship-by date" tone={..} />`), so a screen reader reads the label with the value; `note=""` draws none. The `<dl>` is the app's, so figures that update are a patch of it, by its id. `StatsSurface::Cards` draws each figure as a card of its own; a summary inside a card takes `StatsSurface::Plain`, its figures on the card with no surface, lined up with its text | `StatTone`: `Neutral`, `Info`, `Success`, `Warning`, `Destructive`; `StatsSurface`: `Cards`, `Plain` |
| `StatusDot` | a dot in a status's color, hidden from screen readers (`aria-hidden`), before the words that name the status: color alone does not tell the status. In a badge it takes `StatusTone::Text`, the badge's text color (`<span class={Badge { tone, .. }}><StatusDot tone={StatusTone::Text} />"Open"</span>`), so the tone is written once, on the badge, and the dot shows on a `Solid` badge's fill, where a dot in the badge's own tone would be the fill's color. Under forced colors every tone is drawn in the system's text color (`CanvasText`). Its size is the theme's `--status-dot-size` (.5rem), which sizes a `LiveDot` too. `LiveDot { tone }` is the dot of a live view's badge: its opacity pulses while the `<corten-live>` around it is live (its `status` is `live`; inside nested streams, while any is), so a glance tells a live view from a frozen one, and it is still while the stream connects, reconnects or has closed or ended, before the runtime runs, without JavaScript and outside a `<corten-live>`. It reads only a `<corten-live>`'s `status`, not a feed's: a view a script draws from `subscribe`'s `status` says the status in its own words beside a `StatusDot { tone: StatusTone::Text }`, which makes no claim of its own. It is still for a user who asks for less motion (`prefers-reduced-motion: reduce`); under forced colors it pulses in the system's text color, as `Progress`'s sweep moves. The motion is never the only sign: the words beside it must follow the stream too ("Live" in a `.when-live` span and "Not live" in a `.when-not` one, shown by `corten-live[status="live"]` rules, or a `corten-status` handler, as the [live data guide](live-data.md) shows), since the dot is not read and a user who asks for less motion sees no pulse. It is a component of its own, not a variant of `StatusDot`, because where it is placed decides what it draws | `StatusTone`: `Text` (the color of the text around it), `Neutral`, `Info`, `Success`, `Warning`, `Destructive` |
| `VisuallyHidden` | a look: text a screen reader reads and the page does not draw (`<span class={VisuallyHidden {}}>"More actions for "{buyer}</span>`), for the name of an icon control whose element the kit draws (a `MenuButton`'s trigger; a `<button>` of the app's, as a `ButtonSize::Icon` one, takes `aria-label`), a legend the layout does not show, a busy region's words; text no one should read is `hidden`, and a mark that only decorates is `aria-hidden="true"`. It is placed against the nearest positioned element, so a box of the app's that scrolls sideways around it is `position: relative`, or the text can widen the page (the kit's `Table` and `NavBar` links are) | |
| `Stack`, `Cluster` | looks: the app's element lays its children out in a column (`Stack`) or a row that wraps (`Cluster`), `gap` apart, the browser's default block margins on the children dropped (with no specificity, so an app's rule that names the element or a class, as `static/style.css`'s do, still sets its margin), so the kit's components carry no outer margin and a screen needs no rule to space them (a `<dialog>` or `[popover]` child keeps its `margin: auto`, which centers a modal dialog or an open popover in the top layer, and its width: a modal written beside the button that opens it still opens in the middle of the screen, while a non-modal dialog opens where it is written, over the content after it, as the browser places it); a stack's children take its width (a button too, so put one in a `Cluster`), and in a `StackStart`, the stack written in its place with the same `gap` (`class={StackStart { gap: Gap::Xs }}`), they keep their own width at the column's start, each at most the column's (a word wider than that breaks inside it, and a picture narrows in its shape): a link as wide as its words, a badge, a button under a line of text. `StackStart` carries the stack's classes, so it is written in place of a `Stack`, not beside a `Stack` or a `Cluster`: beside a `Stack` it writes the stack's classes twice (both gaps when they differ, the larger winning), and beside a `Cluster` it turns the row into a column. With `Gap::App` it takes the app's `gap` utility beside it, as `Stack` does. Its rule names both classes, so it wins over the stack's wherever the app links its stylesheets (an app's own `align-items` on the stack tied with the kit's). An app styled from its own token utilities keeps the column or row and the dropped margins on its own scale with `Gap::App`, which sets no gap, beside its `gap` utility (`class={(Stack { gap: Gap::App }, gap_3())}`, [styles guide](styles.md#utility-first)) or a class of its own that sets `gap`, so that is the only gap; a literal gap beside the app's utility would set `gap` twice at one specificity, and the stylesheet linked last would win | `Gap`: `Xs`, `Sm`, `Md`, `Lg`, `Xl` (.25 to 2rem, the values the kit's components space their own parts with: one scale for the kit, literals like theirs until a theme can set them, [#561 Kit control heights, spacing and type are literals, so a theme cannot give every control a 44 px touch target without editing each copied file](https://github.com/corten-run/corten/issues/561)), and `App` (none of the kit's: the app's class sets it, and without one the children touch) |
| `NavBar`, `NavBrand`, `NavSections`, `NavActions` | looks: the bar across the top of every page on the app's `<header>` (`class={NavBar {}}`), the app's name (`NavBrand`), a `<nav>` of section links (`NavSections`) written with `req.nav`, `req.nav_section` or `req.nav_of`, whose `aria-current="page"` marks the current one and stays right after a client navigation, and actions at the end (`NavActions`). On a phone (below the theme's `wide`, 40rem in the kit's theme) the links take a row of their own under the name and actions, the bar's width; the keyboard still reaches the links before the actions drawn above them. A row wider than the bar scrolls sideways, with no script: a shadow at the edge with more past it, and a thin scrollbar for a mouse and under forced colors (which drop the shadows); a touch screen shows only the shadows. The bar is the theme's card colors, and its name, links, current link's underline, focus rings and shadows are all drawn from that pair: a class of the app's on the `<header>` recolors it by setting `--card` and `--card-foreground` (a pair at least 4.5:1), not `background`, which the shadows' covers would not follow. A `Ghost` or `Outline` `Button` among the actions reads the page's `--foreground` and `--accent`, so on a recolored bar it takes a class of the app's that sets those (and `--accent-foreground` and `--ring`) from the bar's pair, with `--accent` and `--accent-foreground` at least 4.5:1, and an `Outline` one `--input` too, its border. The runtime brings the current link into the row's view on a full load, after a client navigation that makes another link current, and when a write's page or a patch draws the row again (without scripts the row starts at its first link, so put the pages used most first). It does not fold its links into a menu, which would write each twice; an app that wants one puts them in a `Popover` | |
| `Steps`, `Step` | a workflow's steps or what happened to something: a `<nav>` named by `label` around their `<ol>` (a `Timeline`, which goes nowhere, is the `<ol>` named by `label`; put a heading above it too, as not every screen reader reads a list's name) (`<Steps label="Listing" layout={StepsLayout::Row} steps={&[Step { label, description, link, state }, ..]} />`), each a link to its step's page or its name as text with `link: None`, counted, with an optional line under its name (`description`, outside the link). `StepsLayout::Row` is one row that wraps, for steps the user moves through; below the theme's `wide` (40rem in the kit's theme), it uses equal grid columns so marks line up across wrapped rows, names break inside their columns with a space between neighbours, and no line of steps starts or ends with a loose connector. A description is read and not shown there. On a wider screen a row that wraps sizes each step to its name, and a line of it can end with a connector. `StepsLayout::Timeline` is one step per row down the page with a line between the marks, for a history (a payout, an order), where each description (a time, a reference, why it failed) is shown at every width. Its state is written, not worked out from its place: `Done` draws a check mark in place of the number, `Current` writes `aria-current="step"`, `Blocked` draws `!` in the warning color for a step that cannot start until something before it is fixed (say what on the page, since in a row a phone does not show a description), `Failed` draws a cross in the destructive color for a step that ran and went wrong, and `Done`, `Todo`, `Blocked` and `Failed` carry the words a screen reader hears after the name and the page does not show (`StepState::Done("(done)")`), the only way it learns the state, so give every one. A skipped step is a `Todo`, and a finished workflow is every step `Done` | `StepState`: `Done(words)`, `Current`, `Todo(words)`, `Blocked(words)`, `Failed(words)`; `StepsLayout`: `Row`, `Timeline` |
| `Breadcrumb` | a `<nav>` of typed links to the pages above (`Crumb { label, link: &url::Sets }`), then the page, `aria-current="page"` | |
| `Pagination`, `PreviousNext` | `Pagination`: a `<nav>` of links to a list's pages, each from `link(n)`, any closure that gives a link (a typed route, a `Local` or a `Box<dyn Href>`, not a box of a route), inline (`link={|page| url::Orders { page: Some(page) }}`) or named before the markup and passed by value (`link={page_link}`), and it may borrow the page's data; the first, the last and two each side of the current page, Previous and Next disabled at the ends. `PreviousNext`: the same `<nav>` with Previous and Next alone, for a list that knows only its neighbours (paged by a cursor, or by the previous and next links its API answers with): `previous` and `next` are each an `Option<&dyn Href>` (`older.as_ref().map(|r| r as &dyn Href)`), a link with `rel="prev"` or `rel="next"`, and a `None` one is disabled. Both take `on:link`, the handler each link they draw runs as it joins the page (its `on:connect`): `None::<Handler>` for none, or `corten_ui::ordered::link(target, [sorted(&SupplyId)], signal)` under a table sorted in place whose pages read its order, so each link opens its page in the order on screen ([ui.md](ui.md)). The handler's `event` is the `connect` event, not a click; one that acts when the link is followed listens for that itself, with `signal`, as `ordered::link` does. A pager's steps are links: a step that writes (a Next that fetches and saves a provider's next page) is a POST form the app draws, with `on:submit={ordered::send(event, target, [sorted(..)])}` under a sorted table, in place of the `PreviousNext`: a `<nav>` of the app's with the Previous link and the form, so the page shows one Next (a `None` `next` would draw a disabled Next beside the form's). It shares `pagination.css`, so `corten ui add pagination` brings both | |
| `Avatar` | a person's picture over their initials, which show while it loads and when there is none; `alt` names the person on the picture, or on the avatar (`role="img"`) when there is none | |
| `Dialog`, `DialogHeader`, `DialogFooter` | the look of a `<dialog>` (`<dialog class={Dialog { size: DialogSize::Md }}>`), its `::backdrop`, its header (`<div class={DialogHeader {}}>`, its first element, a `<div>` since a `<header>` there is the page's banner landmark: the heading, then the controls the app writes at its end, a `command="close"` button or a link for a dialog the address opens) and its actions (`<div class={DialogFooter {}}>`); `size` is the most of a wide window it takes, and on a narrow one it is the window's width less 2rem; one taller than the window scrolls with its header held at the top; a button opens it with `command="show-modal" commandfor={..}` and closes it with `command="close"`, with no script | `DialogSize`: `Sm`, `Md`, `Lg`, `Xl` (24, 32, 48, 64rem) |
| `Sheet`, `SheetHeader` | the same, sliding in from an edge of the window (`<dialog class={Sheet { side: Side::Right(SheetWidth::Md) }}>`); a side sheet's width goes with its side, as a sheet across the top or bottom is the window's width; one longer than the window scrolls with its `SheetHeader` held at the top | `Side`: `Top`, `Right(SheetWidth)`, `Bottom`, `Left(SheetWidth)`; `SheetWidth`: `Sm`, `Md`, `Lg`, `Xl` (20, 24, 32, 40rem, at most 85% of the window) |
| `Popover` | the look of a `popover` element (`<div class={Popover {}} popover>`), opened by `popovertarget`, under its button where the browser has anchor positioning | |
| `Tip`, `TipText` | a look for corten-ui's `Tooltip` (`<Tooltip id={SettingsTipId} class={Tip {}}>"Settings"</Tooltip>`): a small box in the page's colors reversed, above the control that showed it, below it when there is no room, with a border under forced colors. The control writes `interestfor={SettingsTipId}` and `aria-labelledby` (an icon-only control, whose name it is) or `aria-describedby` (a hint beside its name). A tooltip holds a name or a hint, and without a script it shows only in Chromium (a screen reader reads it everywhere), so an icon-only control's icon is one whose meaning shows (a close mark, an arrow out), and what a user must read to act (a field's error, a price's reason) is on the page, or in a `Popover` a click opens, which a phone opens too. Text that shows a tooltip (a name whose address shows on hover) is a `<button type="button" class={TipText {}}>`, since only a link, a button or an `<area>` can show one: `TipText` draws it as the text around it (font, color and alignment, no border, background or padding) with a dotted underline and the kit's focus ring. It wins over a bare `button {}` rule of the app's (one with more, `button:hover` or `[type=button]`, still reaches it, so keep a button's look on a class), and the app's class on the same button (one that sets the text's size) wins over it in any order. A button is one box, so the text does not wrap with the words around it: keep it to a word or a short phrase. Pressing it does nothing, and each one is a stop for Tab | |
| `Accordion` | the look of each `<details name>` (`<details class={Accordion {}} name="faq">`), which open one at a time, and find-in-page opens the one with the match | |
| `Tabs`, `Segmented`, `Stepper`, `Checkboxes`, `DropdownMenu`, `Combobox`, `Toasts` | the look of corten-ui's `TabGroup`, `ChoiceGroup`, `NumberField`, `CheckboxGroup`, `MenuButton`, `ComboBox` and `Toaster` inside them, by role and state (`[role="tab"][aria-selected="true"]`, `[role="radio"][aria-checked="true"]`, `[role="menu"]:popover-open`, `[role="option"][data-highlighted]`); `Tabs` that do not fit on one line, as on a phone, wrap onto another; `Toasts` places the toaster at the bottom right (lifted above a layout's fixed bottom bar with `--toasts-inset-bottom`) and draws its `failed` text (`[data-failed]`) as a soft destructive message, the text meeting WCAG AA in both themes (under forced colors it looks as a notice does, and its words say it failed), and a `StepperUnit` before a `NumberField` sits beside its input; a `Stepper` hides the field's step buttons under `@media (scripting: none)`, since they do nothing without scripts. `DropdownMenu { trigger }` draws its trigger as a name in an outline button with a chevron (`MenuTrigger::Text`) or as a square ghost icon button with none (`MenuTrigger::Icon`, a row's ⋮ menu: the icon the kit's `Icon` (`icon::ELLIPSIS_VERTICAL`), `aria-hidden`, its name `VisuallyHidden` text, as corten-ui's `MenuButton` takes no `aria-label`). `corten ui add` makes the app depend on `corten-ui` and list `corten_ui::COMPONENTS`; every corten-ui widget the user sees drawn has one (the kit's test fails for one that has none) | `MenuTrigger`: `Text`, `Icon` |
| `SegmentedLinks` | a look: the segmented control on the app's `<nav>` of links (`class={SegmentedLinks { width: SegmentedWidth::Fit }}`), each a view the server renders (a filter, an order), the current one `aria-current="page"`: navigation, where a `ChoiceGroup` is a choice within the page. Each of the three forms (`<Segmented width={..}>` around a `ChoiceGroup`, `SegmentedLinks`, `SegmentedRadios`) takes a width: `Fit`, as wide as its choices, which wrap onto more lines where one is too narrow, or `Fill`, the width of its box with the choices in equal parts, as a phone's bar of a few choices (a side, a period) is drawn so each is a wide target; a filled choice's label wraps in its part rather than pushing the page sideways. It needs nothing of corten-ui's, but it is in the `segmented` piece with `Segmented`, so `corten ui add segmented` adds the dependency for both | `SegmentedWidth`: `Fit`, `Fill` |
| `SegmentedRadios`, `SegmentedRadio` | the segmented control on native radio buttons: a `<fieldset>` with its legend (`<SegmentedRadios legend={Legend::Shown("Label size")} width={SegmentedWidth::Fill}>`), each choice the app's `<input type="radio">` in a `<SegmentedRadio label="Letter">`. A form sends the choice and CSS can read it (`:has(:checked)`), which neither does for a `ChoiceGroup`'s options; it needs no script. The inputs are hidden under their labels, still focused and moved by the arrow keys; the checked one's label is raised, the focused one ringed, a disabled fieldset or input drawn disabled, and under forced colors the checked one outlined. `Legend::Hidden` keeps the legend for a screen reader only, for a choice its place on the page explains. It is in the `segmented` piece, so `corten ui add segmented` also makes the app depend on corten-ui, which these radios do not use | `Legend`: `Shown(text)`, `Hidden(text)`; `SegmentedWidth`: `Fit`, `Fill` |

Variants are Rust enums matched to the stylesheet's classes, so a variant without a rule does
not compile, and every prop is written where the component or look is used, as for any component
([views](views.md)). The classes are static text chosen by a `match`: a page pays for joining two
or three of them, not for any lookup. No component has a script: each works without
JavaScript and under the CSP, with no `style=`, and the labels they show (Previous, Next, a
legend) are the app's, in its language.

Every component is in use in the [ui-gallery](../../examples/ui-gallery) example, built from the
kit's own files, and its [browser tests](../../examples/ui-gallery/smoke/) run them in Chromium,
Firefox and WebKit, with and without JavaScript. The [seller-desk](../../examples/seller-desk)
example is an app styled with the kit: five components copied and unedited, and the theme's tokens
set to the app's palette and radius in light and dark.

## The app's own stylesheet

The template links `static/style.css` before `<Corten />`, which links the components'
stylesheet, so a kit rule wins a tie. Most looks weigh one class on a control, or one class and an
element (`.button`, `.radio > input`); a few weigh two (`.tabs [role="tab"]`), and an
attribute or a state adds to any (`.input[aria-invalid="true"]`, `.primary:hover`,
`.checkbox > input:not([role="switch"])`). So
`static/style.css`'s element defaults (`button { .. }`, `input { .. }`) give way to a look for
what the look sets, and still apply to what it does not (`text-transform` on a `Button`).

A default that weighs more than the look's rule wins over it on a kit control: an attribute or a
state beside the element, or an ancestor's class (`button[data-primary]` and
`input[type="number"]` over `.button` and `.input`, `.sidebar a` over a link drawn as a
`Button`). Which to write depends on what the rule is for:

1. A rule for the app's own elements (its sidebar's links) goes in the stylesheet of the
   component that draws them, on a class of its own (`class={NavLink}`), which the kit's
   controls do not have, so it reaches only them.
2. A rule meant only as a default for every element of a kind keeps its weight to the element by
   putting the rest in `:where(..)`, which weighs nothing. It then gives way to a look, and to
   the app's other defaults that weigh more than an element (`a[href]`, `a:hover`):

```css
button:where([data-primary]) { background: teal; }
input:where([type="number"]) { border-color: teal; }
```

Each gives way on what the look sets, as these do; a property the look does not set still applies
(`text-align` on a kit `Input`).

A table's cells and a `Stack`'s or `Cluster`'s children are the exception: their rules weigh
nothing on purpose, so the app's `td { .. }` or a margin it gives an element sets them. Putting
`static/style.css` in a cascade layer instead would reverse that, as every unlayered kit rule
would then win over it, those included.

## Size

The kit's CSS goes into `components.css` with the app's own, one cached file, compressed once with
brotli at level 11 and gzip at level 9. An app that lists every component and the theme's tokens,
nothing of its own, serves 63,283 bytes, 9,116 with brotli and 10,347 with gzip, what `corten ui add
--all` adds. The starter's counter adds about 140 bytes more. A test in the ui-gallery example
(`the_kit_guide_states_what_every_component_costs`) serves it and fails when a number here is more
than 3 percent off, naming the new ones. An app pays for the components it adds, and `corten ui add`
adds one at a time.

A kit several apps share lives in a library crate of the workspace (`corten ui init` and `corten ui
add` run in it, and say what a library leaves to do by hand). There, `ui::COMPONENTS` lists every
component any app added, so an app that lists it serves the CSS of all of them. Each app lists the
tokens and the components it renders instead, `.components(&[ui::TOKENS, ui::button::Button,
ui::card::Card])`, and `corten_ui::COMPONENTS` too when one of them styles a corten-ui widget
(`Tabs`, `DropdownMenu`, `Combobox`, `Toasts`). Under `corten dev`, a page that renders a
component the app does not list fails and names it, so a list that falls behind shows on the first
visit, and `corten check` names one that no list names; the tokens render nothing, so a missing
`ui::TOKENS` shows instead as the app refusing to start, naming a token a listed stylesheet reads
that none declares.

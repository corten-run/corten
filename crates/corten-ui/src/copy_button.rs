use corten::{prelude::*, view::Id};

/// The event a [`struct@CopyButton`] dispatches once it has written the clipboard (`ui-copied` in the
/// page, under this crate's prefix). It bubbles from the button, so an ancestor hears the copies of the buttons inside it,
/// and it carries nothing: the text may be a secret, and the element that heard it knows what it
/// holds. A denied write, or nothing to copy, dispatches nothing.
#[corten::script::event]
pub struct Copied {}

/// A button that copies the text of an element on the page: an order number, a tracking number,
/// an invite link, an API key's one-time secret. The element is named by its `#[derive(Id)]` id
/// (`text={SecretId}`, `text={TrackingId(&parcel.id)}` in a list), so the text is on the page
/// once and each button copies its own row's. A form field (a read-only input with an invite link)
/// is copied by its value.
///
/// The button is drawn `hidden` and its script (`copy_button.js`) shows it where the browser has
/// the Clipboard API (a secure origin); without it the text stays on the page to select. A frame
/// the clipboard is not allowed in still shows it, and a click there changes nothing. A
/// click writes the element's text; once the browser has written it, the button's text reads
/// `copied` for two seconds, in a polite live region so it is announced, then `label` again (an
/// icon with it included). Nothing to copy, or a failed write (no permission), changes nothing, so
/// the button never says it copied when it did not. Both texts are the app's, in the page's
/// language.
/// A write that finishes after the button leaves the page does not change its label or dispatch
/// an event, even if the same button has since returned. The clipboard operation itself cannot
/// be cancelled; its UI work belongs to the click's lifetime.
///
/// After a write, and only then, the button dispatches a [`struct@Copied`] event, which bubbles, so an
/// ancestor can count the copy (`on:Copied={js::counted(event)}`). Listing `CopyButton` serves
/// the event's class; the app does not list `Copied`.
///
/// Parts: the `button`, which has the classes `class` gives it (`()` for none: a look of the
/// app's, a kit `Button`), and the `span[aria-live=polite]` inside it that holds its text.
///
/// ```
/// use corten::prelude::*;
/// use corten_ui::CopyButton;
///
/// #[derive(Id)]
/// struct TrackingId<'a>(&'a str);
///
/// let parcels = ["1Z999", "1Z998"];
/// let html = html! {
///     for parcel in parcels {
///         <p>
///             <code id={TrackingId(parcel)}>{parcel}</code>
///             <CopyButton text={TrackingId(parcel)} label="Copy" copied="Copied" class={()} />
///         </p>
///     }
/// }
/// .to_html();
/// // Each button names its own row's element (ids in this crate's examples start with `ui-`).
/// assert!(html.contains(r#"<code id="ui-tracking-1Z998">1Z998</code><button data-scope="ui-copy-button" type="button" hidden"#), "{html}");
/// assert!(html.contains(r#"copy($t,"ui-tracking-1Z998",@said,"#), "{html}");
/// ```
///
/// The element is named by its id type, so text in its place does not compile:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten_ui::CopyButton;
///
/// let html = html! { <CopyButton text="tracking-1Z999" label="Copy" copied="Copied" class={()} /> };
/// ```
#[component(js)]
pub fn CopyButton<'a, I: Id, L: Render, C: ClassList>(text: I, label: L, copied: &'a str, class: C) -> impl Render {
    let said = refs();
    let id = corten::script::ElementId::of(&text);
    html! {
        <button
            type="button"
            class={class}
            hidden
            on:connect={js::connect(target, said, signal)}
            on:click={js::copy(target, &id, said, copied, signal)}
        >
            <span ref={said} aria-live="polite">{label}</span>
        </button>
    }
}

/// The id as the element has it: `write_id` escapes it for an attribute, and the script gets it
/// as a value, escaped on its own way into the page.
pub(crate) fn plain_id(id: &impl Id) -> String {
    corten::script::ElementId::of(id).into()
}

//! What the browser calls things: the DOM interface of each HTML tag and of each event, as
//! TypeScript's `lib.dom` names them. `html!` types `ref={..}`, `target` and `event` with them, and
//! `#[component(js)]` reads them from a handler's JSDoc.

pub use crate::handler_types::{element, event};

/// Every element interface `corten::script::el` has a marker for.
pub const ELEMENTS: &[&str] = &[
    "Element",
    "HTMLElement",
    "HTMLMediaElement",
    "SVGElement",
    "SVGSVGElement",
    "HTMLAnchorElement",
    "HTMLAreaElement",
    "HTMLAudioElement",
    "HTMLBRElement",
    "HTMLBaseElement",
    "HTMLBodyElement",
    "HTMLButtonElement",
    "HTMLCanvasElement",
    "HTMLDataElement",
    "HTMLDataListElement",
    "HTMLDetailsElement",
    "HTMLDialogElement",
    "HTMLDivElement",
    "HTMLDListElement",
    "HTMLEmbedElement",
    "HTMLFieldSetElement",
    "HTMLFormElement",
    "HTMLHeadingElement",
    "HTMLHeadElement",
    "HTMLHRElement",
    "HTMLHtmlElement",
    "HTMLIFrameElement",
    "HTMLImageElement",
    "HTMLInputElement",
    "HTMLLabelElement",
    "HTMLLegendElement",
    "HTMLLIElement",
    "HTMLLinkElement",
    "HTMLMapElement",
    "HTMLMenuElement",
    "HTMLMetaElement",
    "HTMLMeterElement",
    "HTMLModElement",
    "HTMLObjectElement",
    "HTMLOListElement",
    "HTMLOptGroupElement",
    "HTMLOptionElement",
    "HTMLOutputElement",
    "HTMLParagraphElement",
    "HTMLPictureElement",
    "HTMLPreElement",
    "HTMLProgressElement",
    "HTMLQuoteElement",
    "HTMLScriptElement",
    "HTMLSelectElement",
    "HTMLSlotElement",
    "HTMLSourceElement",
    "HTMLSpanElement",
    "HTMLStyleElement",
    "HTMLTableCaptionElement",
    "HTMLTableCellElement",
    "HTMLTableColElement",
    "HTMLTableElement",
    "HTMLTableRowElement",
    "HTMLTableSectionElement",
    "HTMLTemplateElement",
    "HTMLTextAreaElement",
    "HTMLTimeElement",
    "HTMLTitleElement",
    "HTMLTrackElement",
    "HTMLUListElement",
    "HTMLVideoElement",
];

/// Whether `name` is an event the runtime dispatches: `corten:error` on a `data-patch` form that
/// got no answer it can draw (it bubbles), `corten:notice` on the document for a redirect's notice
/// the page did not draw, `corten:progress` on a `data-patch` form while its multipart body is
/// sent. The only event names with a colon an `on:` takes.
pub fn is_runtime_event(name: &str) -> bool {
    matches!(name, "corten:error" | "corten:notice" | "corten:progress")
}

/// Whether a browser event of this name bubbles to the document, so a listener there hears it
/// wherever it happens (`on:document:keydown`). `focus`, `blur`, `mouseenter`, `toggle` and
/// the media and loading events stay on their element, and `selectionchange` is not dispatched
/// up the tree; a name not listed here is refused rather than compiled into a handler that never
/// runs.
pub fn reaches_document(name: &str) -> bool {
    matches!(
        name,
        "click"
            | "dblclick"
            | "auxclick"
            | "contextmenu"
            | "mousedown"
            | "mouseup"
            | "mousemove"
            | "mouseover"
            | "mouseout"
            | "pointerdown"
            | "pointerup"
            | "pointermove"
            | "pointerover"
            | "pointerout"
            | "pointercancel"
            | "gotpointercapture"
            | "lostpointercapture"
            | "wheel"
            | "keydown"
            | "keyup"
            | "keypress"
            | "beforeinput"
            | "input"
            | "change"
            | "select"
            | "submit"
            | "formdata"
            | "reset"
            | "securitypolicyviolation"
            | "focusin"
            | "focusout"
            | "drag"
            | "dragstart"
            | "dragend"
            | "dragenter"
            | "dragleave"
            | "dragover"
            | "drop"
            | "touchstart"
            | "touchend"
            | "touchmove"
            | "touchcancel"
            | "copy"
            | "cut"
            | "paste"
            | "compositionstart"
            | "compositionupdate"
            | "compositionend"
            | "animationstart"
            | "animationend"
            | "animationiteration"
            | "animationcancel"
            | "transitionstart"
            | "transitionend"
            | "transitionrun"
            | "transitioncancel"
            | "scroll"
            | "scrollend"
            | "visibilitychange"
            | "fullscreenchange"
    )
}

/// Every event interface `corten::script::ev` has a marker for.
pub const EVENTS: &[&str] = &[
    "Event",
    "UIEvent",
    "MouseEvent",
    "PointerEvent",
    "WheelEvent",
    "DragEvent",
    "KeyboardEvent",
    "InputEvent",
    "FocusEvent",
    "CompositionEvent",
    "TouchEvent",
    "SubmitEvent",
    "FormDataEvent",
    "SecurityPolicyViolationEvent",
    "ToggleEvent",
    "AnimationEvent",
    "TransitionEvent",
    "ClipboardEvent",
    "ErrorEvent",
    "CustomEvent",
    "CortenError",
    "CortenNotice",
    "ProgressEvent",
];

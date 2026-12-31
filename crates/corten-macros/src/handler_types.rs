//! Handler types and script filenames. Keep the two packaged copies identical
//! (checked by scripts/checks/events.mjs); neither the CLI nor the macros need a dependency.

/// `OfferList` to `offer_list`.
pub fn snake(name: &str) -> String {
    words(name).join("_")
}

/// Lowercase words of an UpperCamelCase name; a run of capitals is one word (`URLField` is
/// `url`, `field`).
pub(crate) fn words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        let starts = i == 0
            || (c.is_ascii_uppercase()
                && (chars[i - 1].is_ascii_lowercase()
                    || chars[i - 1].is_ascii_digit()
                    || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase())));
        if starts {
            words.push(String::new());
        }
        words.last_mut().expect("a word started").push(c.to_ascii_lowercase());
    }
    words
}

/// `HTMLElementTagNameMap`: the interface of an HTML tag (`button` is `HTMLButtonElement`). SVG
/// tags are `SVGElement` (`svg` itself `SVGSVGElement`); custom elements and the rest are
/// `HTMLElement`.
pub fn element(tag: &str) -> &'static str {
    match tag {
        "a" => "HTMLAnchorElement",
        "area" => "HTMLAreaElement",
        "audio" => "HTMLAudioElement",
        "br" => "HTMLBRElement",
        "base" => "HTMLBaseElement",
        "body" => "HTMLBodyElement",
        "button" => "HTMLButtonElement",
        "canvas" => "HTMLCanvasElement",
        "caption" => "HTMLTableCaptionElement",
        "col" | "colgroup" => "HTMLTableColElement",
        "data" => "HTMLDataElement",
        "datalist" => "HTMLDataListElement",
        "del" | "ins" => "HTMLModElement",
        "details" => "HTMLDetailsElement",
        "dialog" => "HTMLDialogElement",
        "div" => "HTMLDivElement",
        "dl" => "HTMLDListElement",
        "embed" => "HTMLEmbedElement",
        "fieldset" => "HTMLFieldSetElement",
        "form" => "HTMLFormElement",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "HTMLHeadingElement",
        "head" => "HTMLHeadElement",
        "hr" => "HTMLHRElement",
        "html" => "HTMLHtmlElement",
        "iframe" => "HTMLIFrameElement",
        "img" => "HTMLImageElement",
        "input" => "HTMLInputElement",
        "label" => "HTMLLabelElement",
        "legend" => "HTMLLegendElement",
        "li" => "HTMLLIElement",
        "link" => "HTMLLinkElement",
        "map" => "HTMLMapElement",
        "menu" => "HTMLMenuElement",
        "meta" => "HTMLMetaElement",
        "meter" => "HTMLMeterElement",
        "object" => "HTMLObjectElement",
        "ol" => "HTMLOListElement",
        "optgroup" => "HTMLOptGroupElement",
        "option" => "HTMLOptionElement",
        "output" => "HTMLOutputElement",
        "p" => "HTMLParagraphElement",
        "picture" => "HTMLPictureElement",
        "pre" => "HTMLPreElement",
        "progress" => "HTMLProgressElement",
        "q" | "blockquote" => "HTMLQuoteElement",
        "script" => "HTMLScriptElement",
        "select" => "HTMLSelectElement",
        "slot" => "HTMLSlotElement",
        "source" => "HTMLSourceElement",
        "span" => "HTMLSpanElement",
        "style" => "HTMLStyleElement",
        "table" => "HTMLTableElement",
        "tbody" | "thead" | "tfoot" => "HTMLTableSectionElement",
        "td" | "th" => "HTMLTableCellElement",
        "template" => "HTMLTemplateElement",
        "textarea" => "HTMLTextAreaElement",
        "time" => "HTMLTimeElement",
        "title" => "HTMLTitleElement",
        "tr" => "HTMLTableRowElement",
        "track" => "HTMLTrackElement",
        "ul" => "HTMLUListElement",
        "video" => "HTMLVideoElement",
        "svg" => "SVGSVGElement",
        "path" | "g" | "circle" | "ellipse" | "rect" | "line" | "polyline" | "polygon" | "text" | "tspan" | "use" | "defs"
        | "symbol" | "clipPath" | "mask" | "pattern" | "linearGradient" | "radialGradient" | "stop" | "image"
        | "foreignObject" => "SVGElement",
        _ => "HTMLElement",
    }
}

/// `HTMLElementEventMap`: the interface of an event (`click` is `PointerEvent`). `connect`, which
/// Corten fires when an element joins the page, and events lib.dom does not list are `Event`.
/// `scripts/checks/events.mjs` (`npm run check`) holds this to lib.dom both ways: a name it types more
/// narrowly than `Event` has an arm here with its interface, or is in that script's list of events
/// an element fires as a plain `Event` (the `Event` arm below), and no arm is narrower than lib.dom.
pub fn event(name: &str) -> &'static str {
    match name {
        "click" | "auxclick" | "contextmenu" | "pointerdown" | "pointerup" | "pointermove" | "pointerover" | "pointerout"
        | "pointerenter" | "pointerleave" | "pointercancel" | "gotpointercapture" | "lostpointercapture" => "PointerEvent",
        "dblclick" | "mousedown" | "mouseup" | "mousemove" | "mouseover" | "mouseout" | "mouseenter" | "mouseleave" => {
            "MouseEvent"
        }
        "keydown" | "keyup" | "keypress" => "KeyboardEvent",
        "beforeinput" => "InputEvent",
        "focus" | "blur" | "focusin" | "focusout" => "FocusEvent",
        "submit" => "SubmitEvent",
        "formdata" => "FormDataEvent",
        "securitypolicyviolation" => "SecurityPolicyViolationEvent",
        "toggle" | "beforetoggle" => "ToggleEvent",
        "wheel" => "WheelEvent",
        "drag" | "dragstart" | "dragend" | "dragenter" | "dragleave" | "dragover" | "drop" => "DragEvent",
        "touchstart" | "touchend" | "touchmove" | "touchcancel" => "TouchEvent",
        "animationstart" | "animationend" | "animationiteration" | "animationcancel" => "AnimationEvent",
        "transitionstart" | "transitionend" | "transitionrun" | "transitioncancel" => "TransitionEvent",
        "copy" | "cut" | "paste" => "ClipboardEvent",
        "compositionstart" | "compositionupdate" | "compositionend" => "CompositionEvent",
        // lib.dom types these as the window's (`ErrorEvent`, `UIEvent`) or as XMLHttpRequest's
        // (`ProgressEvent`), but an image, media or other element fires a plain `Event` for
        // each, and no `on:` hears the window. Text edits fire InputEvent, but selects and
        // checkboxes fire a plain Event, so `input` must accept both.
        "error" | "abort" | "progress" | "resize" | "input" => "Event",
        // The runtime's own, each a `CustomEvent` whose `detail` corten.js declares.
        "corten:error" => "CortenError",
        "corten:notice" => "CortenNotice",
        // A `data-patch` form's upload progress: a `ProgressEvent` of the multipart body sent.
        "corten:progress" => "ProgressEvent",
        _ => "Event",
    }
}

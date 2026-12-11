use corten::prelude::*;

#[component(js)]
pub fn FocusCard() -> impl Render {
    let total = refs();
    html! {
        <div>
            <button type="button" on:keydown={js::moveFocus(event, target, signal, total)}>"Move focus"</button>
            <output ref={total}>"0"</output>
        </div>
    }
}

fn main() {
    let page = html! { <FocusCard /> }.to_html();
    assert!(page.contains("moveFocus"));
}

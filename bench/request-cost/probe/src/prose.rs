use corten::prelude::*;

use crate::Layout;

// Keep the fixture out of constant folding without building or copying it per request.
pub(super) fn descriptions() -> &'static [&'static str] {
    std::hint::black_box(&[
        "The oak writing desk has two shallow drawers and a shelf under the top for notebooks. \
         There is a pale ring near the back left corner where a plant stood, but the rest of the finish is even.",
        "This brass reading lamp clips to the edge of a shelf or a desk. The arm holds its position \
         at any angle and the felt pads on the clamp are new. A spare warm white bulb comes with it.",
        "The set of three linen storage boxes fits on a narrow bookcase. Each lid lifts off and the \
         boxes nest inside one another for transport. The largest has a small ink mark on the lining.",
        "I used this folding chair at a sewing table for several years. The hinges move freely and \
         the seat still has its original blue canvas. The paper label underneath reads \"Hale & Sons\".",
    ])
}

pub(super) async fn page(req: Req) -> HtmlResult {
    req.page(html! {
        <Layout req={&req} title="Items">
            <h1>"Items"</h1>
            for description in descriptions() {
                <p>{description}</p>
            }
        </Layout>
    })
}

pub(super) async fn json() -> Json<&'static [&'static str]> {
    Json(descriptions())
}

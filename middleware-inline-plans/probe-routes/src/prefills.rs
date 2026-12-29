use corten::{form::Numeric, prelude::*};

use crate::Layout;

#[derive(Fields)]
struct Prefills {
    gauge: f32,
    amount: f64,
}

const SAMPLE: Prefills = Prefills { gauge: 335_545.0 + 0.09375, amount: 0.35 };
const GAUGE: Bounds<f32> = Bounds::new(0.0, 1_000_000.0).step(0.05);

/// The zero-origin spelling would round to 335545.09 without the native-grid repair.
pub(super) async fn binary32(req: Req) -> HtmlResult {
    prefill(&req, Prefills::FIELDS.gauge, GAUGE, SAMPLE.gauge)
}

/// The scaled coefficient is already an exact step; no alternate spelling is needed.
pub(super) async fn binary32_exact(req: Req) -> HtmlResult {
    prefill(&req, Prefills::FIELDS.gauge, GAUGE, 335_545.25)
}

/// The origin uses more places than the step, so this reaches the shared index estimate.
pub(super) async fn binary64(req: Req) -> HtmlResult {
    prefill(&req, Prefills::FIELDS.amount, Bounds::new(0.35, 10.0).step(1.0), SAMPLE.amount)
}

fn prefill<T: Numeric>(req: &Req, name: FieldName<T>, bounds: Bounds<T>, value: T) -> HtmlResult {
    let value = Entry::from(value);
    req.page(html! {
        <Layout req={req} title="Number field prefill">
            <label>
                "Amount"
                <input type="number" name={name} value={bounds.input_value(&value)} {..bounds}>
            </label>
        </Layout>
    })
}

//! Isolated forms so one engine's rejected native spelling does not block another control.
use corten::{form::Numeric, prelude::*};
use corten_ui::{Number, NumberField};

use crate::app::url::NumberEnd;

#[derive(Fields)]
pub(super) struct Inputs {
    last: Entry<f64>,
    single: Entry<f32>,
    double: Entry<f64>,
    below: Entry<f64>,
    above: Entry<f64>,
    only: Entry<f64>,
    aligned: Entry<f64>,
    tiny: Entry<f64>,
    ordinary: Entry<f64>,
    gauge: Entry<f32>,
    portion: Entry<f32>,
    capacity: Entry<f32>,
    inside: Entry<f32>,
    zero_base: Entry<f32>,
    offset_base: Entry<f32>,
}

#[derive(Clone, Copy, Id)]
struct EndCase(&'static str);

const LAST: Bounds<f64> = Bounds::new(0.51, 1_000_000.52).step(1_000_000.0);
const SINGLE: Bounds<f32> = Bounds::new(0.01, 2_000_000.0).step(1_000_000.0);
const DOUBLE: Bounds<f64> = Bounds::new(0.01, 2_000_000.0).step(1_000_000.0);
const BELOW: Bounds<f64> = Bounds::new(0.0, 0.29999999999999993).step(0.1);
const ABOVE: Bounds<f64> = Bounds::new(0.0, 0.30000000000000004).step(0.1);
const ONLY: Bounds<f64> = Bounds::new(0.0, 999_999.99).step(1_000_000.0);
const ALIGNED: Bounds<f64> = Bounds::new(0.01, 1_000_000.01).step(1_000_000.0);
const TINY: Bounds<f64> = Bounds::new(1.0000000000000004, 1.0000000000000009).step(3e-18);
const ORDINARY: Bounds<f64> = Bounds::new(0.0, 10.0).step(1.0);
const GAUGE: Bounds<f32> = Bounds::new(0.025, 2_000_000.0).step(0.12);
const PORTION: Bounds<f32> = Bounds::new(1e-12, 20.0).step(0.01);
const CAPACITY: Bounds<f32> = Bounds::new(0.5, 10_000_000.0).step(1.0);
const ZERO_BASE: Bounds<f32> = Bounds::new(0.0, 1_000_000.0).step(0.05);
const OFFSET_BASE: Bounds<f32> = Bounds::new(0.35, 2_000_000.0).step(1.0);

pub(super) async fn page(req: Req) -> HtmlResult {
    document(&req)
}

pub(super) async fn accept(req: Req, Form(input): Form<Inputs>) -> HtmlResult {
    let f = Inputs::FIELDS;
    let mut errors = Errors::new();
    macro_rules! check {
        ($name:ident, $bounds:ident) => {
            if !input.$name.is_blank() && $bounds.read(&input.$name).is_none() {
                errors.add(f.$name, "Enter a number on an allowed step.");
            }
        };
    }
    check!(last, LAST);
    check!(single, SINGLE);
    check!(double, DOUBLE);
    check!(below, BELOW);
    check!(above, ABOVE);
    check!(only, ONLY);
    check!(aligned, ALIGNED);
    check!(tiny, TINY);
    check!(ordinary, ORDINARY);
    check!(gauge, GAUGE);
    check!(portion, PORTION);
    check!(capacity, CAPACITY);
    check!(inside, CAPACITY);
    check!(zero_base, ZERO_BASE);
    check!(offset_base, OFFSET_BASE);
    if errors.is_empty() { document(&req) } else { req.invalid(&errors, html! {}, || async { document(&req) }).await }
}

fn document(req: &Req) -> HtmlResult {
    let f = Inputs::FIELDS;
    req.page(html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"NumberField endpoints"</title>
                <Corten />
            </head>
            <body>
                <main>
                    <EndForm name={f.last} bounds={LAST} value={1_000_000.51.into()} />
                    <EndForm name={f.single} bounds={SINGLE} value={2_000_000.0.into()} />
                    <EndForm name={f.double} bounds={DOUBLE} value={0.01.into()} />
                    <EndForm name={f.below} bounds={BELOW} value={0.1.into()} />
                    <EndForm name={f.above} bounds={ABOVE} value={0.1.into()} />
                    <EndForm name={f.only} bounds={ONLY} value={0.0.into()} />
                    <EndForm name={f.aligned} bounds={ALIGNED} value={1_000_000.01.into()} />
                    <EndForm name={f.tiny} bounds={TINY} value={Entry::typed("1.0000000000000004")} />
                    <EndForm name={f.ordinary} bounds={ORDINARY} value={3.0.into()} />
                    <EndForm name={f.gauge} bounds={GAUGE} value={1_000_000.125.into()} />
                    <EndForm name={f.portion} bounds={PORTION} value={0.3.into()} />
                    <EndForm name={f.capacity} bounds={CAPACITY} value={10_000_000.0.into()} />
                    <EndForm name={f.inside} bounds={CAPACITY} value={9_999_998.0.into()} />
                    <EndForm name={f.zero_base} bounds={ZERO_BASE} value={335_545.10.into()} />
                    <EndForm name={f.offset_base} bounds={OFFSET_BASE} value={1_234_567.375.into()} />
                </main>
            </body>
        </html>
    })
}

#[component]
fn EndForm<T: Numeric>(name: FieldName<Entry<T>>, bounds: Bounds<T>, value: Entry<T>) -> impl Render {
    let id = EndCase(name.as_str());
    html! {
        <form method="post" action={NumberEnd}>
            <label for={&id}>{name.as_str()}</label>
            <NumberField
                field={&Number {
                    value: value.clone(),
                    attrs: &[("data-step-end", "0,10,1,2")],
                    ..Number::new(id, name, bounds, "Less", "More")
                }}
            />
            <button>"Submit"</button>
        </form>
    }
}

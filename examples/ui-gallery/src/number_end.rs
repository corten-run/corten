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
    fine: Entry<f64>,
    near: Entry<f64>,
    dense: Entry<f64>,
    undershoot: Entry<f64>,
    isolated_zero: Entry<f64>,
    tenths: Entry<f64>,
    eleven: Entry<f64>,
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
const FINE: Bounds<f64> = Bounds::new(0.0, 1e-9).step(2.9e-18);
const NEAR: Bounds<f64> = Bounds::new(0.0, 1.00000000001e-20).step(1e-21);
const DENSE: Bounds<f64> = Bounds::new(0.0, 1e-9).step(1.1e-24);
const UNDERSHOOT: Bounds<f64> = Bounds::new(0.0, 1.000000000000013e-11).step(1.1e-25);
const ISOLATED_ZERO: Bounds<f64> = Bounds::new(0.0, 1e-59).step(1e-20);
const TENTHS: Bounds<f64> = Bounds::new(0.0, 1.0).step(0.3);
const ELEVEN: Bounds<f64> = Bounds::new(0.0, 1e-18).step(9.090909090909091e-20);
const ORDINARY: Bounds<f64> = Bounds::new(0.0, 10.0).step(1.0);
const GAUGE: Bounds<f32> = Bounds::new(0.025, 2_000_000.0).step(0.12);
const PORTION: Bounds<f32> = Bounds::new(1e-12, 20.0).step(0.01);
const CAPACITY: Bounds<f32> = Bounds::new(0.5, 10_000_000.0).step(1.0);
const ZERO_BASE: Bounds<f32> = Bounds::new(0.0, 1_000_000.0).step(0.05);
const OFFSET_BASE: Bounds<f32> = Bounds::new(0.35, 2_000_000.0).step(1.0);

impl Inputs {
    fn examples() -> Self {
        Self {
            last: 1_000_000.51.into(),
            single: 2_000_000.0.into(),
            double: 0.01.into(),
            below: 0.1.into(),
            above: 0.1.into(),
            only: 0.0.into(),
            aligned: 1_000_000.01.into(),
            tiny: Entry::typed("1.0000000000000004"),
            fine: 9.999999994e-10.into(),
            near: 0.0.into(),
            dense: 9.999999999999977e-10.into(),
            undershoot: 1.000000000000001e-11.into(),
            isolated_zero: 0.0.into(),
            tenths: 0.0.into(),
            eleven: 0.0.into(),
            ordinary: 3.0.into(),
            gauge: (1_000_000.0_f32 + 0.125).into(),
            portion: 0.3.into(),
            capacity: 10_000_000.0.into(),
            inside: 9_999_998.0.into(),
            zero_base: 335_545.1.into(),
            offset_base: (1_234_567.0_f32 + 0.375).into(),
        }
    }
}

pub(super) async fn page(req: Req) -> HtmlResult {
    document(&req, &Inputs::examples(), &Errors::new())
}

pub(super) async fn accept(req: Req, Form(input): Form<Inputs>) -> HtmlResult {
    let f = Inputs::FIELDS;
    let mut errors = Errors::new();
    let mut shown = Inputs::examples();
    macro_rules! check {
        ($name:ident, $bounds:ident) => {
            if !input.$name.is_blank() {
                if $bounds.read(&input.$name).is_none() {
                    errors.add(f.$name, "Enter a number on an allowed step.");
                }
                shown.$name = input.$name;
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
    check!(fine, FINE);
    check!(near, NEAR);
    check!(dense, DENSE);
    check!(undershoot, UNDERSHOOT);
    check!(isolated_zero, ISOLATED_ZERO);
    check!(tenths, TENTHS);
    check!(eleven, ELEVEN);
    check!(ordinary, ORDINARY);
    check!(gauge, GAUGE);
    check!(portion, PORTION);
    check!(capacity, CAPACITY);
    check!(inside, CAPACITY);
    check!(zero_base, ZERO_BASE);
    check!(offset_base, OFFSET_BASE);
    if errors.is_empty() {
        document(&req, &shown, &errors)
    } else {
        req.invalid(&errors, html! {}, || async { document(&req, &shown, &errors) }).await
    }
}

fn document(req: &Req, values: &Inputs, errors: &Errors) -> HtmlResult {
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
                    <EndForm name={f.last} bounds={LAST} value={&values.last} errors={errors} />
                    <EndForm name={f.single} bounds={SINGLE} value={&values.single} errors={errors} />
                    <EndForm name={f.double} bounds={DOUBLE} value={&values.double} errors={errors} />
                    <EndForm name={f.below} bounds={BELOW} value={&values.below} errors={errors} />
                    <EndForm name={f.above} bounds={ABOVE} value={&values.above} errors={errors} />
                    <EndForm name={f.only} bounds={ONLY} value={&values.only} errors={errors} />
                    <EndForm name={f.aligned} bounds={ALIGNED} value={&values.aligned} errors={errors} />
                    <EndForm name={f.tiny} bounds={TINY} value={&values.tiny} errors={errors} />
                    <EndForm name={f.fine} bounds={FINE} value={&values.fine} errors={errors} />
                    <EndForm name={f.near} bounds={NEAR} value={&values.near} errors={errors} />
                    <EndForm name={f.dense} bounds={DENSE} value={&values.dense} errors={errors} />
                    <EndForm name={f.undershoot} bounds={UNDERSHOOT} value={&values.undershoot} errors={errors} />
                    <EndForm name={f.isolated_zero} bounds={ISOLATED_ZERO} value={&values.isolated_zero} errors={errors} />
                    <EndForm name={f.tenths} bounds={TENTHS} value={&values.tenths} errors={errors} />
                    <EndForm name={f.eleven} bounds={ELEVEN} value={&values.eleven} errors={errors} />
                    <EndForm name={f.ordinary} bounds={ORDINARY} value={&values.ordinary} errors={errors} />
                    <EndForm name={f.gauge} bounds={GAUGE} value={&values.gauge} errors={errors} />
                    <EndForm name={f.portion} bounds={PORTION} value={&values.portion} errors={errors} />
                    <EndForm name={f.capacity} bounds={CAPACITY} value={&values.capacity} errors={errors} />
                    <EndForm name={f.inside} bounds={CAPACITY} value={&values.inside} errors={errors} />
                    <EndForm name={f.zero_base} bounds={ZERO_BASE} value={&values.zero_base} errors={errors} />
                    <EndForm name={f.offset_base} bounds={OFFSET_BASE} value={&values.offset_base} errors={errors} />
                </main>
            </body>
        </html>
    })
}

#[component]
fn EndForm<'a, T: Numeric>(name: FieldName<Entry<T>>, bounds: Bounds<T>, value: &'a Entry<T>, errors: &'a Errors) -> impl Render {
    fn input_attrs(invalid: bool, aria: &dyn corten::view::Attrs) -> &dyn corten::view::Attrs {
        if invalid { aria } else { &[("data-step-end", "0,10,1,2")] }
    }
    let id = EndCase(name.as_str());
    let e = errors.within(id);
    html! {
        <form id={id} method="post" action={NumberEnd}>
            <label for={e.id(name)}>{name.as_str()}</label>
            <NumberField
                field={&Number {
                    value: value.clone(),
                    attrs: input_attrs(errors.has(name), &e.aria(name)),
                    ..Number::new(e.id(name), name, bounds, "Less", "More")
                }}
            />
            {e.message(name)}
            <button>"Submit"</button>
        </form>
    }
}

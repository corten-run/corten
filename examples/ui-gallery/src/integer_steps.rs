//! A stepped number form for the browser smoke: ordinary and wide integers, and decimals.
use corten::{FieldName, Href, form::Numeric, http::StatusCode, prelude::*};
use corten_ui::{Number, NumberField};

use crate::app::url::{IntegerGrid, NumberGrid};

#[derive(Fields)]
pub(super) struct Values {
    copies: Entry<u32>,
    serial: Entry<i64>,
    volume: Entry<f64>,
    near: Entry<f64>,
    fine: Entry<f64>,
    rounded: Entry<f64>,
    below: Entry<f64>,
    walk: Entry<f64>,
    native: Entry<f64>,
    further: Entry<f64>,
}

#[derive(Id)]
struct CopiesId;
#[derive(Id)]
struct SerialId;
#[derive(Id)]
struct VolumeId;
#[derive(Id)]
struct NearId;
#[derive(Id)]
struct FineStepId;
#[derive(Id)]
struct RoundedCapId;
#[derive(Id)]
struct BelowCapId;
#[derive(Id)]
struct WalkId;
#[derive(Id)]
struct NativeTinyId;
#[derive(Id)]
struct FurtherFineId;

const COPIES: Bounds<u32> = Bounds::new(0, 100_000_001).step(100_000_000);
const SERIAL: Bounds<i64> = Bounds::new(18_014_398_509_481_990, 18_014_398_509_481_995).step(3);
const VOLUME: Bounds<f64> = Bounds::new(0.25, 0.9).step(0.5);
const NEAR: Bounds<f64> = Bounds::new(0.0, 0.3000000001).step(0.1);
const FINE: Bounds<f64> = Bounds::new(0.0, 1e-9).step(2.9e-18);
const ALIAS_STEP: f64 = 1.0000000000000003e-18;
const ROUNDED_CAP: Bounds<f64> = Bounds::new(0.0, 2.0000000000000005e-18).step(ALIAS_STEP);
const BELOW_CAP: Bounds<f64> = Bounds::new(0.0, 2e-18).step(ALIAS_STEP);
const WALK: Bounds<f64> = Bounds::new(0.0, 1e-16).step(ALIAS_STEP);
const NATIVE: Bounds<f64> = Bounds::new(0.0, 9e-17).step(1e-18);
const FURTHER: Bounds<f64> = Bounds::new(0.0, 1e-8).step(2.91e-17);

pub(super) async fn page(req: Req) -> HtmlResult {
    let f = Values::FIELDS;
    let copies = Number {
        required: true,
        value: COPIES.min().into(),
        ..Number::new(CopiesId, f.copies, COPIES, "Fewer copies", "More copies")
    };
    let serial = Number {
        required: true,
        value: SERIAL.min().into(),
        ..Number::new(SerialId, f.serial, SERIAL, "Previous serial", "Next serial")
    };
    let volume = Number {
        required: true,
        value: VOLUME.min().into(),
        ..Number::new(VolumeId, f.volume, VOLUME, "Less volume", "More volume")
    };
    let near = Number {
        required: true,
        value: NEAR.min().into(),
        ..Number::new(NearId, f.near, NEAR, "Lower near-cap value", "Raise near-cap value")
    };
    let fine = Number {
        required: true,
        value: 0.0.into(),
        ..Number::new(FineStepId, f.fine, FINE, "Lower fine-grid value", "Raise fine-grid value")
    };
    let rounded = Number {
        value: 0.0.into(),
        ..Number::new(RoundedCapId, f.rounded, ROUNDED_CAP, "Lower rounded cap", "Raise rounded cap")
    };
    let below = Number { value: 0.0.into(), ..Number::new(BelowCapId, f.below, BELOW_CAP, "Lower below cap", "Raise below cap") };
    let walk = Number { value: 0.0.into(), ..Number::new(WalkId, f.walk, WALK, "Previous fine step", "Next fine step") };
    let native = Number {
        value: 0.0.into(),
        ..Number::new(NativeTinyId, f.native, NATIVE, "Lower native tiny value", "Raise native tiny value")
    };
    let further = Number {
        value: 0.0.into(),
        ..Number::new(FurtherFineId, f.further, FURTHER, "Lower further fine value", "Raise further fine value")
    };
    req.page(html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Stepped numbers"</title>
                <Corten />
            </head>
            <body>
                <main>
                    <form method="post" action={crate::app::url::IntegerSteps}>
                        <label for={CopiesId}>"Copies"</label>
                        <NumberField field={&copies} />
                        <label for={SerialId}>"Serial"</label>
                        <NumberField field={&serial} />
                        <label for={VolumeId}>"Volume"</label>
                        <NumberField field={&volume} />
                        <label for={NearId}>"Near-cap value"</label>
                        <NumberField field={&near} />
                        <label for={FineStepId}>"Fine-grid value"</label>
                        <NumberField field={&fine} />
                        <label for={RoundedCapId}>"Rounded cap"</label>
                        <NumberField field={&rounded} />
                        <label for={BelowCapId}>"Below cap"</label>
                        <NumberField field={&below} />
                        <label for={WalkId}>"Fine walk"</label>
                        <NumberField field={&walk} />
                        <label for={NativeTinyId}>"Native tiny grid"</label>
                        <NumberField field={&native} />
                        <label for={FurtherFineId}>"Further fine grid"</label>
                        <NumberField field={&further} />
                        <button>"Submit"</button>
                    </form>
                </main>
            </body>
        </html>
    })
}

pub(super) async fn submit(Form(values): Form<Values>) -> Result<String, corten::Error> {
    let submitted = (
        COPIES.read(&values.copies),
        SERIAL.read(&values.serial),
        VOLUME.read(&values.volume),
        NEAR.read(&values.near),
        FINE.read(&values.fine),
        ROUNDED_CAP.read(&values.rounded),
        BELOW_CAP.read(&values.below),
        WALK.read(&values.walk),
        NATIVE.read(&values.native),
        FURTHER.read(&values.further),
    );
    match submitted {
        (
            Some(copies),
            Some(serial),
            Some(volume),
            Some(near),
            Some(fine),
            Some(rounded),
            Some(below),
            Some(walk),
            Some(native),
            Some(further),
        ) => Ok(format!("{copies} {serial} {volume} {near} {fine} {rounded} {below} {walk} {native} {further}")),
        _ => Err(corten::Error::new("Not on the step grid").with_status(StatusCode::UNPROCESSABLE_ENTITY)),
    }
}

#[derive(Fields)]
pub(super) struct GridValue {
    value: Entry<f64>,
}

#[derive(Fields)]
pub(super) struct IntegerGridValue {
    value: Entry<i64>,
}

#[derive(Id)]
struct GridId;

fn invalid_grid() -> corten::Error {
    corten::Error::new("Invalid grid").with_status(StatusCode::BAD_REQUEST)
}

fn grid_bounds(min: &str, max: &str, step: &str) -> Result<Bounds<f64>, corten::Error> {
    let numbers = [min, max, step].map(|text| text.parse::<f64>().ok().filter(|n| n.is_finite()));
    if let [Some(min), Some(max), Some(step)] = numbers
        && min <= max
        && step > 0.0
    {
        return Ok(Bounds::new(min, max).step(step));
    }
    Err(invalid_grid())
}

fn integer_bounds(min: &str, max: &str, step: &str) -> Result<Bounds<i64>, corten::Error> {
    let numbers = [min, max, step].map(|text| text.parse::<i64>().ok());
    if let [Some(min), Some(max), Some(step)] = numbers
        && min <= max
        && step > 0
    {
        return Ok(Bounds::new(min, max).step(step));
    }
    Err(invalid_grid())
}

pub(super) async fn grid(req: Req, Params(at): Params<NumberGrid<'_>>) -> HtmlResult {
    let route = NumberGrid { min: &at.min, max: &at.max, step: &at.step };
    let bounds = grid_bounds(route.min, route.max, route.step)?;
    grid_page(req, &route, GridValue::FIELDS.value, bounds)
}

pub(super) async fn integer_grid(req: Req, Params(at): Params<IntegerGrid<'_>>) -> HtmlResult {
    let route = IntegerGrid { min: &at.min, max: &at.max, step: &at.step };
    let bounds = integer_bounds(route.min, route.max, route.step)?;
    grid_page(req, &route, IntegerGridValue::FIELDS.value, bounds)
}

fn grid_page<T: Numeric>(req: Req, action: &dyn Href, name: FieldName<Entry<T>>, bounds: Bounds<T>) -> HtmlResult {
    if !bounds.holds(bounds.min()) {
        return Err(corten::Error::new("Cannot verify the grid minimum").with_status(StatusCode::BAD_REQUEST));
    }
    let field = Number {
        required: true,
        value: bounds.min().into(),
        ..Number::new(GridId, name, bounds, "Lower grid value", "Raise grid value")
    };
    req.page(html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Number grid"</title>
                <Corten />
            </head>
            <body>
                <main>
                    <form method="post" action={action}>
                        <label for={GridId}>"Grid value"</label>
                        <NumberField field={&field} />
                        <button>"Submit"</button>
                    </form>
                </main>
            </body>
        </html>
    })
}

pub(super) async fn submit_grid(
    Params(at): Params<NumberGrid<'_>>,
    Form(form): Form<GridValue>,
) -> Result<String, corten::Error> {
    grid_reply(grid_bounds(&at.min, &at.max, &at.step)?, &form.value)
}

pub(super) async fn submit_integer_grid(
    Params(at): Params<IntegerGrid<'_>>,
    Form(form): Form<IntegerGridValue>,
) -> Result<String, corten::Error> {
    grid_reply(integer_bounds(&at.min, &at.max, &at.step)?, &form.value)
}

fn grid_reply<T: Numeric + std::fmt::LowerExp>(bounds: Bounds<T>, value: &Entry<T>) -> Result<String, corten::Error> {
    bounds
        .read(value)
        .map(|value| format!("{value:e}"))
        .ok_or_else(|| corten::Error::new("Not on the step grid").with_status(StatusCode::UNPROCESSABLE_ENTITY))
}

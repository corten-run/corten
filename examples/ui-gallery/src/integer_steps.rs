//! A stepped number form for the browser smoke: ordinary and wide integers, and a decimal.
use corten::{FieldName, Href, form::Numeric, http::StatusCode, prelude::*};
use corten_ui::{Number, NumberField};

use crate::app::url::{IntegerGrid, NumberGrid};

#[derive(Fields)]
pub(super) struct Values {
    copies: Entry<u32>,
    serial: Entry<i64>,
    volume: Entry<f64>,
    near: Entry<f64>,
}

#[derive(Id)]
struct CopiesId;
#[derive(Id)]
struct SerialId;
#[derive(Id)]
struct VolumeId;
#[derive(Id)]
struct NearId;

const COPIES: Bounds<u32> = Bounds::new(0, 100_000_001).step(100_000_000);
const SERIAL: Bounds<i64> = Bounds::new(18_014_398_509_481_990, 18_014_398_509_481_995).step(3);
const VOLUME: Bounds<f64> = Bounds::new(0.25, 0.9).step(0.5);
const NEAR: Bounds<f64> = Bounds::new(0.0, 0.3000000001).step(0.1);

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
                        <button>"Submit"</button>
                    </form>
                </main>
            </body>
        </html>
    })
}

pub(super) async fn submit(Form(values): Form<Values>) -> Result<String, corten::Error> {
    match (COPIES.read(&values.copies), SERIAL.read(&values.serial), VOLUME.read(&values.volume), NEAR.read(&values.near)) {
        (Some(copies), Some(serial), Some(volume), Some(near)) => Ok(format!("{copies} {serial} {volume} {near}")),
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

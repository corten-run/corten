//! A stepped number form for the browser smoke: ordinary and wide integers, and decimals.
use corten::{http::StatusCode, prelude::*};
use corten_ui::{Number, NumberField};

#[derive(Fields)]
pub(super) struct Values {
    copies: Entry<u32>,
    serial: Entry<i64>,
    volume: Entry<f64>,
    near: Entry<f64>,
    fine: Entry<f64>,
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

const COPIES: Bounds<u32> = Bounds::new(0, 100_000_001).step(100_000_000);
const SERIAL: Bounds<i64> = Bounds::new(18_014_398_509_481_990, 18_014_398_509_481_995).step(3);
const VOLUME: Bounds<f64> = Bounds::new(0.25, 0.9).step(0.5);
const NEAR: Bounds<f64> = Bounds::new(0.0, 0.3000000001).step(0.1);
const FINE: Bounds<f64> = Bounds::new(0.0, 1e-9).step(2.9e-18);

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
    );
    match submitted {
        (Some(copies), Some(serial), Some(volume), Some(near), Some(fine)) => {
            Ok(format!("{copies} {serial} {volume} {near} {fine}"))
        }
        _ => Err(corten::Error::new("Not on the step grid").with_status(StatusCode::UNPROCESSABLE_ENTITY)),
    }
}

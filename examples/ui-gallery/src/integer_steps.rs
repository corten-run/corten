//! A stepped integer form for the browser smoke: one in Number's safe range and one outside it.
use corten::{http::StatusCode, prelude::*};
use corten_ui::{Number, NumberField};

#[derive(Fields)]
pub(super) struct Values {
    copies: Entry<u32>,
    serial: Entry<i64>,
}

#[derive(Id)]
struct CopiesId;
#[derive(Id)]
struct SerialId;

const COPIES: Bounds<u32> = Bounds::new(0, 100_000_001).step(100_000_000);
const SERIAL: Bounds<i64> = Bounds::new(18_014_398_509_481_990, 18_014_398_509_481_995).step(3);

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
    req.page(html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Stepped integers"</title>
                <Corten />
            </head>
            <body>
                <main>
                    <form method="post" action={crate::app::url::IntegerSteps}>
                        <label for={CopiesId}>"Copies"</label>
                        <NumberField field={&copies} />
                        <label for={SerialId}>"Serial"</label>
                        <NumberField field={&serial} />
                        <button>"Submit"</button>
                    </form>
                </main>
            </body>
        </html>
    })
}

pub(super) async fn submit(Form(values): Form<Values>) -> Result<String, corten::Error> {
    match (COPIES.read(&values.copies), SERIAL.read(&values.serial)) {
        (Some(copies), Some(serial)) => Ok(format!("{copies} {serial}")),
        _ => Err(corten::Error::new("Not on the integer grid").with_status(StatusCode::UNPROCESSABLE_ENTITY)),
    }
}

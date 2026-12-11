//! A native form for smoke testing stepped float prefills through the typed handler.
use corten::{http::StatusCode, prelude::*};
use corten_ui::{Number, NumberField};

#[derive(Fields)]
pub(super) struct Values {
    measure: Entry<f64>,
    gauge: Entry<f32>,
    wide: Entry<f64>,
    fine: Entry<f64>,
    zero_grid: Entry<f32>,
    sparse_grid: Entry<f32>,
    upper_raw: Entry<f32>,
    upper_widget: Entry<f32>,
    below_zero_raw: Entry<f32>,
    below_zero_widget: Entry<f32>,
}

#[derive(Id)]
struct MeasureId;
#[derive(Id)]
struct GaugeId;
#[derive(Id)]
struct WideId;
#[derive(Id)]
struct FineId;
#[derive(Id)]
struct PreciseId;
#[derive(Id)]
struct NearTwoId;
#[derive(Id)]
struct ZeroGridId;
#[derive(Id)]
struct SparseGridId;
#[derive(Id)]
struct UpperRawId;
#[derive(Id)]
struct UpperWidgetId;
#[derive(Id)]
struct BelowZeroRawId;
#[derive(Id)]
struct BelowZeroWidgetId;

const MEASURE: Bounds<f64> = Bounds::new(0.5, 10.0).step(1.0);
const GAUGE: Bounds<f32> = Bounds::new(0.025, 2e6).step(0.12);
const WIDE: Bounds<f64> = Bounds::new(-5e-19, 2.0).step(1e-11);
const FINE: Bounds<f64> = Bounds::new(1e-18, 2.0).step(1e-17);
const PRECISE: Bounds<f64> = Bounds::new(1e-19, 2.0).step(1e-18);
const NEAR_TWO: Bounds<f64> = Bounds::new(1.0000000000000002, 10.0).step(1.0);
const ZERO_GRID: Bounds<f32> = Bounds::new(0.0, 1_000_000.0).step(0.05);
const SPARSE_GRID: Bounds<f32> = Bounds::new(0.35, 2_000_000.0).step(1.0);
const UPPER: Bounds<f32> = Bounds::new(0.25, 1_000_000.44).step(0.1);
const BELOW_ZERO: Bounds<f32> = Bounds::new(-1_010_000.25, -1_000_000.56).step(0.1);
const MEASURE_VALUE: f64 = 1.5;
const GAUGE_VALUE: f32 = 1_000_000.0 + 0.125;
const WIDE_VALUE: f64 = 1.0;
const FINE_VALUE: f64 = 11e-18;
const ZERO_GRID_VALUE: f32 = 335_545.0 + 0.09375;
const SPARSE_GRID_VALUE: f32 = 1_234_567.0 + 0.375;

pub(super) async fn page(req: Req) -> HtmlResult {
    let f = Values::FIELDS;
    let measure =
        Number { value: MEASURE_VALUE.into(), ..Number::new(MeasureId, f.measure, MEASURE, "Less measure", "More measure") };
    let gauge = Number { value: GAUGE_VALUE.into(), ..Number::new(GaugeId, f.gauge, GAUGE, "Lower gauge", "Raise gauge") };
    let wide = Number { value: WIDE_VALUE.into(), ..Number::new(WideId, f.wide, WIDE, "Lower wide", "Raise wide") };
    let fine = Number { value: FINE_VALUE.into(), ..Number::new(FineId, f.fine, FINE, "Lower fine", "Raise fine") };
    let precise = Number {
        value: 0.009007199254740991.into(),
        ..Number::new(PreciseId, f.wide, PRECISE, "Lower precise", "Raise precise")
    };
    let near_two = Number { value: 2.0.into(), ..Number::new(NearTwoId, f.wide, NEAR_TWO, "Lower near two", "Raise near two") };
    let zero = Number {
        value: ZERO_GRID_VALUE.into(),
        ..Number::new(ZeroGridId, f.zero_grid, ZERO_GRID, "Lower zero grid", "Raise zero grid")
    };
    let sparse = Number {
        value: SPARSE_GRID_VALUE.into(),
        ..Number::new(SparseGridId, f.sparse_grid, SPARSE_GRID, "Lower sparse grid", "Raise sparse grid")
    };
    let upper = Number {
        value: UPPER.max().into(),
        ..Number::new(UpperWidgetId, f.upper_widget, UPPER, "Lower positive value", "Raise positive value")
    };
    let below_zero = Number {
        value: BELOW_ZERO.max().into(),
        ..Number::new(BelowZeroWidgetId, f.below_zero_widget, BELOW_ZERO, "Lower negative value", "Raise negative value")
    };
    let upper_max = Entry::from(UPPER.max());
    let below_zero_max = Entry::from(BELOW_ZERO.max());
    req.page(html! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <title>"Stepped float prefills"</title>
                <Corten />
            </head>
            <body>
                <main>
                    <form method="post" action={crate::app::url::NumberPrefills}>
                        <label for={MeasureId}>"Measure"</label>
                        <NumberField field={&measure} />
                        <label for={GaugeId}>"Gauge"</label>
                        <NumberField field={&gauge} />
                        <label for={WideId}>"Wide grid"</label>
                        <NumberField field={&wide} />
                        <label for={FineId}>"Fine grid"</label>
                        <NumberField field={&fine} />
                        <label for={ZeroGridId}>"Zero minimum"</label>
                        <NumberField field={&zero} />
                        <label for={SparseGridId}>"Sparse grid"</label>
                        <NumberField field={&sparse} />
                        <label for={UpperRawId}>"Positive maximum, raw"</label>
                        <input type="number" id={UpperRawId} name={f.upper_raw} value={UPPER.input_value(&upper_max)} {..UPPER}>
                        <label for={UpperWidgetId}>"Positive maximum, widget"</label>
                        <NumberField field={&upper} />
                        <label for={BelowZeroRawId}>"Negative maximum, raw"</label>
                        <input
                            type="number"
                            id={BelowZeroRawId}
                            name={f.below_zero_raw}
                            value={BELOW_ZERO.input_value(&below_zero_max)}
                            {..BELOW_ZERO}
                        >
                        <label for={BelowZeroWidgetId}>"Negative maximum, widget"</label>
                        <NumberField field={&below_zero} />
                        <button>"Submit"</button>
                    </form>
                    <label for={PreciseId}>"Precise grid"</label>
                    <NumberField field={&precise} />
                    <label for={NearTwoId}>"Near two"</label>
                    <NumberField field={&near_two} />
                </main>
            </body>
        </html>
    })
}

pub(super) async fn submit(Form(values): Form<Values>) -> Result<&'static str, corten::Error> {
    if MEASURE.read(&values.measure).is_some_and(|v| v.to_bits() == MEASURE_VALUE.to_bits())
        && GAUGE.read(&values.gauge).is_some_and(|v| v.to_bits() == GAUGE_VALUE.to_bits())
        && WIDE.read(&values.wide).is_some_and(|v| v.to_bits() == WIDE_VALUE.to_bits())
        && FINE.read(&values.fine).is_some_and(|v| v.to_bits() == FINE_VALUE.to_bits())
        && ZERO_GRID.read(&values.zero_grid).is_some_and(|v| v.to_bits() == ZERO_GRID_VALUE.to_bits())
        && SPARSE_GRID.read(&values.sparse_grid).is_some_and(|v| v.to_bits() == SPARSE_GRID_VALUE.to_bits())
        && UPPER.read(&values.upper_raw) == Some(UPPER.max())
        && UPPER.read(&values.upper_widget) == Some(UPPER.max())
        && BELOW_ZERO.read(&values.below_zero_raw) == Some(BELOW_ZERO.max())
        && BELOW_ZERO.read(&values.below_zero_widget) == Some(BELOW_ZERO.max())
    {
        Ok("Stored values submitted")
    } else {
        Err(corten::Error::new("Expected all stored values").with_status(StatusCode::UNPROCESSABLE_ENTITY))
    }
}

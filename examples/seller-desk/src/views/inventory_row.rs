use corten::prelude::*;

use super::{ArchiveFormId, PriceCell};
use crate::app::ArchiveInput;

/// A row's id, `row-{item id}`: the archive patch removes rows by it.
#[derive(Id)]
pub struct RowId<'a>(pub &'a str);

/// One item. `view` makes `InventoryRow` in `corten/views`, whose holes the grid's script writes
/// by name: `selected` (the checkbox and the row's mark), `hidden` (the filter), `name` and `set`
/// (the filter and the sort), `qty` and `sold_out` (the live levels). `selected` and `hidden` are
/// screen state, `#[local]`: they live on the row's element and are not part of an item's data.
/// Its key, the item's id, is also the price cell's and the row id the archive patch removes, so
/// the server makes the rows and scripts find them by key (`rows(body, InventoryRow).get(id)`).
/// `select` is the grid's ref: its one click handler on the table body gets the checkbox.
#[component(view)]
pub fn InventoryRow<'a>(
    id: &'a str,
    name: &'a str,
    set: &'a str,
    condition: &'a str,
    qty: u32,
    sold_out: bool,
    price_cents: u32,
    refused: Option<&'a PriceCell<'a>>,
    #[local] selected: bool,
    #[local] hidden: bool,
    select: Ref<el::HTMLInputElement>,
) -> impl Render {
    html! {
        <tr key={id} id={RowId(id)} data-selected={selected} data-sold-out={sold_out} hidden={hidden}>
            <td>
                <input
                    ref={select}
                    type="checkbox"
                    name={ArchiveInput::FIELDS.ids}
                    value={id}
                    form={ArchiveFormId}
                    checked={selected}
                    aria-label={name}
                >
            </td>
            <td>
                <span>{name}</span>
                // The set and the condition again, shown on a phone only, where their columns
                // step out.
                <small><span>{set}</span>" · "<span>{condition}</span></small>
            </td>
            <td>{set}</td>
            <td>{condition}</td>
            <td>{qty}</td>
            <td>
                <PriceCell
                    id={id}
                    cents={if refused.is_some() { None } else { Some(price_cents) }}
                    typed={refused.map_or("", |cell| cell.typed)}
                    errors={refused.map_or(&Errors::new(), |cell| cell.errors)}
                />
            </td>
        </tr>
    }
}

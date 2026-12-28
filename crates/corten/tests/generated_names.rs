//! The code the macros write names its own generic parameters and items beside an app's. Each type,
//! module, constant and lifetime here has a name the macros once used, and is the app's.

#![cfg(feature = "json")]
#![allow(non_camel_case_types)]
// `Word` has a bound that holds for every type.
#![allow(trivial_bounds)]

use std::collections::BTreeMap;

use corten::{
    form::{FieldName, Group, Names, Root, Row, RowGroup},
    FromJson, ToJson,
};
use serde::{Deserialize, Deserializer};

/// Types with names `Deserialize` impls give their own. Each is read by an impl written here: serde's
/// derive has some of these names too.
macro_rules! kinds {
    ($($name:ident)*) => {$(
        #[derive(Debug, PartialEq)]
        pub struct $name(u8);

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                u8::deserialize(deserializer).map($name)
            }
        }
    )*};
}
kinds! { __A __D __E __At __Field __FieldVisitor __Visitor }

const FIELDS: usize = 2;

mod _serde {
    #[derive(Debug, PartialEq, serde::Deserialize)]
    pub struct Kind(pub u8);
}

#[derive(Debug, PartialEq, corten::Fields)]
struct Form {
    a: __A,
    d: __D,
    field: __Field,
    field_visitor: __FieldVisitor,
    visitor: __Visitor,
    list: [u8; FIELDS],
    path: _serde::Kind,
}

#[test]
fn a_form_field_is_of_the_app_s_type() {
    let form = Form {
        a: __A(1),
        d: __D(2),
        field: __Field(3),
        field_visitor: __FieldVisitor(4),
        visitor: __Visitor(5),
        list: [6, 7],
        path: _serde::Kind(8),
    };
    let object = r#"{"a":1,"d":2,"field":3,"field_visitor":4,"visitor":5,"list":[6,7],"path":8}"#;
    assert_eq!(serde_json::from_str::<Form>(object).unwrap(), form);
    assert_eq!(serde_json::from_str::<Form>("[1,2,3,4,5,[6,7],8]").unwrap(), form);
}

#[derive(Debug, PartialEq, FromJson)]
struct Only(__E);

#[derive(Debug, PartialEq, FromJson)]
struct Pair(__A, __D);

#[test]
fn a_tuple_s_field_is_of_the_app_s_type() {
    assert_eq!(serde_json::from_str::<Only>("1").unwrap(), Only(__E(1)));
    assert_eq!(serde_json::from_str::<Pair>("[1,2]").unwrap(), Pair(__A(1), __D(2)));
}

const MARK: usize = 2;

/// The JSON Schema code has a name for a module of its own (feature `types`).
mod __s {
    #[derive(Debug, PartialEq, corten::FromJson, corten::ToJson)]
    pub struct Kind(pub u8);
}

#[derive(ToJson)]
struct Written {
    list: [u8; MARK],
    path: __s::Kind,
}

#[test]
fn a_written_field_is_of_the_app_s_type() {
    let written = Written { list: [1, 2], path: __s::Kind(3) };
    assert_eq!(corten::json::to_vec(&written), br#"{"list":[1,2],"path":3}"#);
}

#[derive(Debug, PartialEq, FromJson)]
struct Read {
    path: __s::Kind,
}

#[derive(Debug, PartialEq, corten::Fields)]
struct Sent {
    path: __s::Kind,
}

#[test]
fn a_described_field_is_of_the_app_s_type() {
    assert_eq!(serde_json::from_str::<Read>(r#"{"path":1}"#).unwrap(), Read { path: __s::Kind(1) });
    assert_eq!(corten::form::from_bytes::<Sent>(b"path=2").unwrap(), Sent { path: __s::Kind(2) });
}

const VARIANTS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, corten::UrlValue)]
enum Word
where
    [u8; VARIANTS]: Sized,
{
    Open,
    Shut,
}

#[test]
fn an_enum_s_bound_names_the_app_s_constant() {
    assert_eq!(serde_json::from_str::<[Word; 2]>(r#"["Open","Shut"]"#).unwrap(), [Word::Open, Word::Shut]);
}

mod word {
    #[derive(Clone, Copy, Debug, PartialEq, corten::UrlValue)]
    pub enum __A {
        Open,
    }
}

#[test]
fn an_enum_is_the_app_s() {
    assert_eq!(serde_json::from_str::<word::__A>(r#""Open""#).unwrap(), word::__A::Open);
}

#[derive(Debug, PartialEq, corten::Fields)]
struct Line {
    kind: __At,
}

#[derive(Debug, corten::Fields)]
struct Order {
    #[fields(rows)]
    #[serde(default)]
    lines: BTreeMap<u32, Line>,
}

#[test]
fn a_row_s_field_name_is_of_the_app_s_type() {
    let key = 3;
    let name: FieldName<__At, Row<'_, Root>> = Order::FIELDS.lines.at(&key).kind;
    assert_eq!(name.to_string(), "lines[3].kind");
    let order: Order = corten::form::from_bytes(b"lines[3].kind=4").unwrap();
    assert_eq!(order.lines[&3], Line { kind: __At(4) });
}

#[derive(Debug, PartialEq, corten::Fields)]
struct Borrowed<'k> {
    word: &'k str,
}

#[test]
fn a_form_s_lifetime_is_the_app_s() {
    assert_eq!(serde_json::from_str::<Borrowed<'_>>(r#"{"word":"a"}"#).unwrap(), Borrowed { word: "a" });
}

/// Forms, a component and a type of the app's that have the names one form's derive could make up for
/// another's: each compiles in one module, and each form's names are its own.
mod beside {
    use std::collections::BTreeMap;

    #[derive(Debug, corten::Fields)]
    pub struct Order {
        #[fields(group)]
        pub group: OrderGroup,
        #[fields(rows)]
        #[serde(default)]
        pub rows: BTreeMap<u32, OrderRow>,
        pub kind: OrderFields,
    }

    #[derive(Debug, corten::Fields)]
    pub struct OrderGroup {
        pub street: String,
    }

    #[derive(Debug, corten::Fields)]
    pub struct OrderRow {
        pub qty: u32,
        #[fields(group)]
        pub group: OrderGroup,
    }

    #[derive(Debug, corten::Fields)]
    pub struct OrderRowGroup {
        pub qty: u32,
    }

    #[derive(Debug, PartialEq, serde::Deserialize)]
    pub struct OrderFields(pub u8);

    #[corten::component]
    pub fn OrderRowFields() -> impl corten::Render {
        corten::html! { <input name={OrderRow::FIELDS.qty}> }
    }
}

#[test]
fn a_form_s_names_are_beside_any_item() {
    use beside::{Order, OrderGroup, OrderRow, OrderRowFields, OrderRowGroup};
    use corten::Render as _;

    let form: Names<Order> = Order::FIELDS;
    let group: Names<OrderGroup, Group> = form.group;
    let row: Names<OrderRow, Row<'_>> = form.rows.at(&7);
    let row_group: Names<OrderGroup, RowGroup<'_>> = row.group;
    let kind: FieldName<beside::OrderFields> = form.kind;
    assert_eq!(kind.as_str(), "kind");
    assert_eq!(group.street.to_string(), "group.street");
    assert_eq!(row.qty.to_string(), "rows[7].qty");
    assert_eq!(row_group.street.to_string(), "rows[7].group.street");
    assert_eq!(OrderRowGroup::FIELDS.qty.as_str(), "qty");
    assert_eq!(corten::html! { <OrderRowFields /> }.to_html(), r#"<input name="qty">"#);

    let order: Order = corten::form::from_bytes(b"group.street=a&rows[7].qty=2&rows[7].group.street=b&kind=3").unwrap();
    assert_eq!((order.group.street.as_str(), order.kind), ("a", beside::OrderFields(3)));
    assert_eq!((order.rows[&7].qty, order.rows[&7].group.street.as_str()), (2, "b"));
    let row_group: OrderRowGroup = corten::form::from_bytes(b"qty=4").unwrap();
    assert_eq!(row_group.qty, 4);
}

corten::script::script!(mod names = "generated_names.js");

type Input = corten::script::Ref<corten::script::el::HTMLInputElement>;

#[test]
fn a_script_s_group_is_named_as_the_script_names_it() {
    let sides = |group: names::A0<Input, Input>| (group.left, group.right);
    let _: fn(names::A0<Input, Input>) -> (Input, Input) = sides;
}

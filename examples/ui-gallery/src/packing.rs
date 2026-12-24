//! A list put in order: how the seller packs an order, by dragging a step or with its button.
//!
//! A move changes the page first, then posts the whole order with the version it was made from. The
//! answer is only that version and what to say, so it never redraws the list under the next move: one
//! made meanwhile waits for it and goes out with every move so far. A move made on an order that is no longer
//! the saved one is refused (409), and the saved one drawn. Without the script a button names the step and the server moves it.
use std::sync::{LazyLock, Mutex, PoisonError};

use corten::{Refusal, prelude::*};

use crate::app::{Msg, msg, packing_page, url};
use crate::ui::button::{Button, ButtonSize, ButtonVariant};

#[derive(Clone, Copy, PartialEq, Debug, UrlValue)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Check,
    Photograph,
    Sleeve,
    Box,
    Label,
}

impl Task {
    fn name(self, t: Msg) -> &'static str {
        match self {
            Task::Check => t.task_check(),
            Task::Photograph => t.task_photograph(),
            Task::Sleeve => t.task_sleeve(),
            Task::Box => t.task_box(),
            Task::Label => t.task_label(),
        }
    }
}

/// The saved order, and how many times it has changed.
#[derive(Clone)]
pub struct Order {
    tasks: Vec<Task>,
    version: u32,
}

/// A real app keeps it in its store and checks the version in the write.
static ORDER: LazyLock<Mutex<Order>> = LazyLock::new(|| {
    Mutex::new(Order { tasks: vec![Task::Check, Task::Photograph, Task::Sleeve, Task::Box, Task::Label], version: 0 })
});

impl Order {
    pub fn saved() -> Self {
        ORDER.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[derive(Fields)]
pub struct Reorder {
    /// The tasks as the page shows them.
    #[serde(default)]
    pub task: Vec<Task>,
    pub version: u32,
    /// The task the script moved on the page.
    pub moved: Option<Task>,
    /// The task whose button was pressed without the script, still to move.
    pub up: Option<Task>,
}

#[derive(Id)]
struct TasksId;
#[derive(Id)]
struct UpId(u8);
#[derive(Id)]
struct VersionId;
#[derive(Id)]
struct SaidId;

#[component(css, js)]
pub fn Tasks<'a>(t: Msg, order: &'a Order) -> impl Patch {
    let f = Reorder::FIELDS;
    let (form, row) = refs();
    html! {
        <form ref={form} id={TasksId} class={Tasks} method="post" action={url::Packing} autocomplete="off" data-patch>
            <Version version={order.version} />
            <input type="hidden" name={f.moved}>
            <ol>
                for &task in &order.tasks {
                    <li ref={row} tabindex="-1">
                        <span
                            class={Handle}
                            aria-hidden="true"
                            on:pointerdown={js::grab(event, target, row.closest())}
                            on:pointermove={js::drag(event, row.closest())}
                            on:pointercancel={js::cancel(event, row.closest())}
                            on:lostpointercapture={js::drop(event, row.closest(), form, f.moved)}
                        >
                            "⠿"
                        </span>
                        <input type="hidden" name={f.task} value={task}>
                        <span class={Name}>{task.name(t)}</span>
                        // The first row's does nothing, so the stylesheet hides it.
                        <button
                            id={UpId(task as u8)}
                            class={Button { variant: ButtonVariant::Ghost, size: ButtonSize::Icon }}
                            name={f.up}
                            value={task}
                            aria-label={t.move_up(task.name(t))}
                            on:click={js::raise(event, row.closest(), form, f.moved)}
                        >
                            "↑"
                        </button>
                    </li>
                }
            </ol>
        </form>
    }
}

#[component]
fn Version(version: u32) -> impl Patch {
    html! { <input id={VersionId} type="hidden" name={Reorder::FIELDS.version} value={version}> }
}

/// What the last move did, in the page's live region.
#[component(css)]
pub fn Said(text: &str) -> impl Patch {
    html! { <p id={SaidId} class={Said}>{text}</p> }
}

pub async fn show(req: Req) -> HtmlResult {
    packing_page(&req, &Order::saved(), "")
}

pub async fn reorder(req: Req, Form(form): Form<Reorder>) -> HtmlResult {
    let t: Msg = req.t();
    let (order, saved) = {
        let mut order = ORDER.lock().unwrap_or_else(PoisonError::into_inner);
        let saved = order.version == form.version;
        if saved {
            // A task the form does not name goes last.
            order.tasks.sort_by_key(|task| form.task.iter().position(|sent| sent == task).unwrap_or(usize::MAX));
            if let Some(at) = order.tasks.iter().position(|task| Some(*task) == form.up).filter(|at| *at > 0) {
                order.tasks.swap(at - 1, at);
            }
            order.version += 1;
        }
        (order.clone(), saved)
    };
    let order = &order;
    if !saved {
        let mut errors = Errors::new();
        errors.refuse(Refusal::Conflict, t.order_changed());
        let patch = html! {
            <Tasks t={t} order={order} />
            <Said text={t.order_changed()} />
        };
        return req.invalid(&errors, patch, || async { packing_page(&req, order, t.order_changed()) }).await;
    }
    let place = |moved| order.tasks.iter().position(|task| *task == moved).map(|at| (moved, at + 1));
    let said = &match form.up.or(form.moved).and_then(place) {
        Some((task, place)) => t.task_moved(msg::TaskMoved { task: task.name(t), place, count: order.tasks.len() }).to_string(),
        None => String::new(),
    };
    let patch = html! {
        // The page shows this order already, unless the script was not there to move the row.
        if form.up.is_some() { <Tasks t={t} order={order} /> } else { <Version version={order.version} /> }
        <Said text={said} />
    };
    req.patch_or(patch, || async { req.redirect_with_notice(&url::Packing, said) }).await
}

#[cfg(test)]
mod tests {
    use corten::http::StatusCode;

    use super::*;

    /// One test, since the order is the program's.
    #[tokio::test]
    async fn a_move_is_saved_from_the_order_it_was_made_on() {
        let (app, f) = (crate::app::app().test(), Reorder::FIELDS);
        let post = |tasks: &[Task], version: u32| {
            tasks.iter().fold(app.post(&url::Packing), |call, task| call.field(f.task, task)).field(f.version, version)
        };
        let [check, photograph, sleeve, close, label] = [Task::Check, Task::Photograph, Task::Sleeve, Task::Box, Task::Label];

        // The script's: the order as the page shows it. A task it does not name goes last.
        let moved = post(&[sleeve, check, photograph, label], 0).field(f.moved, sleeve).mode(Mode::Action).await;
        assert_eq!((moved.status(), Order::saved().tasks), (StatusCode::OK, vec![sleeve, check, photograph, label, close]));
        assert!(moved.text().contains("Sleeve the card is now 1 of 5."), "{}", moved.text());
        assert!(!moved.text().contains("<ol"), "the list is not drawn again: {}", moved.text());

        // A button without the script: the server moves the task, and one that is first stays.
        for tasks in [[sleeve, photograph, check, label, close], [photograph, sleeve, check, label, close]] {
            let order = Order::saved();
            post(&order.tasks, order.version).field(f.up, photograph).await;
            assert_eq!(Order::saved().tasks, tasks);
        }
        let order = Order::saved();
        post(&order.tasks, order.version).field(f.up, photograph).await;
        assert_eq!(Order::saved().tasks, order.tasks);

        // A page drawn before those moves changes nothing, and gets the order there is.
        let stale = post(&[check, photograph, sleeve, close, label], 0).field(f.moved, check).await;
        assert_eq!((stale.status(), Order::saved().tasks), (StatusCode::CONFLICT, order.tasks));
        assert!(stale.text().contains("<ol") && stale.text().contains("make your move again"), "{}", stale.text());
    }
}

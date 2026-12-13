//! The second half of a view's shape. All the values in this module are type witnesses;
//! none carries an argument, borrows a captured variable or inspects a rendered string.
use super::{__private::PatchShape, Part, Render};
use std::marker::PhantomData;

pub type Fact<T> = PhantomData<fn() -> T>;

pub trait Roots {
    const ONE: bool = false;
    const LOCAL: bool = false;
    const OWNER: Option<&'static str> = None;
}

impl Roots for () {}

// Handwritten renderers can only call the independent public render methods.
// They cannot draw a raw view that still needs a component's opening tag.
pub struct Independent;
impl Roots for Independent {}

// Keep the public one- and two-argument closures (and their exact F types).
// Only html! knows where to write a supplied root and returns a checked shape.
pub struct Marked<F>(pub(super) F);

pub trait Draw {
    type Proof: Roots;
    type Shape;
    fn draw(self, out: &mut String, root: Option<&'static str>);
}

impl<F: FnOnce(&mut String) -> S, S> Draw for F {
    type Proof = Independent;
    type Shape = S;
    fn draw(self, out: &mut String, _: Option<&'static str>) {
        self(out);
    }
}

impl<F: FnOnce(&mut String, Option<&'static str>) -> S, S: Roots> Draw for Marked<F> {
    type Proof = S;
    type Shape = S;
    fn draw(self, out: &mut String, root: Option<&'static str>) {
        (self.0)(out, root);
    }
}

pub trait DrawDocument {
    type Proof: Roots;
    fn draw(self, out: &mut String, part: Part, root: Option<&'static str>);
}

impl<F: FnOnce(&mut String, Part)> DrawDocument for F {
    type Proof = Independent;
    fn draw(self, out: &mut String, part: Part, _: Option<&'static str>) {
        self(out, part)
    }
}

impl<F: FnOnce(&mut String, Part, Option<&'static str>) -> S, S: Roots> DrawDocument for Marked<F> {
    type Proof = S;
    fn draw(self, out: &mut String, part: Part, root: Option<&'static str>) {
        (self.0)(out, part, root);
    }
}

impl<T: Roots> Roots for Fact<T> {
    const ONE: bool = T::ONE;
    const LOCAL: bool = T::LOCAL;
    const OWNER: Option<&'static str> = T::OWNER;
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

impl<L: Roots, R: Roots> Roots for (L, R) {
    const LOCAL: bool = L::LOCAL || R::LOCAL;
    const OWNER: Option<&'static str> = match (L::OWNER, R::OWNER) {
        (Some(a), Some(b)) => {
            assert!(same(a, b), "scope needs two different script owners: give each owner a stable root with refs()");
            Some(a)
        }
        (None, b) => b,
        (a, None) => a,
    };
}

// A shared call takes its scope from the component building the markup. A script with
// an unconditional home (refs or keep) has nothing left for a containing view to prove.
pub struct NeedsLocalRoot;
impl Roots for NeedsLocalRoot {
    const LOCAL: bool = true;
}

// Select the script home only for real scope arguments. In particular, the
// result types of two calls with ordinary arguments remain interchangeable.
pub trait Arguments {
    type Home<H: Roots>: Roots;
}
impl Arguments for () {
    type Home<H: Roots> = ();
}
impl Arguments for NeedsLocalRoot {
    type Home<H: Roots> = H;
}
impl<L: Arguments, R: Arguments> Arguments for (L, R) {
    type Home<H: Roots> = (L::Home<H>, R::Home<H>);
}

pub fn note<T: Roots>(_: &Fact<T>, _: T) {}

// An inline loan may become a dyn Render inside a prop (even inside a
// struct in a slice). Transfer its requirements before that coercion.
pub struct Lent<V>(V);
pub fn lend<V: Known + Render>(_: &Fact<V::Proof>, view: V) -> Lent<V> {
    Lent(view)
}
impl<V: Render> Render for Lent<V> {
    fn render(&self, out: &mut String) {
        self.0.__render_into(out, None)
    }
}
impl<V> Known for Lent<V> {
    type Proof = Independent;
}

pub struct Type<T: ?Sized>(PhantomData<fn(&T)>);
pub fn ty<T: ?Sized>(_: &T) -> Type<T> {
    Type(PhantomData)
}

pub trait Known {
    type Proof: Roots;
}

impl<T: Known> Type<T> {
    pub fn __demand(self) -> Fact<T::Proof> {
        PhantomData
    }
    pub fn __lent(self) -> Fact<T::Proof> {
        PhantomData
    }
}

impl<F: Draw> Known for super::Html<F> {
    type Proof = F::Proof;
}

impl<F: DrawDocument> Known for super::DocHtml<F> {
    type Proof = F::Proof;
}

impl<T: Known + ?Sized> Known for &T {
    type Proof = T::Proof;
}
impl<T: Known + ?Sized> Known for Box<T> {
    type Proof = T::Proof;
}
impl<T: Known + ?Sized> Known for std::rc::Rc<T> {
    type Proof = T::Proof;
}
impl<T: Known + ?Sized> Known for std::sync::Arc<T> {
    type Proof = T::Proof;
}
// A collection can have zero or many children, never a guaranteed opening tag.
impl<T: Known> Known for Option<T> {
    type Proof = (T::Proof, ());
}
impl<T: Known> Known for Vec<T> {
    type Proof = (T::Proof, ());
}
impl<T: Known> Known for [T] {
    type Proof = (T::Proof, ());
}
macro_rules! text {
    ($($t:ty),*) => { $(impl Known for $t { type Proof = (); })* }
}
text!(str, String, bool, char, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64, ());

// The static method on Render needs Self: Sized to keep Render dyn-compatible.
// Forward through pointers to sized (including opaque) views and through slices.
// A dyn coercion instantiates the independent render entry in its vtable, so
// unresolved requirements are rejected there, not forgotten at the use site.
pub trait Referent: Render {
    fn requirements() -> impl Roots;
}
impl<T: Render> Referent for T {
    fn requirements() -> impl Roots {
        T::__roots()
    }
}
impl<T: Render> Referent for [T] {
    fn requirements() -> impl Roots {
        (T::__roots(), ())
    }
}
macro_rules! independent {
    ($($t:ty),*) => { $(impl Referent for $t {
        fn requirements() -> impl Roots { Independent }
    })* }
}
macro_rules! objects {
    ($($t:path),*) => { $(
        independent!(dyn $t + '_, dyn $t + Send + '_, dyn $t + Sync + '_, dyn $t + Send + Sync + '_);
    )* }
}
independent!(str);
objects!(Render, super::Document, super::Patch);

pub trait ChildDemand {
    fn __demand(self) -> impl Roots;
    fn __lent(self);
}
impl<T: Referent + ?Sized> ChildDemand for Type<T> {
    fn __demand(self) -> impl Roots {
        T::requirements()
    }
    fn __lent(self) {
        const { check_lent(T::requirements) }
    }
}
const fn check_lent<R: Roots>(_: fn() -> R) {
    assert!(
        !R::LOCAL && R::OWNER.is_none(),
        "this lent view hides a scope requirement: build it before the surrounding html! or give its script owner a ref"
    );
}
pub trait TextDemand {
    fn __demand(&self);
    fn __lent(&self);
}
impl<T: ?Sized> TextDemand for Type<T> {
    fn __demand(&self) {}
    fn __lent(&self) {}
}

pub struct Shape<P, D, const ONE: bool>(pub P, pub D);
impl<P: PatchShape, D, const ONE: bool> PatchShape for Shape<P, D, ONE> {
    const CHECK_WHOLE: () = P::CHECK_WHOLE;
}
impl<P, D: Roots, const ONE: bool> Roots for Shape<P, D, ONE> {
    const ONE: bool = ONE;
    const LOCAL: bool = D::LOCAL;
    const OWNER: Option<&'static str> = D::OWNER;
}

// A lone component tag returns the component itself. Props and children have
// no enclosing element on which their caller could satisfy a requirement.
pub fn delegated<R: Roots>(_: R) {
    const {
        assert!(!R::LOCAL && R::OWNER.is_none(), "a handler passed through a lone component tag needs its caller's root: wrap the tag in an element or give the script owner a ref");
    }
}

// Check at monomorphization of an independent render, not when a concrete
// part is defined. Its owner can use the very same part through __render_into.
#[inline(always)]
pub fn independent<T: Render>() {
    const { check_independent(T::__roots) }
}

const fn check_independent<R: Roots>(_: fn() -> R) {
    assert!(!R::LOCAL, "a view that needs a local root cannot be rendered independently or erased: keep it typed inside a component or give it a component of its own");
    assert!(R::OWNER.is_none(), "a separately rendered part needs a stable script owner: give the owner a ref with refs() or render the part inside its owner");
}

pub trait Component {
    const NAME: &'static str;
    const FIXED: bool;
    const SCRIPT: bool;
    const BORROWS: bool;
    const DEMAND: Option<&'static str> = None;
}

// A component consumes its local demands. Only a part can pass a named demand out to
// its caller. A script owner must satisfy it on its own tag, not some enclosing scope.
pub struct PartOf<C>(pub Fact<C>);
impl<C: Component> Roots for PartOf<C> {
    const OWNER: Option<&'static str> = C::DEMAND;
}

pub const fn part_of<'a, C: 'a, R: Roots>(_: Writer<'a, C, R>) -> Option<&'static str> {
    R::OWNER
}

type Writer<'a, C, R> = fn(&'a C, &mut String, Option<&'static str>, Part) -> R;

const fn required<C: Component, R: Roots>() -> bool {
    let mut needed = C::FIXED || R::LOCAL;
    if let Some(owner) = R::OWNER {
        if C::SCRIPT && same(owner, C::NAME) {
            needed = true;
        } else {
            assert!(
                C::BORROWS,
                "this part needs its script owner's root: render it inside the owner or give the owner a ref with refs()"
            );
        }
    }
    assert!(
        !needed || R::ONE,
        "a component with refs, keep or a handler taking scope needs one root element: wrap its markup in one element"
    );
    needed
}

// Decide before constructing the view: a child may capture the current scope, and the
// opening tag is written before any handler is evaluated.
#[inline]
pub fn draw<'a, C: Component, R: Roots>(component: &'a C, out: &mut String, part: Part, write: Writer<'a, C, R>) {
    if const { required::<C, R>() } {
        crate::script::__private::scoped_into(C::NAME, out, |out| {
            write(component, out, Some(C::NAME), part);
        });
    } else {
        write(component, out, None, part);
    }
}

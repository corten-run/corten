//! The second half of a view's shape. All the values in this module are type witnesses;
//! none carries an argument, borrows a captured variable or inspects a rendered string.
use super::{Document, Part, Render, __private::PatchShape};
use std::marker::PhantomData;

pub type Fact<T> = PhantomData<fn() -> T>;

pub trait Roots: 'static {
    const ONE: bool = false;
    const LOCAL: bool = false;
    const OWNER: Option<&'static str> = None;
}

impl Roots for () {}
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
pub struct Local;
impl Roots for Local {
    const LOCAL: bool = true;
}

pub struct Call<A, H>(Fact<(A, H)>);
impl<A: Roots, H: Roots> Roots for Call<A, H> {
    const LOCAL: bool = A::LOCAL && H::LOCAL;
    const OWNER: Option<&'static str> = if A::LOCAL { H::OWNER } else { None };
}

pub fn call<A: Roots, H: Roots>(_: fn() -> A) -> impl Roots {
    Call::<A, H>(PhantomData)
}

pub fn note<T: Roots>(_: &Fact<T>, _: T) {}

pub struct Type<T: ?Sized>(PhantomData<fn(&T)>);
pub fn ty<T: ?Sized>(_: &T) -> Type<T> { Type(PhantomData) }

pub trait ChildDemand { fn __demand(self) -> impl Roots; }
impl<T: Render> ChildDemand for Type<T> {
    fn __demand(self) -> impl Roots { T::__roots() }
}
pub trait TextDemand { fn __demand(&self); }
impl<T: ?Sized> TextDemand for Type<T> { fn __demand(&self) {} }

pub struct Shape<P, D, const ONE: bool>(pub P, pub D);
impl<P: PatchShape, D, const ONE: bool> PatchShape for Shape<P, D, ONE> {
    const CHECK_WHOLE: () = P::CHECK_WHOLE;
}
impl<P: 'static, D: Roots, const ONE: bool> Roots for Shape<P, D, ONE> {
    const ONE: bool = ONE;
    const LOCAL: bool = D::LOCAL;
    const OWNER: Option<&'static str> = D::OWNER;
}

pub const fn of<R: Roots>(_: fn() -> R) -> Fact<R> {
    PhantomData
}

pub const fn independent<T: Render>() {
    check_independent(T::__roots)
}

const fn check_independent<R: Roots>(_: fn() -> R) {
    assert!(R::OWNER.is_none(), "a separately rendered part needs a stable script owner: give the owner a ref with refs() or render the part inside its owner");
}

pub trait Component {
    const NAME: &'static str;
    const FIXED: bool;
    const SCRIPT: bool;
    const BORROWS: bool;
}

// A component consumes its local demands. Only a part can pass a named demand out to
// its caller. A script owner must satisfy it on its own tag, not some enclosing scope.
struct PartOf<R>(Fact<R>);
impl<R: Roots> Roots for PartOf<R> {
    const OWNER: Option<&'static str> = R::OWNER;
}

pub fn part_of<'a, T: 'a, V: Render>(_: fn(&'a T) -> V) -> impl Roots + use<T, V> {
    fn part<R: Roots>(_: fn() -> R) -> impl Roots {
        PartOf::<R>(PhantomData)
    }
    part(V::__roots)
}

const fn required<C: Component, R: Roots>(_: fn() -> R) -> bool {
    let mut needed = C::FIXED || R::LOCAL;
    if let Some(owner) = R::OWNER {
        if C::SCRIPT && same(owner, C::NAME) {
            needed = true;
        } else {
            assert!(C::BORROWS, "this part needs its script owner's root: render it inside the owner or give the owner a ref with refs()");
        }
    }
    assert!(!needed || R::ONE, "a component with refs, keep or a handler taking scope needs one root element: wrap its markup in one element");
    needed
}

// Decide before constructing the view: a child may capture the current scope, and the
// opening tag is written before any handler is evaluated.
#[inline]
pub fn draw<C: Component, V: Render>(
    make: impl FnOnce() -> V, out: &mut String, write: impl FnOnce(V, &mut String, Option<&'static str>),
) {
    if const { required::<C, _>(V::__roots) } {
        crate::script::__private::scoped_into(C::NAME, out, |out| write(make(), out, Some(C::NAME)));
    } else {
        write(make(), out, None);
    }
}

#[inline]
pub fn markup<V: Render>(view: V, out: &mut String, root: Option<&'static str>) {
    view.__render_into(out, root);
}

#[inline]
pub fn document<V: Document>(view: V, out: &mut String, root: Option<&'static str>, part: Part) {
    view.__render_part_into(out, part, root);
}

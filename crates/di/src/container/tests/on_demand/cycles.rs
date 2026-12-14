//! Factories that wait, through a [`Lazy`], for a component that needs the one they build.

use std::time::Duration;

use super::*;
use crate::Lazy;

/// Runs `resolution`, failing the test when it waits forever.
pub(super) async fn finishes<F: Future>(resolution: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(5), resolution)
        .await
        .expect("the resolution finishes instead of waiting for itself")
}

/// The components of the construction cycle `error` reports, under the wrapper each failing
/// factory adds.
pub(super) fn cycle(error: &Error) -> Option<&[&'static str]> {
    match error {
        Error::ConstructionCycle { components } => Some(components),
        Error::Other(inner) => cycle(inner.downcast_ref()?),
        _ => None,
    }
}

/// The components of the construction cycle resolving `T` from `scope` fails with.
pub(super) async fn cycle_resolving<T: crate::Component<Handle = Arc<T>>>(
    scope: &Arc<ScopeContainer>,
) -> Vec<&'static str> {
    let error = finishes(scope.resolve::<Arc<T>>())
        .await
        .err()
        .expect("the cycle cannot be built");

    cycle(&error)
        .unwrap_or_else(|| panic!("a construction cycle is reported, not `{error}`"))
        .to_vec()
}

/// A scope of `components` whose opening built none of them.
async fn unbuilt(components: &[ComponentDescriptor]) -> Arc<ScopeContainer> {
    let layout = Arc::new(plan(components));

    open(&layout, Some(&entry_plan(&layout, &[]))).await
}

/// A signal that stays set, so a factory run again passes it at once.
pub(super) struct Latch(tokio::sync::Semaphore);

impl Latch {
    pub(super) const fn new() -> Self {
        Self(tokio::sync::Semaphore::const_new(0))
    }

    pub(super) fn set(&self) {
        self.0.close();
    }

    pub(super) async fn wait(&self) {
        self.0
            .acquire()
            .await
            .expect_err("the latch only ever closes");
    }
}

/// A component whose factory awaits [`Right`].
struct Left;

/// A component depending on [`Left`] directly.
struct Right;

test_component!(Left, "left");
test_component!(Right, "right");

async fn left(right: Lazy<Arc<Right>>) -> crate::Result<Left> {
    right.get_or_create().await?;

    Ok(Left)
}

async fn right(_left: Arc<Left>) -> Right {
    Right
}

scoped!(left_descriptor, Left, "left", left);
scoped!(right_descriptor, Right, "right", right);

#[tokio::test]
async fn a_factory_awaiting_a_component_that_needs_it_fails() {
    let scope = unbuilt(&[left_descriptor(), right_descriptor()]).await;

    let first = cycle_resolving::<Left>(&scope).await;
    let again = cycle_resolving::<Left>(&scope).await;

    assert_eq!(first, ["left", "right"]);
    assert_eq!(again, first, "a failed cycle leaves nothing waiting");
}

#[tokio::test]
async fn resolving_the_partner_of_a_factory_awaiting_it_fails() {
    let scope = unbuilt(&[left_descriptor(), right_descriptor()]).await;

    assert_eq!(cycle_resolving::<Right>(&scope).await, ["left", "right"]);
}

static EAST_STARTED: Latch = Latch::new();
static WEST_STARTED: Latch = Latch::new();

/// One half of a cycle, awaiting [`West`] once both halves are being built. Neither half
/// declares the other, as a declared one would be built by the same task.
struct East;

/// The other half, awaiting [`East`] once both halves are being built.
struct West;

test_component!(East, "east");
test_component!(West, "west");

async fn east(west: Lazy<Arc<West>>) -> crate::Result<East> {
    EAST_STARTED.set();
    WEST_STARTED.wait().await;
    west.get_or_create().await?;

    Ok(East)
}

async fn west(east: Lazy<Arc<East>>) -> crate::Result<West> {
    WEST_STARTED.set();
    EAST_STARTED.wait().await;
    east.create().await?;

    Ok(West)
}

scoped!(east_descriptor, East, "east", east, no_dependencies);
scoped!(west_descriptor, West, "west", west, no_dependencies);

#[tokio::test]
async fn two_tasks_each_building_one_half_of_a_cycle_fail() {
    let scope = unbuilt(&[east_descriptor(), west_descriptor()]).await;
    let building_east = tokio::spawn({
        let scope = Arc::clone(&scope);

        async move { cycle_resolving::<East>(&scope).await }
    });
    let building_west = tokio::spawn({
        let scope = Arc::clone(&scope);

        async move { cycle_resolving::<West>(&scope).await }
    });

    for building in [building_east, building_west] {
        let mut components = building.await.expect("the building task finishes");

        components.sort_unstable();

        assert_eq!(components, ["east", "west"]);
    }
}

/// Holds the [`Lazy`] that [`Book`]'s own factory awaits.
struct Shelf {
    book: Lazy<Arc<Book>>,
}

/// A component reaching itself through the [`Lazy`] its resolver also uses.
struct Book;

test_component!(Shelf, "shelf");
test_component!(Book, "book");

async fn shelf(book: Lazy<Arc<Book>>) -> Shelf {
    Shelf { book }
}

async fn book(shelf: Arc<Shelf>) -> crate::Result<Book> {
    shelf.book.get_or_create().await?;

    Ok(Book)
}

scoped!(shelf_descriptor, Shelf, "shelf", shelf);
scoped!(book_descriptor, Book, "book", book);

#[tokio::test]
async fn a_factory_awaiting_the_lazy_that_runs_it_fails() {
    let scope = unbuilt(&[shelf_descriptor(), book_descriptor()]).await;
    let through_scope = cycle_resolving::<Shelf>(&scope).await;
    let shelf = scope
        .get::<Shelf>()
        .expect("the shelf was built before the book it declares");
    let error = finishes(shelf.book.get_or_create())
        .await
        .err()
        .expect("the book waits for itself");

    assert_eq!(through_scope, ["book"]);
    assert_eq!(cycle(&error), Some(&["book"][..]));
}

/// A component whose factory awaits [`Answer`].
struct Question;

/// A component that only defers to [`Question`].
struct Answer {
    _question: crate::Deferred<Question>,
}

test_component!(Question, "question");
test_component!(Answer, "answer");

async fn question(answer: Lazy<Arc<Answer>>) -> crate::Result<Question> {
    answer.get_or_create().await?;

    Ok(Question)
}

async fn answer(question: crate::Deferred<Question>) -> Answer {
    Answer {
        _question: question,
    }
}

scoped!(question_descriptor, Question, "question", question);
scoped!(answer_descriptor, Answer, "answer", answer);

#[tokio::test]
async fn a_factory_awaiting_a_component_that_defers_to_it_fails() {
    let scope = unbuilt(&[question_descriptor(), answer_descriptor()]).await;

    assert_eq!(
        cycle_resolving::<Question>(&scope).await,
        ["question", "answer"]
    );
}

/// A component that does without [`Guest`] when it cannot have it.
struct Host {
    alone: bool,
}

/// A component depending on [`Host`] directly.
struct Guest {
    host: Arc<Host>,
}

test_component!(Host, "host");
test_component!(Guest, "guest");

async fn host(guest: Lazy<Arc<Guest>>) -> Host {
    let refused = guest.get_or_create().await.err();

    Host {
        alone: refused.is_some_and(|error| cycle(&error).is_some()),
    }
}

async fn guest(host: Arc<Host>) -> Guest {
    Guest { host }
}

scoped!(host_descriptor, Host, "host", host);
scoped!(guest_descriptor, Guest, "guest", guest);

#[tokio::test]
async fn a_factory_handling_the_cycle_is_built_and_so_is_its_partner() {
    let scope = unbuilt(&[host_descriptor(), guest_descriptor()]).await;

    let guest = finishes(scope.resolve::<Arc<Guest>>())
        .await
        .expect("the host handles the cycle")
        .expect("the guest is built");

    assert!(guest.host.alone, "the host was refused its guest");
}

static WELLS: AtomicUsize = AtomicUsize::new(0);
static FIRST_ASKED: Latch = Latch::new();
static SECOND_ASKED: Latch = Latch::new();

/// A component two factories await at once, built only after both run.
struct Well;

/// The first component whose factory awaits [`Well`].
struct First {
    well: Arc<Well>,
}

/// The second component whose factory awaits [`Well`].
struct Second {
    well: Arc<Well>,
}

test_component!(Well, "well");
test_component!(First, "first");
test_component!(Second, "second");

async fn well() -> Well {
    WELLS.fetch_add(1, Ordering::SeqCst);
    FIRST_ASKED.wait().await;
    SECOND_ASKED.wait().await;
    tokio::task::yield_now().await;

    Well
}

async fn first(well: Lazy<Arc<Well>>) -> crate::Result<First> {
    FIRST_ASKED.set();

    Ok(First {
        well: well.get_or_create().await?,
    })
}

async fn second(well: Lazy<Arc<Well>>) -> crate::Result<Second> {
    SECOND_ASKED.set();

    Ok(Second {
        well: well.get_or_create().await?,
    })
}

scoped!(well_descriptor, Well, "well", well);
scoped!(first_descriptor, First, "first", first);
scoped!(second_descriptor, Second, "second", second);

#[tokio::test]
async fn factories_awaiting_a_component_another_task_builds_share_its_build() {
    let scope = unbuilt(&[first_descriptor(), second_descriptor(), well_descriptor()]).await;
    let building_first = tokio::spawn({
        let scope = Arc::clone(&scope);

        async move { finishes(scope.resolve::<Arc<First>>()).await }
    });
    let building_second = tokio::spawn({
        let scope = Arc::clone(&scope);

        async move { finishes(scope.resolve::<Arc<Second>>()).await }
    });

    let first = building_first
        .await
        .expect("the first task finishes")
        .expect("the first component resolves")
        .expect("the first component is built");
    let second = building_second
        .await
        .expect("the second task finishes")
        .expect("the second component resolves")
        .expect("the second component is built");

    assert!(Arc::ptr_eq(&first.well, &second.well));
    assert_eq!(WELLS.load(Ordering::SeqCst), 1);
}

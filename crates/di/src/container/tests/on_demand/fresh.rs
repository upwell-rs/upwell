//! `Fresh` rebuilding a component whose dependencies the scope's opening left out.

use super::*;
use crate::Fresh;

/// A scope holding the leaf and the branch reading it, opened for an entry that injects only
/// a fresh branch, so the opening builds neither slot.
async fn fresh_branch_scope() -> Arc<ScopeContainer> {
    let order = [leaf_descriptor(), branch_descriptor()];
    let layout = Arc::new(plan(&order));
    let components = order
        .iter()
        .map(|component| (component.ty.type_id, *component))
        .collect();
    let registry = Arc::new(
        ScopeRegistry::new(HashMap::new(), components, Vec::new(), HashMap::new())
            .expect("the scope registry validates"),
    );
    let plan = entry_plan(
        &layout,
        &[<Fresh<Arc<Branch>> as FromContainer>::dependency()],
    );

    open_under(root().await, registry, &layout, Some(&plan))
        .await
        .expect("the scope opens")
}

async fn fresh_branch(scope: &Arc<ScopeContainer>) -> Fresh<Arc<Branch>> {
    scope
        .extract::<Fresh<Arc<Branch>>>()
        .await
        .expect("the fresh handle extracts")
}

#[tokio::test]
async fn fresh_builds_the_left_out_dependencies_of_its_recipe_but_not_its_own_slot() {
    let scope = fresh_branch_scope().await;
    let fresh = fresh_branch(&scope).await;

    assert!(
        scope.get::<Leaf>().is_none() && scope.get::<Branch>().is_none(),
        "the opening builds neither slot"
    );

    let first = fresh
        .create()
        .await
        .expect("the fresh branch builds the leaf it reads");
    let second = fresh
        .create()
        .await
        .expect("a second fresh branch reads the same leaf");
    let leaf = scope
        .get::<Leaf>()
        .expect("the leaf was built on demand for the fresh branch");

    assert_eq!(builds(), [1, 2, 0], "one leaf, two fresh branches");
    assert!(
        scope.get::<Branch>().is_none(),
        "the cached branch slot stays unbuilt"
    );
    assert!(!Arc::ptr_eq(&first, &second));
    assert!(Arc::ptr_eq(&first.leaf, &leaf));
    assert!(Arc::ptr_eq(&second.leaf, &leaf));
}

#[tokio::test]
async fn fresh_leaves_a_built_branch_in_place() {
    let scope = fresh_branch_scope().await;
    let fresh = fresh_branch(&scope).await;
    let cached = scope
        .resolve::<Arc<Branch>>()
        .await
        .expect("resolution succeeds")
        .expect("the branch is built on demand");

    let rebuilt = fresh.create().await.expect("the fresh branch builds");

    assert_eq!(
        builds(),
        [1, 2, 0],
        "one leaf, the cached and the fresh branch"
    );
    assert!(!Arc::ptr_eq(&rebuilt, &cached));
    assert!(Arc::ptr_eq(&rebuilt.leaf, &cached.leaf));
    assert!(Arc::ptr_eq(
        &scope
            .get::<Branch>()
            .expect("the cached branch stays built"),
        &cached
    ));
}

//! Order, switches and keys of the search services.

use std::sync::{Mutex, MutexGuard, PoisonError};

use super::super::own::Send;
use super::*;
use crate::memory::test_ctx;

/// The secrets of tests are one for all of them, so these run one after the other.
static ONE: Mutex<()> = Mutex::new(());

fn fresh() -> (MutexGuard<'static, ()>, Ctx) {
    let guard = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let ctx = test_ctx();
    keep_secret(&ctx, KEY, "");
    (guard, ctx)
}

fn own(id: &str, send: Send) -> Own {
    Own {
        id: id.into(),
        name: "Mine".into(),
        url: "https://a.example.com/s?q={query}".into(),
        send,
        ..Own::default()
    }
}

fn asked(ctx: &Ctx) -> Vec<String> {
    let doors = Setup::load(ctx).doors();
    doors.iter().map(|d| d.id().to_string()).collect()
}

#[test]
fn keys_from_before_keep_working() {
    let (_one, ctx) = fresh();
    // What the field in Behaviour stored: one key per line, in the order they were typed.
    let old = "tvly-0123456789\nkeen_0123456789\ntvly-9876543210";
    ctx.platform.secret_set(KEY, old).unwrap();
    assert_eq!(
        asked(&ctx),
        ["keenable", "tavily", "tavily", FREE, FREE],
        "both keys of one service, in the usual order"
    );
    let (ready, rest) = Setup::load(&ctx).parts();
    assert_eq!(ready, ["keenable", "tavily"]);
    assert_eq!(rest, [Service::TinyFish, Service::Brave]);
}

#[test]
fn a_key_changes_without_touching_the_others() {
    let (_one, ctx) = fresh();
    assert!(set_key(&ctx, Service::Tavily, "tvly-0123456789", false));
    assert!(set_key(&ctx, Service::Brave, "BSA0123456789abc", false));
    assert!(set_key(&ctx, Service::Tavily, "tvly-new3456789", false));
    let keys = |id: &str| {
        let doors = Setup::load(&ctx).doors_of(id);
        doors.into_iter().map(|d| d.key).collect::<Vec<_>>()
    };
    assert_eq!(keys("tavily"), ["tvly-new3456789"]);
    assert!(set_key(&ctx, Service::Tavily, "tvly-two3456789", true));
    assert_eq!(keys("tavily").len(), 2);
    assert!(set_key(&ctx, Service::Tavily, "", false));
    assert!(keys("tavily").is_empty());
    assert_eq!(keys("brave"), ["BSA0123456789abc"]);
    let kept = settings::get(&ctx.db, &ctx.owner_id, SETTING).unwrap();
    assert!(kept.is_none(), "keys are no setting");
}

#[test]
fn services_move_and_are_switched_off() {
    let (_one, ctx) = fresh();
    let keys = "keen_0123456789\nBSA0123456789abc";
    ctx.platform.secret_set(KEY, keys).unwrap();
    assert!(save_own(&ctx, own("mine", Send::None), ""));
    assert_eq!(asked(&ctx), ["keenable", "brave", "mine", FREE, FREE]);
    // One step passes the neighbour on the page, not the ones without a key between them.
    assert!(shift(&ctx, "brave", true));
    assert_eq!(asked(&ctx), ["brave", "keenable", "mine", FREE, FREE]);
    shift(&ctx, "brave", true);
    shift(&ctx, "mine", false);
    shift(&ctx, "nobody", false);
    assert_eq!(asked(&ctx), ["brave", "keenable", "mine", FREE, FREE]);
    shift(&ctx, "keenable", false);
    assert!(switch(&ctx, "brave", false));
    assert_eq!(asked(&ctx), ["mine", "keenable", FREE, FREE]);
    assert!(!Setup::load(&ctx).plan.is_on("brave"));
    switch(&ctx, "brave", true);
    assert_eq!(asked(&ctx), ["brave", "mine", "keenable", FREE, FREE]);
    assert!(drop_own(&ctx, "mine"));
    assert_eq!(asked(&ctx), ["brave", "keenable", FREE, FREE]);
}

#[test]
fn the_key_of_an_own_service_is_a_secret() {
    let (_one, ctx) = fresh();
    let key = "very-secret-0123";
    assert!(save_own(&ctx, own("mine", Send::Bearer), key));
    let setup = Setup::load(&ctx);
    assert_eq!(setup.own_key("mine"), key);
    assert_eq!(setup.doors_of("mine")[0].key, key);
    let kept = settings::get(&ctx.db, &ctx.owner_id, SETTING).unwrap();
    assert!(!kept.expect("a plan").contains(key));
    // Without its key it is shown but not asked.
    keep_secret(&ctx, &secret("mine"), "");
    assert_eq!(asked(&ctx), [FREE, FREE]);
    assert_eq!(Setup::load(&ctx).parts().0, ["mine"]);
    // One that needs no key keeps none.
    save_own(&ctx, own("mine", Send::None), key);
    assert_eq!(Setup::load(&ctx).own_key("mine"), "");
    drop_own(&ctx, "mine");
}

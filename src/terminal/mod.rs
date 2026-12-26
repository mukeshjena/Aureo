//! A terminal inside the app. On a computer it is the computer's own shell; on a phone it is a
//! complete Linux that lives in the app's private folder and is set up once.

pub mod address;
pub mod copies;
pub mod machine;
pub mod session;
pub mod setup;
pub mod site;
pub mod spawn;

use std::sync::LazyLock;

/// Commands keep running when the screen that started them is gone.
pub(crate) static RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("terminal")
        .enable_all()
        .build()
        .expect("the terminal needs a runtime")
});

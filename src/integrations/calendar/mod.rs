mod edit;
mod events;
mod google;
pub mod settings;
mod sync;
pub(crate) mod tasks;
#[cfg(test)]
mod tests;
pub mod worker;

use super::database_error as db;
use sqlx::SqliteConnection as Connection;
use tokio::sync::{Mutex, Notify};

pub(crate) static SYNC: Mutex<()> = Mutex::const_new(());
static WAKE: Notify = Notify::const_new();

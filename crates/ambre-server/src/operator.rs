//! The commands the operator of an instance runs in its container, beside the
//! relay that serves it (`deploy/README.md`).
//!
//! One exists: the deletion of an account whose passphrase is lost
//! (`SRV-485`). It takes two runs. The first says what the account holds and
//! changes nothing. The second repeats the identifier the first one printed.

use ambre_core::DeletionStanding;
use ambre_core::id::{Id, User};

use crate::db::{self, SharedDocuments};
use crate::error::AppError;
use crate::state::AppState;

const USAGE: &str =
    "usage: ambre-server delete-account <address or id> [--with-shared] [--confirm <id>]";

/// A command of the operator.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    DeleteAccount {
        /// The address of the account, or its identifier.
        account: String,
        shared: SharedDocuments,
        /// The identifier the first run printed. `None` for that run.
        confirmed: Option<Id<User>>,
    },
}

impl Command {
    /// The command `args` name, or `None` for the relay itself.
    ///
    /// # Errors
    ///
    /// The usage, for words no command reads. The relay never starts on a
    /// command the operator mistyped (`SRV-486`).
    pub fn of(args: impl Iterator<Item = String>) -> Result<Option<Self>, String> {
        let mut args = args;
        let Some(name) = args.next() else {
            return Ok(None);
        };
        let account = args.next().filter(|account| !account.starts_with("--"));
        let (true, Some(account)) = (name == "delete-account", account) else {
            return Err(USAGE.to_owned());
        };
        let (mut shared, mut confirmed) = (SharedDocuments::Refuse, None);
        while let Some(word) = args.next() {
            match word.as_str() {
                "--with-shared" => shared = SharedDocuments::Delete,
                "--confirm" => {
                    let id = args.next().and_then(|id| Id::parse_str(&id).ok());
                    confirmed = Some(id.ok_or_else(|| USAGE.to_owned())?);
                }
                _ => return Err(USAGE.to_owned()),
            }
        }
        Ok(Some(Self::DeleteAccount {
            account,
            shared,
            confirmed,
        }))
    }
}

/// Runs `command`, and answers what the operator reads.
///
/// # Errors
///
/// The refusal, in words. Nothing is written then.
pub async fn run(state: &AppState, command: Command) -> Result<String, String> {
    let Command::DeleteAccount {
        account,
        shared,
        confirmed,
    } = command;
    let user = find(state, &account)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("no account answers to {account}"))?;
    let Some(confirmed) = confirmed else {
        return plan(state, &user).await.map_err(|e| e.to_string());
    };
    if confirmed != user {
        return Err(format!("{account} is the account {user}, not {confirmed}"));
    }
    match crate::account::erase(state, &user, db::Asked::Operator(shared)).await {
        Ok(documents) => Ok(format!(
            "The account {user} is deleted, and {} documents with it.",
            documents.len()
        )),
        Err(AppError::AccountDeleted) => Err(format!("the account {user} is deleted already")),
        Err(AppError::Conflict { .. }) => Err(format!(
            "nothing was deleted.\n{}",
            plan(state, &user).await.map_err(|e| e.to_string())?
        )),
        Err(e) => Err(e.to_string()),
    }
}

/// The account `named` by its address or its identifier.
async fn find(state: &AppState, named: &str) -> Result<Option<Id<User>>, AppError> {
    if let Ok(id) = Id::<User>::parse_str(named) {
        return Ok(Some(id));
    }
    let Ok(email) = serde_json::from_value(serde_json::Value::from(named)) else {
        return Ok(None);
    };
    let row = db::get_user_by_email(&state.db, &email).await?;
    Ok(row.map(|row| row.id))
}

/// What the deletion of `user` takes, and the words that run it. It names no
/// document: the relay reads no name.
async fn plan(state: &AppState, user: &Id<User>) -> Result<String, AppError> {
    let mut conn = state.db.acquire().await?;
    let held = db::holdings(&mut conn, user).await?;
    let count =
        |stands: &[DeletionStanding]| held.iter().filter(|h| stands.contains(&h.standing)).count();
    let mut text = format!(
        "The account {user} holds:\n\
         - {} documents only they use, which go with the account;\n\
         - {} shared documents, spaces or channels they alone own;\n\
         - {} documents and conversations of other people, which stay.\n",
        count(&[DeletionStanding::Goes]),
        count(&[DeletionStanding::Settle]),
        count(&[DeletionStanding::Leave, DeletionStanding::Decline]),
    );
    for (id, name) in db::sole_owned_orgs(&mut conn, user).await? {
        text.push_str(&format!(
            "The organization {name} ({id}) has no other owner. Name one first.\n"
        ));
    }
    if count(&[DeletionStanding::Settle]) > 0 {
        text.push_str(
            "What they alone own refuses the deletion. Add --with-shared to delete it for \
             every member.\n",
        );
    }
    text.push_str(&format!(
        "Nothing was changed. To delete the account for good, add: --confirm {user}"
    ));
    Ok(text)
}

/// The tests of this module, against the database tier.
#[cfg(test)]
#[path = "operator_tests.rs"]
mod tests;

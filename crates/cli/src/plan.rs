//! `taskapp plan`: the day's time blocks (events linked to issues) with planned vs done, and `plan add` to make one.

use chrono::NaiveDate;
use clap::{Args, Subcommand};
use serde_json::Value;
use taskapp_core::{ChangeSource, Db, Result, review};

#[derive(Args)]
pub struct PlanArgs {
    #[command(subcommand)]
    cmd: Option<PlanCmd>,
    /// YYYY-MM-DD; today when left out.
    #[arg(long, global = true)]
    date: Option<String>,
}

#[derive(Subcommand)]
pub enum PlanCmd {
    /// Time-block an issue: creates an event linked to it (it syncs to Google Calendar like any event).
    Add {
        key: String,
        /// Start, HH:MM.
        #[arg(long)]
        at: String,
        /// Length: 90m, 2h, 1h30m or plain minutes.
        #[arg(long = "for")]
        length: String,
    },
}

pub async fn run(db: &Db, args: PlanArgs) -> Result<Value> {
    let day: NaiveDate = match &args.date {
        Some(d) => crate::commands::date(d)?,
        None => crate::inbox::today(db).await?,
    };
    if let Some(PlanCmd::Add { key, at, length }) = args.cmd {
        return review::plan_add(db, &key, day, &at, &length, ChangeSource::Cli).await;
    }
    review::plan_day(db, day).await
}

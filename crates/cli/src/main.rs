//! Command-line adapter over `taskapp-core`. Every write uses `ChangeSource::Cli`, credited to `--agent` if given.

mod api;
mod archive;
mod commands;
mod decision;
mod forecast;
mod goal;
mod inbox;
mod list;
mod look;
mod metrics;
mod plan;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use taskapp_core::{Db, Error, Result, backup, history, references};

#[derive(Parser)]
#[command(
    name = "taskapp",
    version,
    about = "Manage Cairn issues from the terminal"
)]
struct Cli {
    /// Database file. Defaults to the app's database.
    #[arg(long, global = true, value_name = "PATH")]
    db: Option<PathBuf>,
    /// Print JSON instead of a table.
    #[arg(long, global = true)]
    json: bool,
    /// Your name as an AI ("Curia"), recorded with every change this command makes. Defaults to `$TASKAPP_AGENT`.
    #[arg(long, global = true, value_name = "NAME")]
    agent: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Explore and call the application's core operations using JSON.
    #[command(subcommand)]
    Api(ApiCmd),
    /// Show a practical guide to the CLI.
    Guide,
    /// Create an issue from quick-add text, such as "Pay rent friday p1 +home #bills".
    Add {
        text: String,
        /// IANA time zone for relative dates. Defaults to the workspace time zone.
        #[arg(long)]
        tz: Option<String>,
    },
    #[command(subcommand)]
    Issue(IssueCmd),
    /// Archived issues: list them, or delete them all for good.
    #[command(subcommand)]
    Archive(archive::ArchiveCmd),
    #[command(subcommand)]
    View(ViewCmd),
    #[command(subcommand)]
    Status(StatusCmd),
    #[command(subcommand)]
    Property(PropertyCmd),
    #[command(subcommand)]
    Project(ProjectCmd),
    #[command(subcommand)]
    Cycle(CycleCmd),
    #[command(subcommand)]
    Focus(FocusCmd),
    #[command(subcommand)]
    Event(EventCmd),
    #[command(subcommand)]
    Label(LabelCmd),
    #[command(subcommand)]
    Comment(CommentCmd),
    #[command(subcommand)]
    Relation(RelationCmd),
    #[command(subcommand)]
    Pin(PinCmd),
    #[command(subcommand)]
    Attachment(AttachmentCmd),
    #[command(subcommand)]
    Template(TemplateCmd),
    /// Throughput, lead and cycle time, work in progress and breakdowns, rebuilt from history.
    Metrics(metrics::MetricsArgs),
    /// When a project's or cycle's open issues are likely done, from the last eight weeks of throughput.
    Forecast(forecast::ForecastArgs),
    /// Progress and velocity over time, rebuilt from history.
    #[command(subcommand)]
    Insights(InsightsCmd),
    /// Change history of an issue.
    History { key: String },
    /// Issues that have sat in their status past its nudge age, longest first.
    Stale,
    /// Every project's next action, and which active projects are stuck without one.
    Next,
    /// The end-of-day shutdown as it stands today: Inbox left, deep issues for tomorrow, streak.
    Shutdown,
    /// Open issues you are waiting on, due follow-ups first; `issue wait KEY --on NAME --until DATE` sets one.
    Waiting,
    /// The next Inbox items, oldest first; `inbox process KEY --do|--delegate NOTE|--defer DATE|--next PROJECT|--someday|--trash` clears one.
    Inbox(inbox::InboxArgs),
    /// The day's time blocks and planned vs done (--date D); `plan add KEY --at 14:00 --for 90m` blocks time for an issue.
    Plan(plan::PlanArgs),
    /// Optional features and whether each is on; `features set NAME on|off` switches one (data stays).
    Features {
        #[command(subcommand)]
        cmd: Option<FeaturesCmd>,
    },
    /// Undo the newest AI step (CLI or agent); the owner's steps in the app are left alone.
    Undo,
    /// Redo the AI step most recently undone.
    Redo,
    #[command(subcommand)]
    Backup(BackupCmd),
    /// Run the syncs the app runs on its own.
    #[command(subcommand)]
    Sync(SyncCmd),
    /// Questions for the owner: raise one with options, read it, answer it.
    #[command(subcommand)]
    Decision(decision::DecisionCmd),
    /// Quarterly goals that projects link to.
    #[command(subcommand)]
    Goal(goal::GoalCmd),
    /// Icon names for `project set --icon`.
    Icons,
    /// Palette colors for `project set --color`.
    Colors,
    /// Builds a new database from an export folder. Needs --db, which must not exist yet.
    Restore {
        #[arg(long, value_name = "DIR")]
        from: PathBuf,
    },
    #[command(subcommand)]
    Import(ImportCmd),
    /// First-run setup: workspace name, issue key prefix (2 to 5 capital letters) and time zone.
    Setup {
        name: String,
        key: String,
        /// IANA time zone. Defaults to the zone already stored, then the system zone.
        #[arg(long)]
        tz: Option<String>,
    },
}

#[derive(Subcommand)]
enum FeaturesCmd {
    /// Switches a feature on or off. Names: see `taskapp features`.
    Set { name: String, state: OnOff },
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum OnOff {
    On,
    Off,
}

#[derive(Subcommand)]
enum ApiCmd {
    /// List available operations.
    List,
    /// Show an operation's argument names and types.
    Describe { name: String },
    /// Call an operation with a JSON object of named arguments. Deletes need "yes": true; backups go only to the
    /// usual backup directory; marking Since you looked as seen is the owner's and refused.
    Call {
        name: String,
        #[arg(long, default_value = "{}")]
        args: String,
    },
}

/// Both sources print the plan and write nothing unless `--apply` is given.
#[derive(Subcommand)]
enum ImportCmd {
    /// Import issues from a CSV file with a header row.
    Csv {
        file: PathBuf,
        /// Column to field, repeatable: title, description, status, priority, project, labels,
        /// `start_date`, `due_date`, `estimate` (minutes) or `property:<name>`. Guessed from headers when absent.
        #[arg(long = "map", value_name = "COLUMN=FIELD")]
        map: Vec<String>,
        /// Write the plan instead of only showing it.
        #[arg(long)]
        apply: bool,
    },
    /// Import issues from Linear, with the token in `LINEAR_API_KEY`.
    Linear {
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Subcommand)]
enum SyncCmd {
    /// Imports the Reminders list and updates Google Calendar once, against this database.
    Now {
        /// The Reminders helper. Defaults to the one inside the installed app.
        #[arg(long, value_name = "PATH")]
        helper: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum BackupCmd {
    /// Snapshots and nightly backups under a backup directory.
    List {
        #[arg(long, value_name = "DIR")]
        dir: PathBuf,
    },
    /// Replaces the database with a backup. Quit the app first. Needs --yes.
    Restore {
        file: PathBuf,
        /// Confirms the replacement of the target database.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum IssueCmd {
    Create {
        title: String,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        priority: Option<u8>,
        /// Status id or exact name (case-insensitive).
        #[arg(long)]
        status: Option<String>,
        /// Project id, slug or exact name (case-insensitive).
        #[arg(long)]
        project: Option<String>,
        /// Due date, YYYY-MM-DD.
        #[arg(long)]
        due: Option<String>,
        /// Estimate in minutes.
        #[arg(long)]
        estimate: Option<u32>,
        /// Points: 0 or more, one decimal.
        #[arg(long)]
        points: Option<f64>,
        /// Original creation time, RFC 3339.
        #[arg(long)]
        created_at: Option<String>,
        /// Original completion time, RFC 3339.
        #[arg(long)]
        completed_at: Option<String>,
        /// Custom property as key=value (value is JSON, else text); repeat for several.
        #[arg(long = "property")]
        properties: Vec<String>,
        /// Parent issue key.
        #[arg(long)]
        parent: Option<String>,
        /// Cycle id or exact name (case-insensitive).
        #[arg(long)]
        cycle: Option<String>,
        /// Label id or exact name (case-insensitive); repeat for several.
        #[arg(long = "label")]
        labels: Vec<String>,
        /// Record the Migration source instead of Cli.
        #[arg(long)]
        migration: bool,
    },
    Update {
        key: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        priority: Option<u8>,
        /// Status id or exact name (case-insensitive).
        #[arg(long)]
        status: Option<String>,
        /// Due date, YYYY-MM-DD.
        #[arg(long, conflicts_with = "clear_due")]
        due: Option<String>,
        /// Remove the due date.
        #[arg(long)]
        clear_due: bool,
        /// Points: 0 or more, one decimal.
        #[arg(long, conflicts_with = "clear_points")]
        points: Option<f64>,
        /// Remove the points.
        #[arg(long)]
        clear_points: bool,
        /// Start date, YYYY-MM-DD.
        #[arg(long)]
        start: Option<String>,
        /// Estimate in minutes.
        #[arg(long)]
        estimate: Option<u32>,
        /// Project id, slug or exact name (case-insensitive).
        #[arg(long)]
        project: Option<String>,
        /// Hide the issue from views until this day, YYYY-MM-DD, or `clear`.
        #[arg(long, value_name = "DATE|clear")]
        hide_until: Option<String>,
        /// URL of the fix (a pull request, commit or doc); recorded as a link of kind solution.
        #[arg(long)]
        solution: Option<String>,
        /// Deep or shallow work, or none to clear it.
        #[arg(long)]
        depth: Option<String>,
    },
    /// Sets, clears or skips an issue's repeat rule. Finishing a repeating issue creates the next one.
    Repeat {
        key: String,
        /// For example "every monday", "every 2 weeks from completion", "monthly on 15", "weekdays".
        #[arg(conflicts_with_all = ["clear", "skip"])]
        rule: Option<String>,
        /// Stop repeating.
        #[arg(long, conflicts_with = "skip")]
        clear: bool,
        /// Move the due date to the next occurrence without creating one.
        #[arg(long)]
        skip: bool,
    },
    /// Sets who an issue waits on and the day to check back, or clears both.
    Wait {
        key: String,
        /// Who or what the issue waits on.
        #[arg(long, conflicts_with = "clear")]
        on: Option<String>,
        /// The day to check back, YYYY-MM-DD.
        #[arg(long, value_name = "DATE", conflicts_with = "clear")]
        until: Option<String>,
        /// Clear both the waiting note and the follow-up day.
        #[arg(long)]
        clear: bool,
    },
    /// Defers an issue to the tickler: hidden until a later day, then back in the Inbox. Or brings it back now.
    Defer {
        key: String,
        /// The day it comes back, YYYY-MM-DD, after today.
        #[arg(long, value_name = "DATE", conflicts_with = "clear")]
        until: Option<String>,
        /// Bring it back now.
        #[arg(long)]
        clear: bool,
    },
    /// Adds a link to an issue; adding the same URL again changes nothing.
    Link {
        key: String,
        /// http, https, mailto, obsidian or taskapp URL.
        url: String,
        #[arg(long)]
        title: Option<String>,
        /// solution, reference, pr, commit, doc or other.
        #[arg(long, default_value = "other")]
        kind: String,
    },
    /// Lists the links of an issue.
    Links {
        key: String,
    },
    /// Issues filtered by project, status, priority and label names, most urgent first.
    List(list::ListArgs),
    Get {
        key: String,
    },
    Archive {
        key: String,
    },
    /// Delete an issue for good, with its comments, relations, links and the rest. Needs --yes.
    Delete {
        key: String,
        #[arg(long)]
        yes: bool,
    },
    Search {
        text: String,
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// Open issues that look like this text (title, optionally plus description): run before filing.
    Similar {
        text: String,
        /// Project id, slug or exact name (case-insensitive).
        #[arg(long)]
        project: Option<String>,
        #[arg(long, default_value_t = 5)]
        limit: u32,
    },
}

/// What a chart covers: exactly one of the three ids.
#[derive(clap::Args)]
struct ScopeArgs {
    /// Project id, slug or name.
    #[arg(long, group = "scope")]
    project: Option<String>,
    /// Cycle id or name.
    #[arg(long, group = "scope")]
    cycle: Option<String>,
    #[arg(long, group = "scope")]
    view: Option<i64>,
    /// points, count or time (minutes).
    #[arg(long, default_value = "points")]
    measure: String,
}

#[derive(Subcommand)]
enum InsightsCmd {
    /// Per day scope, started and completed; the range defaults to the scope's own dates.
    Progress {
        #[command(flatten)]
        scope: ScopeArgs,
        /// First day, YYYY-MM-DD.
        #[arg(long)]
        from: Option<String>,
        /// Last day, YYYY-MM-DD.
        #[arg(long)]
        to: Option<String>,
    },
    /// Completed per cycle, or per week when there are no cycles.
    Velocity {
        #[command(flatten)]
        scope: ScopeArgs,
        #[arg(long, default_value_t = 6)]
        periods: u32,
    },
}

#[derive(Subcommand)]
enum ViewCmd {
    /// Run a view: an ad hoc JSON definition, or a saved view by id.
    Query {
        #[arg(long, conflicts_with = "id")]
        def: Option<String>,
        #[arg(long)]
        id: Option<i64>,
    },
    /// List view templates.
    Templates,
    /// Make a template from a saved view.
    SaveAsTemplate {
        view_id: i64,
        #[arg(long)]
        name: Option<String>,
    },
    /// Make a saved view from a template.
    FromTemplate {
        template_id: i64,
        #[arg(long)]
        name: Option<String>,
    },
    /// Put a view made from a template back to the template's definition.
    Reset {
        view_id: i64,
    },
    DeleteTemplate {
        id: i64,
    },
    /// List saved views with their definitions.
    List,
    /// Create a saved view from a JSON definition, or replace the one with `--id`.
    Save {
        name: String,
        #[arg(long)]
        def: String,
        #[arg(long)]
        id: Option<i64>,
        /// What a new view lists: `issue` (default) or `project`. A saved view keeps its own.
        #[arg(long, default_value = "issue")]
        entity: String,
    },
}

#[derive(Subcommand)]
enum StatusCmd {
    List,
    /// Create an issue status. Category: Backlog, Unstarted, Started, Completed or Canceled.
    Create {
        name: String,
        #[arg(long)]
        category: String,
        #[arg(long, default_value = "gray")]
        color: String,
    },
    /// Edit what a status means. NAME is its name or id.
    Update {
        name: String,
        #[arg(long)]
        definition: Option<String>,
        /// active, waiting or idle: how time here counts for flow efficiency.
        #[arg(long)]
        kind: Option<String>,
        /// Issues stale after this many days here; 0 clears it.
        #[arg(long)]
        nudge_days: Option<i32>,
    },
}

#[derive(Subcommand)]
enum PropertyCmd {
    List,
    Create {
        key: String,
        name: String,
        /// text, number, date, select, multiselect, checkbox, url, notelink.
        kind: String,
        /// Select option value; repeat for several.
        #[arg(long = "option")]
        options: Vec<String>,
        /// issues (default), projects or both.
        #[arg(long, default_value = "issues")]
        applies_to: String,
    },
    Rename {
        key: String,
        name: String,
    },
    /// Snapshots the database first.
    ChangeKind {
        key: String,
        kind: String,
        #[arg(long = "option")]
        options: Vec<String>,
    },
    /// Snapshots the database first.
    Delete {
        key: String,
    },
    /// Set a value on an issue; the value is JSON, `null` clears it.
    Set {
        issue: String,
        key: String,
        value: String,
    },
}

#[derive(Subcommand)]
enum ProjectCmd {
    List,
    Create {
        slug: String,
        name: String,
        #[arg(long)]
        icon: Option<String>,
        #[arg(long)]
        color: Option<String>,
    },
    /// Project statuses.
    Statuses,
    /// Create a project status. Category: Planned, Started, Paused, Completed or Cancelled.
    StatusCreate {
        name: String,
        #[arg(long)]
        category: String,
        #[arg(long, default_value = "gray")]
        color: String,
    },
    /// Flag an issue (KEY) as the project's next action, or `clear` the flag.
    Next {
        slug: String,
        target: String,
    },
    /// Change a project's name, look, dates, status, priority, labels or a custom property value.
    Set {
        slug: String,
        #[command(flatten)]
        edit: ProjectEdit,
    },
}

#[derive(clap::Args)]
struct ProjectEdit {
    /// Project status name.
    #[arg(long)]
    status: Option<String>,
    /// 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    #[arg(long)]
    priority: Option<u8>,
    /// Label name; repeat for several. Replaces the project's labels.
    #[arg(long = "label")]
    labels: Vec<String>,
    /// Property key and JSON value, e.g. `--property owner '"sam"'`; `null` clears.
    #[arg(long, num_args = 2, value_names = ["KEY", "JSON"])]
    property: Vec<String>,
    /// Bare icon name from `taskapp icons`.
    #[arg(long)]
    icon: Option<String>,
    /// Palette color from `taskapp colors`.
    #[arg(long)]
    color: Option<String>,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    description: Option<String>,
    /// YYYY-MM-DD.
    #[arg(long)]
    start: Option<String>,
    /// YYYY-MM-DD.
    #[arg(long)]
    target: Option<String>,
}

#[derive(Subcommand)]
enum FocusCmd {
    /// Start a session on an issue; a running one ends first. Deep is the issue's depth unless --deep.
    Start {
        key: String,
        #[arg(long)]
        deep: bool,
    },
    /// End the running session.
    Stop,
    /// Sessions, newest first, with their total minutes (a running one counts up to now).
    Log {
        /// Issue key; all issues when left out.
        #[arg(long)]
        key: Option<String>,
        /// day (today), week (last 7 days), month (last 30) or all.
        #[arg(long)]
        range: Option<String>,
    },
}

#[derive(Subcommand)]
enum CycleCmd {
    List,
    Create {
        /// YYYY-MM-DD.
        #[arg(long)]
        start: String,
        /// YYYY-MM-DD.
        #[arg(long)]
        end: String,
        #[arg(long)]
        name: Option<String>,
        /// Palette key or #rrggbb.
        #[arg(long)]
        color: Option<String>,
        /// icon:<id> or emoji:<emoji>.
        #[arg(long)]
        icon: Option<String>,
    },
    /// Set a cycle's retrospective; fields not given stay as they are.
    Set {
        /// Cycle id or exact name.
        cycle: String,
        /// One sentence, set at planning.
        #[arg(long)]
        goal: Option<String>,
        /// Was the goal met: yes or no.
        #[arg(long)]
        goal_met: Option<String>,
        /// How it went, 1 to 5.
        #[arg(long)]
        rating: Option<u8>,
        /// Markdown.
        #[arg(long)]
        notes: Option<String>,
    },
}

#[derive(Subcommand)]
enum EventCmd {
    /// Events overlapping a date range.
    List {
        /// YYYY-MM-DD.
        #[arg(long)]
        from: Option<String>,
        /// YYYY-MM-DD.
        #[arg(long)]
        to: Option<String>,
    },
    Create {
        title: String,
        /// Local time, YYYY-MM-DDTHH:MM or YYYY-MM-DD.
        #[arg(long)]
        start: String,
        /// Local time, same form as --start.
        #[arg(long)]
        end: Option<String>,
        #[arg(long)]
        all_day: bool,
        #[arg(long)]
        place: Option<String>,
        #[arg(long)]
        notes: Option<String>,
    },
    /// Link an event to an issue.
    Link {
        /// Event id.
        id: i64,
        /// Issue key.
        key: String,
    },
}

#[derive(Subcommand)]
enum TemplateCmd {
    List,
    Create {
        #[command(flatten)]
        t: TemplateArgs,
    },
    Update {
        id: i64,
        #[command(flatten)]
        t: TemplateArgs,
    },
    Delete {
        id: i64,
    },
    /// Creates the issue and its sub-issues. TITLE is added to the template's title prefix.
    Apply {
        id: i64,
        title: Option<String>,
    },
}

#[derive(clap::Args)]
struct TemplateArgs {
    name: String,
    /// Used as /slug in quick-add.
    slug: String,
    #[arg(long)]
    icon: Option<String>,
    #[arg(long)]
    color: Option<String>,
    /// JSON: `{"title_prefix", "fields": {...}, "sub_issues": [{"title", "fields"}]}`.
    #[arg(long, default_value = "{}")]
    body: String,
}

impl TemplateArgs {
    fn input(self) -> Result<taskapp_core::TemplateInput> {
        let body =
            serde_json::from_str(&self.body).map_err(|e| Error::Invalid(format!("--body: {e}")))?;
        Ok(taskapp_core::TemplateInput {
            name: self.name,
            slug: self.slug,
            icon: self.icon,
            color: self.color,
            body,
        })
    }
}

#[derive(Subcommand)]
enum LabelCmd {
    List,
    Create {
        name: String,
        color: String,
        #[arg(long)]
        icon: Option<String>,
    },
    /// Put a label on an issue, by the label's name (any case).
    Add {
        key: String,
        label: String,
    },
    /// Label groups, e.g. a Context group of @home and @phone.
    #[command(subcommand)]
    Group(GroupCmd),
}

#[derive(Subcommand)]
enum GroupCmd {
    List,
    /// Make a group; with --exclusive an issue holds at most one of its labels.
    Create {
        name: String,
        #[arg(long)]
        exclusive: bool,
    },
    /// Put a label (by name) into a group (by name).
    Add {
        group: String,
        label: String,
    },
    /// Take a label out of its group.
    Remove {
        label: String,
    },
    /// Switch whether an issue may hold only one label of the group.
    Exclusive {
        group: String,
        state: OnOff,
    },
    Delete {
        group: String,
    },
}

#[derive(Subcommand)]
enum CommentCmd {
    /// An issue's comments, oldest first: who, local time and text.
    List { key: String },
    Add {
        key: String,
        body: String,
        /// Original creation time, RFC 3339.
        #[arg(long)]
        created_at: Option<String>,
        /// Record the Migration source instead of Cli.
        #[arg(long)]
        migration: bool,
    },
}

#[derive(Subcommand)]
enum RelationCmd {
    Add {
        from: String,
        /// A relation kind id or name: blocks, related, duplicate, follows, `caused_by`, `part_of`, or a custom one.
        kind: String,
        to: String,
    },
    Remove {
        from: String,
        kind: String,
        to: String,
    },
}

#[derive(Subcommand)]
enum AttachmentCmd {
    /// Absolute path of an attachment's image file.
    Path { id: i64 },
    /// Attachments an issue's description points at with `(attachment:N)`.
    List { key: String },
}

#[derive(Subcommand)]
enum PinCmd {
    List,
    /// kind: issue, project, view, cycle, note, url.
    Add {
        kind: String,
        target: String,
        #[arg(long)]
        title: Option<String>,
    },
    Remove {
        id: i64,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    let agent = cli
        .agent
        .clone()
        .or_else(|| std::env::var("TASKAPP_AGENT").ok());
    match history::as_agent(agent, Box::pin(run(cli))).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            report(&err, json);
            ExitCode::FAILURE
        }
    }
}

/// Runs one command as a history step. Boxed: the command futures are too large to sit in `run`'s state.
async fn recorded(label: &str, db: &Db, dir: &Path, cmd: Cmd) -> Result<Value> {
    history::step(
        label,
        Box::pin(commands::run(db, &dir.join("backups"), cmd)),
    )
    .await
}

async fn run(cli: Cli) -> Result<()> {
    match &cli.cmd {
        Cmd::Guide => {
            print_value(&api::guide(), cli.json);
            return Ok(());
        }
        Cmd::Api(ApiCmd::List) => {
            print_value(&taskapp_core::api::names(), cli.json);
            return Ok(());
        }
        Cmd::Api(ApiCmd::Describe { name }) => {
            print_value(&taskapp_core::api::describe(name)?, cli.json);
            return Ok(());
        }
        _ => {}
    }
    // Backup commands run before the database opens: restore must not hold a pool on its target.
    if let Cmd::Backup(cmd) = &cli.cmd {
        let value = backup_cmd(cmd, cli.db.as_deref()).await?;
        print_value(&value, cli.json);
        return Ok(());
    }
    if let Cmd::Restore { from } = &cli.cmd {
        let to = cli
            .db
            .as_deref()
            .ok_or_else(|| Error::Invalid("restore needs --db <new database path>".into()))?;
        taskapp_export::rebuild::rebuild(from, to).await?;
        let (from, to) = (from.display().to_string(), to.display().to_string());
        print_value(&json!({"restored": to, "from": from}), cli.json);
        return Ok(());
    }
    let (db, dir) = open(cli.db).await?;
    // Same folder the MCP server and the app list and prune.
    // One invocation is one undoable step, labelled with the command line minus the global flags.
    let words = command_words();
    let cmd_is_comment_list = matches!(cli.cmd, Cmd::Comment(CommentCmd::List { .. }));
    let list = matches!(cli.cmd, Cmd::Decision(decision::DecisionCmd::List { .. }));
    let search = matches!(cli.cmd, Cmd::Issue(IssueCmd::Search { .. })) && !cli.json;
    let label = match &cli.cmd {
        Cmd::Api(ApiCmd::Call { name, .. }) => format!("api call {name}"),
        _ => words.join(" "),
    };
    if let Cmd::Forecast(args) = &cli.cmd {
        return forecast::print(&db, args, cli.json).await;
    }
    if let Cmd::Metrics(args) = &cli.cmd {
        return metrics::print(&db, args, cli.json).await;
    }
    let value = recorded(&label, &db, &dir, cli.cmd).await?;
    let value = list::search_view(&db, value, search).await?;
    let value = list::comment_table(&db, value, !cli.json && cmd_is_comment_list).await?;
    print_value(&view(value, list, cli.json), cli.json);
    Ok(())
}

/// The command line minus the global flags.
fn command_words() -> Vec<String> {
    let mut args = std::env::args().skip(1);
    let mut words = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--db" | "--agent" => drop(args.next()),
            "--json" => {}
            a if a.starts_with("--agent=") => {}
            _ => words.push(a),
        }
    }
    words
}

async fn open(path: Option<PathBuf>) -> Result<(Db, PathBuf)> {
    let path = match path {
        Some(path) => path,
        None => default_db_path()?,
    };
    let dir = path
        .parent()
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    std::fs::create_dir_all(&dir)?;
    Ok((Db::open(&path).await?, dir))
}

async fn backup_cmd(cmd: &BackupCmd, db: Option<&Path>) -> Result<Value> {
    match cmd {
        BackupCmd::List { dir } => {
            let rows = backup::list(dir)?
                .into_iter()
                .map(|p| json!({"path": p.display().to_string()}))
                .collect();
            Ok(Value::Array(rows))
        }
        BackupCmd::Restore { file, yes } => {
            let target = match db {
                Some(path) => path.to_path_buf(),
                None => default_db_path()?,
            };
            if !yes {
                return Err(Error::Invalid(format!(
                    "restore replaces {}; quit the app, then rerun with --yes",
                    target.display()
                )));
            }
            eprintln!("Quit the app before restoring; it must not be running.");
            backup::restore(file, &target).await?;
            Ok(
                json!({"restored": target.display().to_string(), "from": file.display().to_string()}),
            )
        }
    }
}

fn default_db_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .ok_or_else(|| Error::Invalid("HOME is not set; pass --db".into()))?;
    Ok(PathBuf::from(home).join("Library/Application Support/taskapp/taskapp.db"))
}

fn report(err: &Error, json: bool) {
    if json {
        eprintln!(
            "{}",
            serde_json::json!({"kind": err.kind(), "message": err.to_string()})
        );
    } else {
        eprintln!("error: {err}");
    }
}

/// `decision list` shows its compact table unless --json; other output is unchanged.
fn view(value: Value, list: bool, json: bool) -> Value {
    if list && !json {
        decision::table(value)
    } else {
        value
    }
}

fn print_value(value: &Value, json: bool) {
    if json {
        println!("{value}");
    } else {
        print!("{}", render(value));
    }
}

/// Arrays of objects become a table, objects become `key: value` lines.
fn render(value: &Value) -> String {
    match value {
        Value::Array(rows) => render_table(rows),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| format!("{k}: {}\n", cell(v)))
            .collect::<Vec<_>>()
            .concat(),
        other => format!("{}\n", cell(other)),
    }
}

fn render_table(rows: &[Value]) -> String {
    if !rows.is_empty() && rows.iter().all(|row| !row.is_object()) {
        return rows.iter().map(cell).collect::<Vec<_>>().join("\n") + "\n";
    }
    let Some(first) = rows.first().and_then(Value::as_object) else {
        return "(none)\n".to_string();
    };
    let headers: Vec<String> = first.keys().cloned().collect();
    let mut table = vec![headers.clone()];
    for row in rows {
        table.push(
            headers
                .iter()
                .map(|h| row.get(h).map_or_else(String::new, cell))
                .collect(),
        );
    }
    let widths: Vec<usize> = (0..headers.len())
        .map(|i| {
            table
                .iter()
                .filter_map(|r| r.get(i))
                .map(|c| c.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    table
        .iter()
        .map(|row| {
            let line: Vec<String> = row
                .iter()
                .zip(&widths)
                .map(|(c, &w)| format!("{c:<w$}"))
                .collect();
            format!("{}\n", line.join("  ").trim_end())
        })
        .collect::<Vec<_>>()
        .concat()
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.replace('\n', " "),
        Value::Array(items) if items.iter().all(|v| !v.is_object() && !v.is_array()) => {
            items.iter().map(cell).collect::<Vec<_>>().join(", ")
        }
        other => other.to_string(),
    }
}

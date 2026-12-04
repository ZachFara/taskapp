//! MCP server over stdio. Reads and writes the task database; the only tool that reaches the network is `import_linear_plan`.

mod everyday;
mod find;
mod names;
mod planning;
mod reach;
mod schema;
mod tools;

use std::path::PathBuf;

use base64::{Engine, engine::general_purpose::STANDARD};
use rmcp::{
    ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
        ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    transport::stdio,
};
use taskapp_core::{Db, history};
use tools::Server;

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Cairn, the owner's task app: reads and writes the local task database. Tools take names (any case) or ids for statuses, projects, cycles, labels, milestones and properties. Before filing, call similar_issues; if an open issue matches, update or comment on it instead. Every issue you file gets the label By AI (and For AI when AI should do it). Find work with list_issues; read one with get_issue. Each call is one undoable step. The guide tool has the owner's conventions; api_list, api_describe and api_call reach every other app operation. The only tool that reaches the network is import_linear_plan, which reads Linear with this server's LINEAR_API_KEY.",
        )
    }

    fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: RequestContext<rmcp::RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, rmcp::ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools::definitions())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<rmcp::RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let args = serde_json::Value::Object(request.arguments.unwrap_or_default());
        // Every change is credited to $TASKAPP_AGENT, or else to the client's own name ("claude-code").
        let agent = std::env::var("TASKAPP_AGENT")
            .ok()
            .or_else(|| context.peer.peer_info().map(|p| p.client_info.name.clone()));
        // Failures are tool errors the model can read, never protocol errors or panics.
        let result = match Box::pin(history::as_agent(agent, self.call(&request.name, args))).await
        {
            Ok(v) => {
                let mut blocks = vec![ContentBlock::text(v.to_string())];
                if matches!(request.name.as_ref(), "get_issue" | "get_project") {
                    for img in self.images(&v).await {
                        blocks.push(ContentBlock::image(STANDARD.encode(img.bytes), img.mime));
                    }
                }
                CallToolResult::success(blocks)
            }
            Err(msg) => CallToolResult::error(vec![ContentBlock::text(msg)]),
        };
        Ok(result.into())
    }
}

/// `--db <path>`, or the app's database. There is deliberately no other default.
fn db_path() -> Result<PathBuf, String> {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some("--db"), Some(p)) => Ok(PathBuf::from(p)),
        (None, _) => {
            let home = std::env::var_os("HOME").ok_or("HOME is not set; pass --db <path>")?;
            Ok(PathBuf::from(home).join("Library/Application Support/taskapp/taskapp.db"))
        }
        _ => Err("usage: taskapp-mcp [--db <path>]".into()),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = db_path()?;
    let db = Db::open(&path).await?;
    let dir = path
        .parent()
        .map_or_else(PathBuf::new, |p| p.join("backups"));
    Box::pin(Server::new(db, dir).serve(stdio()))
        .await?
        .waiting()
        .await?;
    Ok(())
}

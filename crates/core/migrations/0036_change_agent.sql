-- The AI that made a change, by name ("Curia"), when the CLI or MCP server was told one. NULL for the owner and
-- for an AI that gave no name.
ALTER TABLE changes ADD COLUMN agent TEXT;

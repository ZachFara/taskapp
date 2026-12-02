-- updated_at is the last time anything about an issue changed, at millisecond precision. The issue row write sets it
-- itself; these triggers cover every other write (a bare column update, labels, relations, links), so no caller has to
-- remember. A comment is its own record and does not count. Existing values are left as they are.
CREATE TRIGGER issues_touch AFTER UPDATE ON issues WHEN NEW.updated_at IS OLD.updated_at BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = NEW.id;
END;
CREATE TRIGGER issue_labels_touch_ins AFTER INSERT ON issue_labels BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = NEW.issue_id;
END;
CREATE TRIGGER issue_labels_touch_del AFTER DELETE ON issue_labels BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = OLD.issue_id;
END;
CREATE TRIGGER relations_touch_ins AFTER INSERT ON relations BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id IN (NEW.from_id, NEW.to_id);
END;
CREATE TRIGGER relations_touch_del AFTER DELETE ON relations BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id IN (OLD.from_id, OLD.to_id);
END;
CREATE TRIGGER links_touch_ins AFTER INSERT ON links BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = NEW.issue_id;
END;
CREATE TRIGGER links_touch_del AFTER DELETE ON links BEGIN
  UPDATE issues SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = OLD.issue_id;
END;

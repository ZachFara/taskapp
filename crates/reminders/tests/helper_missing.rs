use std::fs;

use taskapp_reminders::helper::list_reminder_lists;
use tempfile::TempDir;

type R = Result<(), Box<dyn std::error::Error>>;

async fn message(path: &std::path::Path) -> String {
    list_reminder_lists(path)
        .await
        .expect_err("helper cannot run")
        .to_string()
}

#[tokio::test]
async fn non_executable_helper_says_how_to_fix() -> R {
    let dir = TempDir::new()?;
    let path = dir.path().join("reminders-helper");
    fs::write(&path, [])?;
    let msg = message(&path).await;
    assert!(msg.contains("missing or not executable"), "{msg}");
    assert!(msg.contains("scripts/build-helper.sh"), "{msg}");
    assert!(msg.contains(path.to_str().ok_or("utf8")?), "{msg}");
    Ok(())
}

#[tokio::test]
async fn missing_helper_says_how_to_fix() -> R {
    let dir = TempDir::new()?;
    let msg = message(&dir.path().join("nope")).await;
    assert!(msg.contains("missing or not executable"), "{msg}");
    Ok(())
}

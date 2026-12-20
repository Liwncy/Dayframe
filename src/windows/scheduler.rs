use std::path::PathBuf;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::path::Path;

use crate::config::ScheduleSettings;

use super::{explain_access_denied, WindowsIntegrationError};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DAILY_TASK_NAME: &str = "Dayframe Daily Generate";
pub const UNLOCK_TASK_NAME: &str = "Dayframe On Unlock Generate";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleConfig {
    pub enabled: bool,
    pub time: String,
    pub on_unlock: bool,
    pub executable: PathBuf,
    pub profile: String,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            time: "06:00".to_owned(),
            on_unlock: true,
            executable: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("dayframe.exe")),
            profile: "default".to_owned(),
        }
    }
}

impl ScheduleConfig {
    pub fn from_settings(
        settings: &ScheduleSettings,
        executable: PathBuf,
        profile: String,
    ) -> Self {
        Self {
            enabled: settings.enabled,
            time: settings.time.clone(),
            on_unlock: settings.on_unlock,
            executable,
            profile,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskStatus {
    pub name: String,
    pub exists: bool,
    pub state: String,
    pub last_run: Option<String>,
    pub next_run: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TaskScheduler;

impl TaskScheduler {
    pub fn create_or_update(
        &self,
        config: &ScheduleConfig,
    ) -> Result<Vec<TaskStatus>, WindowsIntegrationError> {
        validate_config(config)?;
        #[cfg(windows)]
        {
            if !config.enabled {
                self.delete_all()?;
                return Ok(Vec::new());
            }
            create_daily_task(config)?;
            if config.on_unlock {
                create_unlock_task(config)?;
            } else {
                delete_task(UNLOCK_TASK_NAME)?;
            }
            Ok(self.statuses())
        }
        #[cfg(not(windows))]
        {
            let _ = config;
            Err(WindowsIntegrationError::UnsupportedPlatform)
        }
    }

    pub fn delete_all(&self) -> Result<(), WindowsIntegrationError> {
        #[cfg(windows)]
        {
            delete_task(DAILY_TASK_NAME)?;
            delete_task(UNLOCK_TASK_NAME)?;
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Err(WindowsIntegrationError::UnsupportedPlatform)
        }
    }

    pub fn run_now(&self, name: &str) -> Result<(), WindowsIntegrationError> {
        validate_task_name(name)?;
        #[cfg(windows)]
        {
            run_task(name)
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Err(WindowsIntegrationError::UnsupportedPlatform)
        }
    }

    pub fn statuses(&self) -> Vec<TaskStatus> {
        vec![task_status(DAILY_TASK_NAME), task_status(UNLOCK_TASK_NAME)]
    }
}

fn validate_config(config: &ScheduleConfig) -> Result<(), WindowsIntegrationError> {
    let parts: Vec<&str> = config.time.split(':').collect();
    if parts.len() != 2
        || parts[0]
            .parse::<u8>()
            .ok()
            .filter(|hour| *hour < 24)
            .is_none()
        || parts[1]
            .parse::<u8>()
            .ok()
            .filter(|minute| *minute < 60)
            .is_none()
    {
        return Err(WindowsIntegrationError::InvalidScheduleTime);
    }
    if config.executable.as_os_str().is_empty() || config.profile.trim().is_empty() {
        return Err(WindowsIntegrationError::InvalidTaskName);
    }
    Ok(())
}

fn validate_task_name(name: &str) -> Result<(), WindowsIntegrationError> {
    if name.trim().is_empty()
        || name
            .chars()
            .any(|character| character == '/' || character == '\\')
    {
        Err(WindowsIntegrationError::InvalidTaskName)
    } else {
        Ok(())
    }
}

#[cfg(windows)]
fn create_daily_task(config: &ScheduleConfig) -> Result<(), WindowsIntegrationError> {
    let command = task_command(&config.executable, &config.profile);
    run_schtasks([
        "/Create",
        "/TN",
        DAILY_TASK_NAME,
        "/TR",
        &command,
        "/SC",
        "DAILY",
        "/ST",
        &config.time,
        "/F",
        "/RL",
        "LIMITED",
    ])
}

#[cfg(windows)]
fn create_unlock_task(config: &ScheduleConfig) -> Result<(), WindowsIntegrationError> {
    let command = task_command(&config.executable, &config.profile);
    run_schtasks([
        "/Create",
        "/TN",
        UNLOCK_TASK_NAME,
        "/TR",
        &command,
        "/SC",
        "ONEVENT",
        "/EC",
        "System",
        "/MO",
        "*[System[(EventID=4801)]]",
        "/F",
        "/RL",
        "LIMITED",
    ])
}

#[cfg(windows)]
fn delete_task(name: &str) -> Result<(), WindowsIntegrationError> {
    if !task_exists(name)? {
        return Ok(());
    }

    match run_schtasks(["/Delete", "/TN", name, "/F"]) {
        Ok(()) => Ok(()),
        Err(WindowsIntegrationError::Command { stderr, .. }) if is_missing_task_error(&stderr) => {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

#[cfg(windows)]
fn task_exists(name: &str) -> Result<bool, WindowsIntegrationError> {
    match run_schtasks_output(["/Query", "/TN", name, "/FO", "LIST", "/HRESULT"]) {
        Ok(_) => Ok(true),
        Err(WindowsIntegrationError::Command { code, stderr, .. })
            if is_missing_task_exit_code(code) || is_missing_task_error(&stderr) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn is_missing_task_exit_code(code: Option<i32>) -> bool {
    code.map(|value| value as u32 == 0x8007_0002)
        .unwrap_or(false)
}

fn is_missing_task_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("cannot find")
        || lower.contains("not found")
        || lower.contains("no such task")
        || lower.contains("task does not exist")
        || lower.contains("0x80070002")
        || message.contains("找不到")
        || message.contains("不存在")
}

#[cfg(windows)]
fn run_task(name: &str) -> Result<(), WindowsIntegrationError> {
    run_schtasks(["/Run", "/TN", name])
}

#[cfg(windows)]
fn task_status(name: &str) -> TaskStatus {
    let output = {
        let mut command = std::process::Command::new("schtasks");
        command
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/Query", "/TN", name, "/FO", "LIST"]);
        command.output()
    };
    match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            TaskStatus {
                name: name.to_owned(),
                exists: true,
                state: find_list_value(&text, "Status").unwrap_or_else(|| "Unknown".to_owned()),
                last_run: find_list_value(&text, "Last Run Time"),
                next_run: find_list_value(&text, "Next Run Time"),
            }
        }
        _ => TaskStatus {
            name: name.to_owned(),
            exists: false,
            state: "Not found".to_owned(),
            last_run: None,
            next_run: None,
        },
    }
}

#[cfg(not(windows))]
fn task_status(name: &str) -> TaskStatus {
    TaskStatus {
        name: name.to_owned(),
        exists: false,
        state: "Unsupported platform".to_owned(),
        last_run: None,
        next_run: None,
    }
}

#[cfg(windows)]
fn task_command(executable: &Path, profile: &str) -> String {
    format!(
        "\"{}\" generate --profile {}",
        executable.display(),
        profile
    )
}

#[cfg(windows)]
fn run_schtasks<const N: usize>(args: [&str; N]) -> Result<(), WindowsIntegrationError> {
    run_schtasks_output(args).map(|_| ())
}

#[cfg(windows)]
fn run_schtasks_output<const N: usize>(
    args: [&str; N],
) -> Result<std::process::Output, WindowsIntegrationError> {
    let output = {
        let mut command = std::process::Command::new("schtasks");
        command.creation_flags(CREATE_NO_WINDOW).args(args);
        command.output()
    }
    .map_err(|source| WindowsIntegrationError::Io {
        path: PathBuf::from("schtasks.exe"),
        source,
    })?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(WindowsIntegrationError::Command {
            program: "schtasks.exe".to_owned(),
            code: output.status.code(),
            stderr: explain_access_denied(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ),
        })
    }
}

#[cfg(windows)]
fn find_list_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim().eq_ignore_ascii_case(key)).then(|| value.trim().to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_schedule_time() {
        assert!(validate_config(&ScheduleConfig::default()).is_ok());
        let invalid = ScheduleConfig {
            time: "25:99".to_owned(),
            ..ScheduleConfig::default()
        };
        assert!(validate_config(&invalid).is_err());
    }

    #[test]
    fn rejects_path_like_task_names() {
        assert!(validate_task_name("Dayframe Daily Generate").is_ok());
        assert!(validate_task_name("bad/name").is_err());
    }

    #[test]
    fn treats_missing_tasks_as_idempotent_deletes() {
        assert!(is_missing_task_error(
            "ERROR: The system cannot find the file specified."
        ));
        assert!(is_missing_task_error("Task does not exist"));
        assert!(is_missing_task_error("找不到指定的任务"));
        assert!(!is_missing_task_error("ERROR: Access is denied."));
        assert!(is_missing_task_exit_code(Some(-2_147_024_894)));
        assert!(!is_missing_task_exit_code(Some(1)));
    }
}

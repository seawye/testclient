//! A bug report as a local file: what the player wrote, this machine, and optionally the end of
//! the game's log, with the player's names and worlds hidden. Nothing is sent: the player reads
//! the file and attaches it to the issue by hand (docs/telemetry.md).
use crate::account::Accounts;
use crate::backend;
use horizon_platform::system::Machine;
use horizon_telemetry::scrub::Scrubber;
use std::path::PathBuf;

/// The newest log lines kept in a report.
const LOG_LINES: usize = 300;

/// Hides the player's account names and UUIDs and their worlds' folder names, besides what
/// `Scrubber` finds on its own.
fn scrubber() -> Scrubber {
    let mut s = Scrubber::new();
    for account in Accounts::load().accounts {
        s = s.term(account.name).term(account.uuid);
    }
    let saves = std::fs::read_dir(backend::game_home().join("saves"))
        .into_iter()
        .flatten()
        .flatten();
    for world in saves {
        s = s.term(world.file_name().to_string_lossy());
    }
    s
}

/// Writes `bug-reports/bug-report-<time>.txt` in the game folder and returns its path.
pub fn write(text: &str, with_log: bool) -> Result<PathBuf, String> {
    let home = backend::game_home();
    let scrubber = scrubber();
    let machine = Machine::detect_in(Some(&home));
    let mut report = format!(
        "{}\n\nSCP: Am I Alive? Launcher {}\n{} {} on {}, {} ({} cores, {} threads, {} GB)\n",
        scrubber.scrub(text.trim()),
        backend::VERSION,
        machine.os,
        machine.os_version,
        machine.arch,
        machine.cpu,
        machine.cores,
        machine.threads,
        machine.ram_gb,
    );
    if with_log {
        let (_, log) = backend::read_logs(LOG_LINES, false)?;
        report.push_str("\n--- end of the game's log ---\n");
        report.push_str(&crate::telemetry::report_log(&log, &scrubber));
        report.push('\n');
    }
    let dir = home.join("bug-reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!(
        "bug-report-{}.txt",
        chrono::Local::now().format("%Y-%m-%d_%H.%M.%S")
    ));
    std::fs::write(&path, report).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Snapshot of host hardware, detected GPU adapter, and the latest crash report.
#[derive(Clone, Debug)]
pub struct DiagnosticsSummary {
    pub machine_line: String,
    pub gpu_adapter: Option<String>,
    pub latest_crash_name: Option<String>,
    pub latest_crash_path: Option<PathBuf>,
    pub latest_crash_summary: Option<String>,
}

/// Collects real system, GPU/adapter, and latest crash report diagnostics from disk.
pub fn diagnostics_summary() -> DiagnosticsSummary {
    let home = backend::game_home();
    let machine = Machine::detect_in(Some(&home));
    let machine_line = format!(
        "{} {} ({}) · {} · {} GB RAM",
        machine.os, machine.os_version, machine.arch, machine.cpu, machine.ram_gb
    );
    let gpu_adapter = backend::detected_renderer_adapter();
    let latest_crash_path = backend::newest_crash_report();
    let latest_crash_name = latest_crash_path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    let latest_crash_summary = latest_crash_path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|body| backend::crash_summary(&body));
    DiagnosticsSummary {
        machine_line,
        gpu_adapter,
        latest_crash_name,
        latest_crash_path,
        latest_crash_summary,
    }
}

/// Exports a scrubbed diagnostics bundle (system, GPU adapter, settings, latest crash report, and
/// game log tail) into `<game_home>/bug-reports/scp-diagnostics-<timestamp>.txt`.
pub fn export_diagnostics_bundle() -> Result<PathBuf, String> {
    let home = backend::game_home();
    let scrubber = scrubber();
    let summary = diagnostics_summary();
    let settings = backend::Settings::load();
    let installed = backend::installed();
    let selected_build = crate::instances::selected_with(&settings)
        .installed_version(&installed, settings.selected.as_deref())
        .unwrap_or_else(|| "none".to_owned());

    let mut bundle = String::new();
    bundle.push_str("=== SCP: Am I Alive? Diagnostics Bundle ===\n");
    bundle.push_str(&format!("Launcher: {}\n", backend::VERSION));
    bundle.push_str(&format!("Selected build: {}\n", selected_build));
    bundle.push_str(&format!(
        "System: {}\n",
        scrubber.scrub(&summary.machine_line)
    ));
    bundle.push_str(&format!(
        "GPU / Adapter: {}\n",
        summary
            .gpu_adapter
            .as_deref()
            .unwrap_or("Not yet recorded in latest.log")
    ));
    bundle.push_str(&format!(
        "Graphics API arg/extra args: {}\n",
        scrubber.scrub(&settings.game_args)
    ));

    if let Some(crash_path) = &summary.latest_crash_path {
        if let Ok(crash_text) = std::fs::read_to_string(crash_path) {
            bundle.push_str(&format!(
                "\n--- Latest Crash Report ({}) ---\n",
                crash_path.file_name().unwrap_or_default().to_string_lossy()
            ));
            let excerpt: Vec<&str> = crash_text.lines().take(150).collect();
            bundle.push_str(&scrubber.scrub(&excerpt.join("\n")));
            bundle.push('\n');
        }
    }

    if let Ok((_, log)) = backend::read_logs(LOG_LINES, false) {
        if !log.trim().is_empty() {
            bundle.push_str("\n--- Game Log Tail ---\n");
            bundle.push_str(&crate::telemetry::report_log(&log, &scrubber));
            bundle.push('\n');
        }
    }

    let dir = home.join("bug-reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!(
        "scp-diagnostics-{}.txt",
        chrono::Local::now().format("%Y-%m-%d_%H.%M.%S")
    ));
    std::fs::write(&path, bundle).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The note a report shows before it leaves when a newer launcher than `current` is out: the bug
/// may be fixed already (#18631). Sending stays possible.
pub fn old_launcher_note(current: &str, latest: Option<&str>) -> Option<String> {
    let tag = |v: &str| format!("{}{v}", backend::LAUNCHER_TAG_PREFIX);
    let latest =
        latest.filter(|latest| backend::compare_versions(&tag(latest), &tag(current)).is_gt())?;
    Some(crate::i18n::trf(
        "You're on launcher {version}; {latest} may already fix this. Update first?",
        &[("version", current), ("latest", latest)],
    ))
}

/// The newest launcher's version when it is newer than this one; None when none is, or offline.
pub fn newer_launcher() -> Option<String> {
    let release = backend::check_updates().ok()?.launcher?;
    backend::launcher_version(&release.tag).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_from_an_older_launcher_says_a_newer_one_is_out() {
        assert_eq!(
            old_launcher_note("0.2.79", Some("0.2.81")).as_deref(),
            Some("You're on launcher 0.2.79; 0.2.81 may already fix this. Update first?")
        );
        assert_eq!(old_launcher_note("0.2.81", Some("0.2.81")), None);
        assert_eq!(old_launcher_note("0.2.82", Some("0.2.81")), None);
        assert_eq!(old_launcher_note("0.2.79", None), None);
    }

    #[test]
    fn diagnostics_bundle_includes_system_crash_and_scrubs_paths() {
        if std::env::var_os("HORIZON_TEST_DIAG_BUNDLE").is_none() {
            let root = tempfile::tempdir().unwrap();
            assert!(std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--include-ignored",
                    "--exact",
                    "bug_report::tests::diagnostics_bundle_includes_system_crash_and_scrubs_paths",
                ])
                .env("HORIZON_TEST_DIAG_BUNDLE", "1")
                .env("HORIZON_LAUNCHER_HOME", root.path().join("launcher"))
                .env("HORIZON_HOME", root.path().join("game"))
                .env(
                    "HORIZON_LAUNCHER_LOCATION_FILE",
                    root.path().join("location.json"),
                )
                .status()
                .unwrap()
                .success());
            return;
        }
        let crash_dir = backend::crash_reports_dir();
        std::fs::create_dir_all(&crash_dir).unwrap();
        std::fs::write(
            crash_dir.join("crash-2026-12-28_12.00.00-client.txt"),
            "Description:\nTest crash in renderer\n\nStack:\n\tat foo\n",
        )
        .unwrap();
        let logs = backend::logs_dir();
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(
            logs.join("latest.log"),
            "Horizon renderer: NVIDIA GeForce RTX 4060 (Vulkan, DiscreteGpu)\n",
        )
        .unwrap();

        let summary = diagnostics_summary();
        assert_eq!(
            summary.gpu_adapter.as_deref(),
            Some("NVIDIA GeForce RTX 4060 (Vulkan, DiscreteGpu)")
        );
        assert_eq!(
            summary.latest_crash_summary.as_deref(),
            Some("Test crash in renderer")
        );

        let exported = export_diagnostics_bundle().unwrap();
        let body = std::fs::read_to_string(&exported).unwrap();
        assert!(body.contains("SCP: Am I Alive? Diagnostics Bundle"));
        assert!(body.contains("NVIDIA GeForce RTX 4060 (Vulkan, DiscreteGpu)"));
        assert!(body.contains("Test crash in renderer"));
    }
}

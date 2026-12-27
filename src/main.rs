//! metadata-tui - Premium Rust Metadata Intelligence & Digital Forensics
//!
//! A comprehensive metadata analysis tool with both CLI and TUI interfaces.

use anyhow::Result;
use clap::{CommandFactory, Parser};
use metadata_tui::cli::{
    AnalyzeArgs, BatchArgs, Cli, Commands, GpsArgs, HashArgs, InfoArgs, OutputFormat,
};
use metadata_tui::config;
use metadata_tui::output::{BatchReport, OutputFormatter};
use metadata_tui::tui;
use metadata_tui::{analyze_batch, analyze_file, AnalysisResult, AppConfig, ScanningConfig};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use tokio::fs;

fn is_interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Load configuration (explicit --config must fail loudly if unreadable)
    let config_path = cli.config.clone();
    let config = match config_path.as_deref() {
        Some(path) => config::load_config_from(path).await?,
        None => config::load_config().await.unwrap_or_default(),
    };

    // If no subcommand provided, launch TUI (if interactive)
    if cli.command.is_none() {
        if is_interactive() {
            return tui::run(config, config_path).await;
        } else {
            // Non-interactive: show help
            Cli::command().print_help()?;
            println!();
            return Ok(());
        }
    }

    // Execute CLI command
    let cli_format = cli.format;
    let cli_output = cli.output;
    let command = cli.command.unwrap();
    match command {
        Commands::Analyze(args) => {
            let results = run_analyze(&args, &config).await?;
            output_results(&results, cli_format, cli_output.as_deref()).await?;
        }
        Commands::Gps(args) => {
            let results = run_gps(&args, &config).await?;
            output_gps_results(&results, cli_format, cli_output.as_deref()).await?;
        }
        Commands::Info(args) => {
            let results = run_info(&args, &config).await?;
            output_info_results(&results, cli_format, cli_output.as_deref()).await?;
        }
        Commands::Hash(args) => {
            let results = run_hash(&args, &config).await?;
            output_hash_results(&results, cli_format, cli_output.as_deref()).await?;
        }
        Commands::Batch(args) => {
            let results = run_batch(&args, &config).await?;
            output_batch_results(&results, cli_format, cli_output.as_deref()).await?;
        }
        Commands::Compare(args) => {
            let res1 = analyze_file(&args.file1, &config).await?;
            let res2 = analyze_file(&args.file2, &config).await?;
            let comparison =
                metadata_tui::analysis::compare_documents(&res1.document, &res2.document);
            let output = match cli_format {
                OutputFormat::Json => serde_json::to_string_pretty(&comparison)?,
                _ => format_comparison_text(&comparison),
            };
            emit(output, cli_output.as_deref()).await?;
        }
        Commands::Duplicates(args) => {
            let results = run_batch(&args, &config).await?;
            let dups = metadata_tui::analysis::find_duplicates(&results);
            let output = match cli_format {
                OutputFormat::Json => serde_json::to_string_pretty(&dups)?,
                _ => format_duplicates_text(&dups),
            };
            emit(output, cli_output.as_deref()).await?;
        }
        Commands::Timeline(args) => {
            let results = run_info(&args, &config).await?;
            let timelines: Vec<_> = results
                .iter()
                .map(|res| metadata_tui::analysis::build_timeline(&res.document, &res.file_info))
                .collect();
            let output = match cli_format {
                OutputFormat::Json => serde_json::to_string_pretty(&timelines)?,
                _ => format_timelines_text(&results, &timelines),
            };
            emit(output, cli_output.as_deref()).await?;
        }
        Commands::Identify(args) => {
            let paths =
                collect_paths(&args.paths, &args.recursive, &config.scanning, false).await?;
            let mut infos = Vec::new();
            for path in &paths {
                let info = metadata_tui::identify::identify_path(path).await?;
                infos.push((path.display().to_string(), info));
            }
            let output = match cli_format {
                OutputFormat::Json => serde_json::to_string_pretty(&infos)?,
                _ => format_identify_text(&infos),
            };
            emit(output, cli_output.as_deref()).await?;
        }
        Commands::Scan(args) => {
            let results = run_analyze(&args, &config).await?;
            output_results(&results, cli_format, cli_output.as_deref()).await?;
        }
        Commands::Formats => {
            list_formats();
        }
        Commands::Tui => {
            if is_interactive() {
                return tui::run(config, config_path).await;
            } else {
                eprintln!("TUI requires an interactive terminal");
                std::process::exit(1);
            }
        }
    }

    Ok(())
}

async fn emit(content: String, output_path: Option<&Path>) -> Result<()> {
    if let Some(path) = output_path {
        fs::write(path, content).await?;
    } else {
        println!("{content}");
    }
    Ok(())
}

fn format_comparison_text(c: &metadata_tui::model::Comparison) -> String {
    let mut out = String::new();
    out.push_str(&format!("hash_match: {}\n", c.hash_match));
    if let Some(d) = c.gps_distance_km {
        out.push_str(&format!("gps_distance_km: {d:.3}\n"));
    }
    out.push_str(&format!(
        "only_in_a: {}, only_in_b: {}, changed: {}, identical: {}\n",
        c.only_in_a.len(),
        c.only_in_b.len(),
        c.changed.len(),
        c.identical.len()
    ));
    for d in &c.changed {
        let va = d.value_a.as_deref().unwrap_or("-");
        let vb = d.value_b.as_deref().unwrap_or("-");
        out.push_str(&format!("  changed {name}: {va} -> {vb}\n", name = d.name));
    }
    for d in &c.only_in_a {
        out.push_str(&format!("  only in A: {}\n", d.name));
    }
    for d in &c.only_in_b {
        out.push_str(&format!("  only in B: {}\n", d.name));
    }
    out
}

fn format_duplicates_text(groups: &[metadata_tui::model::DuplicateGroup]) -> String {
    if groups.is_empty() {
        return "No duplicates found.\n".to_string();
    }
    let mut out = format!("Found {} duplicate group(s):\n", groups.len());
    for g in groups {
        out.push_str(&format!("\n{} ({} bytes):\n", g.sha256, g.size));
        for f in &g.files {
            out.push_str(&format!("  {}\n", f.display()));
        }
    }
    out
}

fn format_timelines_text(
    results: &[AnalysisResult],
    timelines: &[metadata_tui::model::Timeline],
) -> String {
    let mut out = String::new();
    for (res, tl) in results.iter().zip(timelines) {
        out.push_str(&format!("== {} ==\n", res.file_info.path.display()));
        for e in &tl.events {
            let when = e
                .time
                .map(|t| t.to_rfc3339())
                .unwrap_or_else(|| "unknown".to_string());
            out.push_str(&format!("  {when}  {}\n", e.label));
        }
        out.push('\n');
    }
    out
}

fn format_identify_text(infos: &[(String, metadata_tui::model::FormatInfo)]) -> String {
    let mut out = String::new();
    for (path, info) in infos {
        out.push_str(&format!(
            "{}: {} ({:?}, confidence {:.2})\n",
            path, info.name, info.family, info.confidence
        ));
        if let Some(sig) = &info.signature_match {
            out.push_str(&format!("  signature: {sig}\n"));
        }
        if let Some(mismatch) = &info.extension_mismatch {
            out.push_str(&format!("  extension mismatch: {mismatch}\n"));
        }
    }
    out
}

async fn run_paths(
    paths: &[PathBuf],
    recursive: &bool,
    config: &AppConfig,
) -> Result<Vec<AnalysisResult>> {
    let paths = collect_paths(paths, recursive, &config.scanning, true).await?;
    let mut results = Vec::with_capacity(paths.len());

    for path in &paths {
        results.push(analyze_file(path, config).await?);
    }

    Ok(results)
}

async fn run_analyze(args: &AnalyzeArgs, config: &AppConfig) -> Result<Vec<AnalysisResult>> {
    run_paths(&args.paths, &args.recursive, config).await
}

async fn run_gps(args: &GpsArgs, config: &AppConfig) -> Result<Vec<AnalysisResult>> {
    let paths = collect_paths(&args.paths, &args.recursive, &config.scanning, true).await?;
    let mut results = Vec::new();

    for path in &paths {
        #[cfg_attr(not(feature = "reverse-geocoding"), allow(unused_mut))]
        let mut result = analyze_file(path, config).await?;

        // Optional reverse geocoding (coordinates only, never the file)
        if args.geocode {
            #[cfg(feature = "reverse-geocoding")]
            {
                if let Some(ref mut gps) = result.gps {
                    if let (Some(lat), Some(lon)) = (gps.latitude, gps.longitude) {
                        let service = metadata_tui::geocoding::GeocodingService::new(
                            metadata_tui::geocoding::GeocodingProvider::Nominatim {
                                url: "https://nominatim.openstreetmap.org/reverse".to_string(),
                                email: None,
                            },
                            true,
                        );
                        eprintln!("Note: sending coordinates ({}, {}) to Nominatim for reverse geocoding.", lat, lon);
                        if let Some(addr) = service.reverse_geocode(lat, lon).await? {
                            gps.address = Some(addr.display_name);
                        }
                    }
                }
            }
        }

        results.push(result);
    }

    Ok(results)
}

async fn run_info(args: &InfoArgs, config: &AppConfig) -> Result<Vec<AnalysisResult>> {
    run_paths(&args.paths, &args.recursive, config).await
}

async fn run_hash(args: &HashArgs, config: &AppConfig) -> Result<Vec<AnalysisResult>> {
    run_paths(&args.paths, &args.recursive, config).await
}

async fn run_batch(args: &BatchArgs, config: &AppConfig) -> Result<Vec<AnalysisResult>> {
    let paths = collect_paths(&args.paths, &args.recursive, &config.scanning, true).await?;

    let results = analyze_batch(&paths, config, None).await?;

    Ok(results)
}

async fn collect_paths(
    paths: &[PathBuf],
    recursive: &bool,
    scanning: &ScanningConfig,
    known_only: bool,
) -> Result<Vec<PathBuf>> {
    let mut collected = Vec::new();

    for path in paths {
        if path.is_dir() {
            let walker = walkdir::WalkDir::new(path)
                .follow_links(scanning.follow_symlinks)
                .max_depth(if *recursive { usize::MAX } else { 1 });

            for entry in walker {
                let entry = entry?;
                if entry.file_type().is_file() && (!known_only || is_supported_format(entry.path()))
                {
                    collected.push(entry.path().to_path_buf());
                }
            }
        } else if path.is_file() {
            // Explicit paths are always analyzed; extension filtering is only
            // for directory scans.
            collected.push(path.clone());
        } else {
            anyhow::bail!("path does not exist: {}", path.display());
        }
    }

    Ok(collected)
}

fn is_supported_format(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| metadata_tui::extractor::is_known_extension(&ext.to_lowercase()))
}

fn list_formats() {
    use std::collections::BTreeMap;
    let reg = metadata_tui::extractor::registry();
    println!("Supported formats ({} extractors):", reg.len());
    let mut by_family: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in &reg {
        // The generic baseline matches every family; list it separately.
        let family = if e.id() == "generic:baseline" {
            "Generic".to_string()
        } else {
            e.families()
                .first()
                .map(|f| format!("{f:?}"))
                .unwrap_or_else(|| "Other".to_string())
        };
        by_family
            .entry(family)
            .or_default()
            .push(e.id().to_string());
    }
    for (family, ids) in by_family {
        println!("  {family}: {}", ids.join(", "));
    }
}

async fn output_results(
    results: &[AnalysisResult],
    format: OutputFormat,
    output_path: Option<&Path>,
) -> Result<()> {
    let output = match format {
        OutputFormat::Json => OutputFormatter::format_json(results, true)?,
        OutputFormat::Csv => BatchReport::generate_csv(results),
        OutputFormat::Text => OutputFormatter::format_text(results),
    };

    if let Some(path) = output_path {
        fs::write(path, output).await?;
    } else {
        println!("{}", output);
    }

    Ok(())
}

async fn output_gps_results(
    results: &[AnalysisResult],
    format: OutputFormat,
    output_path: Option<&Path>,
) -> Result<()> {
    let gps_data: Vec<_> = results
        .iter()
        .filter_map(|r| r.gps.as_ref())
        .filter(|g| g.has_coordinates())
        .cloned()
        .collect();

    let output = match format {
        OutputFormat::Json => OutputFormatter::format_gps_json(&gps_data, true)?,
        OutputFormat::Csv => OutputFormatter::format_gps_csv(results),
        OutputFormat::Text => OutputFormatter::format_gps_text(&gps_data),
    };

    if let Some(path) = output_path {
        fs::write(path, output).await?;
    } else {
        println!("{}", output);
    }

    Ok(())
}

async fn output_info_results(
    results: &[AnalysisResult],
    format: OutputFormat,
    output_path: Option<&Path>,
) -> Result<()> {
    let file_infos: Vec<_> = results.iter().map(|r| &r.file_info).collect();

    let output = match format {
        OutputFormat::Json => OutputFormatter::format_info_json(&file_infos, true)?,
        OutputFormat::Csv => OutputFormatter::format_info_csv(results),
        OutputFormat::Text => OutputFormatter::format_info_text(&file_infos),
    };

    if let Some(path) = output_path {
        fs::write(path, output).await?;
    } else {
        println!("{}", output);
    }

    Ok(())
}

async fn output_hash_results(
    results: &[AnalysisResult],
    format: OutputFormat,
    output_path: Option<&Path>,
) -> Result<()> {
    let hashes: Vec<_> = results.iter().map(|r| (&r.file_info, &r.hashes)).collect();

    let output = match format {
        OutputFormat::Json => OutputFormatter::format_hash_json(&hashes, true)?,
        OutputFormat::Csv => OutputFormatter::format_hash_csv(results),
        OutputFormat::Text => OutputFormatter::format_hash_text(&hashes),
    };

    if let Some(path) = output_path {
        fs::write(path, output).await?;
    } else {
        println!("{}", output);
    }

    Ok(())
}

async fn output_batch_results(
    results: &[AnalysisResult],
    format: OutputFormat,
    output_path: Option<&Path>,
) -> Result<()> {
    let output = match format {
        OutputFormat::Json => OutputFormatter::format_json(results, true)?,
        OutputFormat::Csv => BatchReport::generate_csv(results),
        OutputFormat::Text => OutputFormatter::format_text(results),
    };

    if let Some(path) = output_path {
        fs::write(path, output).await?;
    } else {
        println!("{}", output);
    }

    Ok(())
}

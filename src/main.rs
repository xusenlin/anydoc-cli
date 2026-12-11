use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anydoc::{ConvertError, Format};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
anydoc - Convert documents (Word, PowerPoint, Excel, OpenDocument, RTF, EPUB, CSV, PDF) to Markdown

USAGE:
    anydoc <file> [OPTIONS]

OPTIONS:
    -f, --format <fmt>     Explicit input format (doc, docx, odt, pdf, ppt, pptx, rtf, epub, xls, xlsx, ods, odp, csv)
    -o, --output <file>    Write Markdown output to a file instead of stdout
        --offset <bytes>   Start output at UTF-8 safe byte offset (default: 0)
        --limit <bytes>    Maximum output bytes to emit (default: unlimited)
        --assets <dir>     Extract embedded document assets (images, etc.) into directory
    -q, --quiet            Suppress status/summary messages on stderr
    -V, --version          Print version information
    -h, --help             Print this help message
";

struct CliOptions {
    input: PathBuf,
    output: Option<PathBuf>,
    format: Option<Format>,
    assets: Option<PathBuf>,
    offset: usize,
    limit: Option<usize>,
    quiet: bool,
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1).collect()) {
        Ok(Action::Help) => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Ok(Action::Version) => {
            println!("anydoc {VERSION}");
            ExitCode::SUCCESS
        }
        Ok(Action::Run(opts)) => match run(&opts) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Err(msg) => {
            eprintln!("error: {msg}\n\nRun `anydoc --help` for usage.");
            ExitCode::from(2)
        }
    }
}

enum Action {
    Help,
    Version,
    Run(CliOptions),
}

fn parse_args(args: Vec<String>) -> Result<Action, String> {
    if args.is_empty() {
        return Ok(Action::Help);
    }

    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut format: Option<Format> = None;
    let mut assets: Option<PathBuf> = None;
    let mut offset: usize = 0;
    let mut limit: Option<usize> = None;
    let mut quiet = false;
    let mut positional_only = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if !positional_only {
            match arg {
                "-h" | "--help" => return Ok(Action::Help),
                "-V" | "--version" => return Ok(Action::Version),
                "-q" | "--quiet" => {
                    quiet = true;
                    i += 1;
                    continue;
                }
                "--" => {
                    positional_only = true;
                    i += 1;
                    continue;
                }
                "-o" | "--output" => {
                    i += 1;
                    let val = args
                        .get(i)
                        .ok_or_else(|| format!("missing value for {arg}"))?;
                    output = Some(PathBuf::from(val));
                    i += 1;
                    continue;
                }
                "-f" | "--format" => {
                    i += 1;
                    let val = args
                        .get(i)
                        .ok_or_else(|| format!("missing value for {arg}"))?;
                    format = Some(parse_format(val)?);
                    i += 1;
                    continue;
                }
                "--assets" => {
                    i += 1;
                    let val = args
                        .get(i)
                        .ok_or_else(|| "missing value for --assets".to_string())?;
                    assets = Some(PathBuf::from(val));
                    i += 1;
                    continue;
                }
                "--offset" => {
                    i += 1;
                    let val = args
                        .get(i)
                        .ok_or_else(|| "missing value for --offset".to_string())?;
                    offset = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --offset value: {val}"))?;
                    i += 1;
                    continue;
                }
                "--limit" => {
                    i += 1;
                    let val = args
                        .get(i)
                        .ok_or_else(|| "missing value for --limit".to_string())?;
                    let n = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --limit value: {val}"))?;
                    limit = Some(n);
                    i += 1;
                    continue;
                }
                _ if arg.starts_with("--output=") => {
                    output = Some(PathBuf::from(&arg["--output=".len()..]));
                    i += 1;
                    continue;
                }
                _ if arg.starts_with("--format=") => {
                    format = Some(parse_format(&arg["--format=".len()..])?);
                    i += 1;
                    continue;
                }
                _ if arg.starts_with("--assets=") => {
                    assets = Some(PathBuf::from(&arg["--assets=".len()..]));
                    i += 1;
                    continue;
                }
                _ if arg.starts_with("--offset=") => {
                    let val = &arg["--offset=".len()..];
                    offset = val
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --offset value: {val}"))?;
                    i += 1;
                    continue;
                }
                _ if arg.starts_with("--limit=") => {
                    let val = &arg["--limit=".len()..];
                    limit = Some(
                        val.parse::<usize>()
                            .map_err(|_| format!("invalid --limit value: {val}"))?,
                    );
                    i += 1;
                    continue;
                }
                _ if arg.starts_with('-') => {
                    return Err(format!("unknown flag: {arg}"));
                }
                _ => {}
            }
        }

        if input.is_some() {
            return Err(format!("unexpected extra argument: {arg}"));
        }
        input = Some(PathBuf::from(arg));
        i += 1;
    }

    let input = input.ok_or_else(|| "missing input file path".to_string())?;
    Ok(Action::Run(CliOptions {
        input,
        output,
        format,
        assets,
        offset,
        limit,
        quiet,
    }))
}

fn parse_format(name: &str) -> Result<Format, String> {
    Format::from_extension(name.trim().trim_start_matches('.'))
        .ok_or_else(|| format!("unsupported format: {name}"))
}

fn slice_utf8(text: &str, offset: usize, limit: Option<usize>) -> (&str, usize, usize) {
    let total = text.len();
    if offset >= total {
        return ("", total, total);
    }
    let mut start = offset;
    while start < total && !text.is_char_boundary(start) {
        start += 1;
    }
    let mut end = match limit {
        Some(lim) => start.saturating_add(lim).min(total),
        None => total,
    };
    while end > start && !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[start..end], start, end)
}

fn run(opts: &CliOptions) -> Result<(), ConvertError> {
    let bytes = std::fs::read(&opts.input)?;
    let format = opts
        .format
        .or_else(|| Format::from_bytes(&bytes))
        .or_else(|| Format::from_path(&opts.input))
        .ok_or_else(|| {
            ConvertError::Unsupported(format!(
                "unrecognized file content and extension: {}",
                opts.input.display()
            ))
        })?;

    let markdown = anydoc::to_markdown_bytes(&bytes, format)?;
    let total_bytes = markdown.len();
    let (chunk, start, end) = slice_utf8(&markdown, opts.offset, opts.limit);

    match &opts.output {
        Some(out_path) => {
            if let Some(parent) = out_path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(out_path, chunk.as_bytes())?;
        }
        None => {
            let mut stdout = io::stdout().lock();
            stdout.write_all(chunk.as_bytes())?;
            stdout.flush()?;
        }
    }

    if let Some(dir) = &opts.assets {
        extract_assets(&opts.input, &bytes, format, dir, opts.quiet)?;
    }

    if !opts.quiet && (opts.offset > 0 || opts.limit.is_some()) {
        if end < total_bytes {
            eprintln!(
                "bytes {start}..{end} of {total_bytes} (pass --offset {end} to continue)"
            );
        } else {
            eprintln!("bytes {start}..{end} of {total_bytes} (end)");
        }
    }

    Ok(())
}

fn extract_assets(
    input: &Path,
    bytes: &[u8],
    format: Format,
    dir: &Path,
    quiet: bool,
) -> Result<(), ConvertError> {
    let document = anydoc::to_document(bytes, format)?;
    std::fs::create_dir_all(dir)?;
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    for asset in &document.assets {
        let (kind, subtype) = asset.media_type.split_once('/').unwrap_or(("", ""));
        let ext: String = match kind {
            "image" => subtype
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect(),
            _ => "bin".to_string(),
        };
        let ext = if ext.is_empty() { "bin" } else { ext.as_str() };
        std::fs::write(
            dir.join(format!("{stem}-{}.{ext}", asset.id.0)),
            &asset.bytes,
        )?;
    }
    if !quiet {
        eprintln!("wrote {} assets to {}", document.assets.len(), dir.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_utf8_respects_boundaries() {
        let s = "你好世界abc";
        // "你" is 3 bytes, "好" is 3 bytes.
        let (chunk, start, end) = slice_utf8(s, 0, Some(4));
        assert_eq!(chunk, "你");
        assert_eq!((start, end), (0, 3));

        let (chunk2, start2, end2) = slice_utf8(s, 3, Some(6));
        assert_eq!(chunk2, "好世");
        assert_eq!((start2, end2), (3, 9));
    }

    #[test]
    fn parse_args_handles_flags_and_equals() {
        let act = parse_args(vec![
            "report.docx".into(),
            "--format=docx".into(),
            "--offset".into(),
            "100".into(),
            "--limit=2048".into(),
            "-q".into(),
        ])
        .unwrap();
        let Action::Run(opts) = act else {
            panic!("expected Run");
        };
        assert_eq!(opts.input, PathBuf::from("report.docx"));
        assert_eq!(opts.format, Some(Format::Docx));
        assert_eq!(opts.offset, 100);
        assert_eq!(opts.limit, Some(2048));
        assert!(opts.quiet);
    }
}

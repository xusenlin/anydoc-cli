# anydoc-cli

Standalone, zero-dependency Rust CLI binary for converting Word (`.doc`, `.docx`), PowerPoint (`.ppt`, `.pptx`), Excel (`.xls`, `.xlsx`, `.xlsb`), OpenDocument (`.odt`, `.ods`, `.odp`), RTF, EPUB, CSV, and text-based PDF files to clean GitHub-Flavored Markdown — powered by [`firecrawl/anydoc`](https://github.com/firecrawl/anydoc).

## Usage

```bash
# Convert document to stdout
anydoc report.docx

# Write Markdown to a file
anydoc report.pdf -o report.md

# Paginate large output by UTF-8 safe byte offset/limit
anydoc manual.pdf --offset 0 --limit 65536

# Explicitly specify format (useful for CSV or extensionless files)
anydoc data.csv -f csv

# Extract embedded images/assets
anydoc deck.pptx --assets ./assets
```

## Build from source

```bash
cargo build --release
```

## Release

Push a semver tag (`git tag v0.1.0 && git push origin v0.1.0`) to automatically build and publish precompiled binaries (`darwin-arm64`, `darwin-x64`, `windows-amd64.exe`, `linux-amd64`) and `checksums.txt` via GitHub Actions.

## License

MIT

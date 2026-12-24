<p align="center"><img src=".github/readme.png" alt="Sekai, a markdown file open as it reads" width="100%"></p>

# Sekai 世界

[Download](https://github.com/alkaline-software/sekai/releases/latest) · [Changelog](CHANGELOG.md)

Every text file on your machine, in one quiet window. Sekai opens markdown and Quarto, Word, Excel and PowerPoint, LaTeX and Typst, code, tables and notebooks, and shows PDFs and web pages.

- **Rendered and raw.** A file that can be drawn as it reads is written in as it reads, formulas, tables and pictures in place. One press shows it as it is written.
- **Tools for the file you are in.** What it needs most in one row over the page, the rest a press away under it, and its headings or pages beside it.
- **Sublime Text's keys**, each one yours to change.
- **A new file is a file.** Pick a kind or type a name, choose where it goes, and write: it is saved before the first word.
- **Older Office files too.** `.doc`, `.xls` and `.ppt` open as pages, sheets and slides, and are saved as the kind Office writes now.
- **Default apps, settled in one place.** Choose what opens each kind of file, for any app on your Mac.

For Macs, Apple silicon and Intel. An Alkaline Software app, MIT licensed.

## Build

```
cargo build -p sekai-app && ./target/debug/Sekai
```

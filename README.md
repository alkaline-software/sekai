<p align="center"><img src=".github/readme.gif" alt="Sekai's window with five files in its tabs. Markdown typed is drawn as it reads, and one press shows it as it is written; a word of a Word page is written over; a number typed in a sheet changes its total; another slide is picked and its chart stands up; code shows in its colors. Each kind of file is named at the right as it plays." width="100%"></p>

# Sekai 世界

[Download](https://github.com/alkaline-software/sekai/releases/latest) · [Changelog](CHANGELOG.md)

Every text file on your machine, in one quiet window. Sekai opens markdown and Quarto, Word, Excel and PowerPoint, LaTeX and Typst, code, tables and notebooks, and shows PDFs and web pages.

- **Rendered and raw.** A file that can be drawn as it reads is written in as it reads, formulas, tables and pictures in place. One press shows it as it is written.
- **Tools for the file you are in.** What it needs most in one row over the page, the rest a press away under it, and its headings or pages beside it.
- **Sublime Text's keys**, each one yours to change.
- **A new file is a file.** Pick a kind or type a name, choose where it goes, and write: it is saved before the first word.
- **Older Office files too.** `.doc`, `.xls` and `.ppt` open as pages, sheets and slides, and are saved as the kind Office writes now.
- **Default apps, settled in one place.** Choose what opens each kind of file, for any app on your Mac.

For Macs, Apple silicon and Intel. An Alkaline Software app, MIT licensed. What it is made with is in [the notices](crates/sekai-app/assets/licenses.txt), which the app shows too (Settings, About, Licenses).

## Build

```
cargo build -p sekai-app && ./target/debug/Sekai
```

## Good to know

We do our best to keep your files safe and correct. Keep a copy of anything important; you use Sekai at your own risk.

Microsoft, Word, Excel and PowerPoint are trademarks of the Microsoft group of companies. Sekai is an independent app and is not affiliated with Microsoft.

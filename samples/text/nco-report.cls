%% nco-report.cls
%% Document class for Northwind Coastal Observatory technical reports.
%% A fictional class written as a sample. Loads article and adds a title
%% block, a draft watermark option, running heads and a report-number field.
\NeedsTeXFormat{LaTeX2e}[2020/10/01]
\ProvidesClass{nco-report}[2026/11/30 v1.3 Northwind Coastal Observatory report class]

%% ---- Options -------------------------------------------------------------
\newif\if@nco@draft \@nco@draftfalse
\newif\if@nco@cjk \@nco@cjkfalse
\newcommand\nco@papersize{a4paper}

\DeclareOption{draft}{\@nco@drafttrue\PassOptionsToClass{draft}{article}}
\DeclareOption{final}{\@nco@draftfalse}
\DeclareOption{cjk}{\@nco@cjktrue}
\DeclareOption{letter}{\renewcommand\nco@papersize{letterpaper}}
\DeclareOption{a4}{\renewcommand\nco@papersize{a4paper}}
\DeclareOption*{\PassOptionsToClass{\CurrentOption}{article}}
\ExecuteOptions{final,a4}
\ProcessOptions\relax

\LoadClass[11pt,\nco@papersize]{article}

%% ---- Packages ------------------------------------------------------------
\RequirePackage{iftex}
\RequireXeTeX
\RequirePackage{fontspec}
\RequirePackage[margin=2.4cm,headheight=14pt]{geometry}
\RequirePackage{fancyhdr}
\RequirePackage{xcolor}
\RequirePackage{titlesec}
\RequirePackage{etoolbox}

\if@nco@cjk
  \RequirePackage{xeCJK}
  \xeCJKsetup{AutoFakeSlant=true}
  \IfFontExistsTF{Noto Serif CJK SC}
    {\setCJKmainfont{Noto Serif CJK SC}\setCJKsansfont{Noto Sans CJK SC}\setCJKmonofont{Noto Sans Mono CJK SC}}
    {\IfFontExistsTF{Songti SC}
      {\setCJKmainfont{Songti SC}\setCJKsansfont{PingFang SC}\setCJKmonofont{PingFang SC}}{}}
  % Hangul is not in the Chinese fonts: fall back to a Korean face
  \IfFontExistsTF{Apple SD Gothic Neo}
    {\setCJKfallbackfamilyfont{\CJKrmdefault}{Apple SD Gothic Neo}\xeCJKsetup{AutoFallBack=true}}{}
\fi

\if@nco@draft
  \RequirePackage{draftwatermark}
  \SetWatermarkText{DRAFT}
  \SetWatermarkScale{1.2}
  \SetWatermarkColor[gray]{0.92}
\fi

%% ---- Colors and headings -------------------------------------------------
\definecolor{ncoblue}{HTML}{1F3A5F}
\definecolor{ncosand}{HTML}{E9DFC9}

\titleformat{\section}{\Large\bfseries\color{ncoblue}}{\thesection}{0.8em}{}
\titleformat{\subsection}{\large\bfseries\color{ncoblue}}{\thesubsection}{0.6em}{}
\titlespacing*{\section}{0pt}{2.2ex plus 1ex minus .2ex}{1.2ex}

%% ---- Report metadata -----------------------------------------------------
\newcommand\reportnumber[1]{\gdef\nco@reportnumber{#1}}
\newcommand\nco@reportnumber{NCO-TR-XXXX}
\newcommand\affiliation[1]{\gdef\nco@affiliation{#1}}
\newcommand\nco@affiliation{}
\newcommand\keywords[1]{\gdef\nco@keywords{#1}}
\newcommand\nco@keywords{}

\renewcommand\maketitle{%
  \thispagestyle{plain}%
  \begingroup
    \renewcommand\and{\unskip,\ }%
    \noindent\colorbox{ncosand}{\parbox{\dimexpr\linewidth-2\fboxsep}{%
      \vspace{0.6em}%
      {\small\sffamily\color{ncoblue}\nco@reportnumber\hfill\@date}\par
      \vspace{0.8em}%
      {\LARGE\bfseries\@title\par}%
      \vspace{0.6em}%
      {\large\@author\par}%
      \ifx\nco@affiliation\@empty\else{\small\itshape\nco@affiliation\par}\fi
      \vspace{0.6em}}}%
    \par\vspace{1.5em}%
  \endgroup
  \global\let\maketitle\relax
}

\newenvironment{keywordlist}{\par\noindent\textbf{Keywords:}\ }{\par}

\AtEndPreamble{%
  \pagestyle{fancy}
  \fancyhf{}
  \fancyhead[L]{\small\color{ncoblue}\nco@reportnumber}
  \fancyhead[R]{\small\leftmark}
  \fancyfoot[C]{\small\thepage}
  \renewcommand\headrulewidth{0.4pt}
}

\endinput

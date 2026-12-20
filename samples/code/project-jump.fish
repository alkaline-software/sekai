# project-jump.fish: jump between projects, with per-project environments.
#
# Part of the fictional Ollerton Studio's shared shell setup. Put it in
# ~/.config/fish/conf.d/ and run `pj` with part of a project's name.

set -gx PJ_ROOTS ~/code ~/work/ollerton ~/src
set -q PJ_HISTORY; or set -gx PJ_HISTORY ~/.local/share/pj/history
set -g __pj_version 2.1.0

abbr -a pjl 'pj --list'
abbr -a pjr --set-cursor 'pj --recent % | head -n 5'
abbr -a gco 'git checkout'
abbr -a --position anywhere -- -C '--color=always'

function __pj_projects --description 'Every folder under the roots that has a .git'
    for root in $PJ_ROOTS
        test -d $root; or continue
        for dir in $root/*/
            test -d $dir/.git; and string trim --right --chars=/ -- $dir
        end
    end
end

function __pj_score --argument-names query path
    # Lower is better: exact name 0, prefix 1, substring 2, fuzzy 3, none 9.
    set -l name (path basename $path | string lower)
    set -l q (string lower -- $query)
    if test "$name" = "$q"
        echo 0
    else if string match -q -- "$q*" $name
        echo 1
    else if string match -q -- "*$q*" $name
        echo 2
    else if string match -qr -- (string join '.*' (string split '' -- $q)) $name
        echo 3
    else
        echo 9
    end
end

function __pj_remember --argument-names dir
    mkdir -p (path dirname $PJ_HISTORY)
    set -l now (date +%s)
    # Keep the last 200 visits, newest last, one "epoch<TAB>path" per line.
    begin
        test -f $PJ_HISTORY; and string match -v -- "*\t$dir" < $PJ_HISTORY | tail -n 199
        printf '%s\t%s\n' $now $dir
    end > $PJ_HISTORY.tmp; and mv $PJ_HISTORY.tmp $PJ_HISTORY
end

function __pj_load_env --description 'Read KEY=value lines from .pj.env into the session'
    set -l file $argv[1]/.pj.env
    test -f $file; or return 0
    while read -l line
        switch $line
            case '#*' ''
                continue
            case '*=*'
                set -l kv (string split -m 1 = -- $line)
                set -l key (string trim -- $kv[1])
                set -l value (string trim --chars='"\' ' -- $kv[2])
                if string match -qr '^[A-Za-z_][A-Za-z0-9_]*$' -- $key
                    set -gx $key (string replace -a '$HOME' $HOME -- $value)
                    set -a __pj_loaded $key
                else
                    echo (set_color yellow)"pj: skipping bad key '$key' in $file"(set_color normal) >&2
                end
            case '*'
                echo "pj: cannot read line: $line" >&2
        end
    end < $file
end

function pj --description 'Jump to a project'
    argparse -n pj 'l/list' 'r/recent' 'h/help' 'q/quiet' -- $argv
    or return 2

    if set -q _flag_help
        printf '%s\n' \
            "pj $__pj_version: jump to a project" \
            "  pj NAME       go to the best match for NAME" \
            "  pj -l         list projects" \
            "  pj -r         recent projects, newest first"
        return 0
    end

    if set -q _flag_list
        __pj_projects | string replace -r "^$HOME" '~' | sort
        return
    end

    if set -q _flag_recent
        test -f $PJ_HISTORY; or return 1
        begin; tac $PJ_HISTORY 2>/dev/null; or tail -r $PJ_HISTORY; end | while read -l -d \t epoch dir
            set -l ago (math --scale=0 "($(date +%s) - $epoch) / 3600")
            printf '%-40s %4sh ago\n' (string replace -r "^$HOME" '~' -- $dir) $ago
        end
        return
    end

    set -l query (string join ' ' -- $argv)
    if test -z "$query"
        cd (path resolve ~/code); and return
    end

    set -l best
    set -l best_score 9
    for p in (__pj_projects)
        set -l s (__pj_score $query $p)
        if test $s -lt $best_score
            set best $p
            set best_score $s
        end
    end

    if test -z "$best"
        echo (set_color red)"pj: nothing matches “$query” 🤷"(set_color normal) >&2
        return 1
    end

    # Unset what the last project loaded before loading the new one.
    for key in $__pj_loaded
        set -e $key
    end
    set -g __pj_loaded

    cd $best; or return
    __pj_remember $best
    __pj_load_env $best

    set -l branch (git branch --show-current 2>/dev/null; or echo '-')
    set -l dirty (count (git status --porcelain 2>/dev/null))
    set -q _flag_quiet; or printf '%s%s%s on %s%s%s, %d changed, env: %s\n' (set_color --bold) (path basename $best) (set_color normal) (set_color cyan) $branch (set_color normal) $dirty (string join ', ' -- $__pj_loaded; or echo none)
end

function __pj_complete
    for p in (__pj_projects)
        printf '%s\t%s\n' (path basename $p) (string replace -r "^$HOME" '~' -- (path dirname $p))
    end
end
complete -c pj -f -a '(__pj_complete)'
complete -c pj -s l -l list -d 'List projects'
complete -c pj -s r -l recent -d 'Recent projects'
complete -c pj -s q -l quiet -d 'Say nothing after the jump'

# Greetings by locale, with a switch on the first two letters of $LANG.
function __pj_greet --on-event fish_prompt
    functions -e __pj_greet
    set -l lang (string sub -l 2 -- $LANG)
    switch $lang
        case ja
            set -f hello 'おかえりなさい'
        case zh
            set -f hello '欢迎回来'
        case ko
            set -f hello '다시 오신 것을 환영합니다'
        case he
            set -f hello 'ברוך שובך'
        case ar
            set -f hello 'مرحبا بعودتك'
        case '*'
            set -f hello 'Welcome back'
    end
    set -l n (count (__pj_projects))
    echo "$hello · $n projects under "(string join ', ' -- (string replace -r "^$HOME" '~' -- $PJ_ROOTS))" · type pj NAME to jump, pj -r for recent ones, pj -l for the full list, and keep a .pj.env file in a project's root folder to set its environment variables each time you jump in."
end

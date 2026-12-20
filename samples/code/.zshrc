# ~/.zshrc for a fictional developer, Tomasz Wierzbicki-Nakamura.
# Interactive shells only; environment that scripts need lives in ~/.zshenv.

# Profile startup with: ZPROF=1 zsh -i -c exit
[[ -n $ZPROF ]] && zmodload zsh/zprof

typeset -U path fpath cdpath
path=(
  ~/.local/bin(N-/)
  ~/.cargo/bin(N-/)
  /opt/homebrew/{bin,sbin}(N-/)
  $path
)
fpath=(~/.zsh/functions(N-/) ~/.zsh/completions(N-/) $fpath)
cdpath=(. ~/code ~/work)

export EDITOR=${${commands[nvim]:+nvim}:-vim}
export PAGER='less' LESS='-FiMRX --mouse --incsearch'
export LANG=${LANG:-en_US.UTF-8}

# History: big, shared, without duplicates or lines that start with a space.
HISTFILE=${XDG_STATE_HOME:-~/.local/state}/zsh/history
HISTSIZE=100000 SAVEHIST=100000
[[ -d ${HISTFILE:h} ]] || mkdir -p ${HISTFILE:h}
setopt share_history hist_ignore_all_dups hist_ignore_space hist_reduce_blanks extended_history
setopt auto_cd auto_pushd pushd_ignore_dups extended_glob interactive_comments no_beep

# Completion, cached once a day: the (#qN.mh+24) glob is empty when the
# dump is fresh, so compinit skips the security check.
autoload -Uz compinit
if [[ -n ${ZDOTDIR:-~}/.zcompdump(#qN.mh+24) ]]; then
  compinit
else
  compinit -C
fi
zstyle ':completion:*' menu select
zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}' 'r:|[._-]=* r:|=*'
zstyle ':completion:*' list-colors ${(s.:.)LS_COLORS}
zstyle ':completion:*:descriptions' format '%F{yellow}── %d ──%f'
zstyle ':completion:*:*:kill:*:processes' command 'ps -u $USER -o pid,%cpu,tty,cputime,cmd'
zstyle ':completion:*' cache-path ${XDG_CACHE_HOME:-~/.cache}/zsh/zcompcache

# Prompt: path, git branch from vcs_info, and the last status when nonzero.
autoload -Uz vcs_info add-zsh-hook
zstyle ':vcs_info:*' enable git
zstyle ':vcs_info:git:*' formats ' %F{magenta}%b%f%c%u'
zstyle ':vcs_info:git:*' actionformats ' %F{magenta}%b%f|%F{red}%a%f'
zstyle ':vcs_info:*' check-for-changes true
zstyle ':vcs_info:*' stagedstr '%F{green}+%f' unstagedstr '%F{red}*%f'
add-zsh-hook precmd vcs_info
setopt prompt_subst
PROMPT='%F{cyan}%(4~|…/%3~|%~)%f${vcs_info_msg_0_} %(?..%F{red}[%?]%f )%# '
RPROMPT='%F{240}%D{%H:%M}%f'

# Time any command that takes longer than five seconds.
_cmd_started() { typeset -g _t0=$EPOCHREALTIME }
_cmd_finished() {
  (( ${+_t0} )) || return
  local -F took=$(( EPOCHREALTIME - _t0 ))
  (( took > 5 )) && print -P "%F{240}took ${(l:6:)$(printf %.1f $took)}s%f"
  unset _t0
}
zmodload zsh/datetime
add-zsh-hook preexec _cmd_started
add-zsh-hook precmd _cmd_finished

# Aliases, global aliases and suffix aliases.
alias ls='ls -G' ll='ls -lAhG' la='ls -AG'
alias g=git gs='git status -sb' gl='git log --oneline --graph --decorate -20'
alias -g L='| less' G='| grep -i' J='| jq .' C='| pbcopy'
alias -s {md,txt,qmd}=$EDITOR {png,jpg,pdf}=open json='jq . <'

# Functions.
mkcd() { mkdir -p -- "$1" && cd -- "$1" }
extract() {
  local f=$1
  [[ -f $f ]] || { print -u2 "no such file: $f"; return 1 }
  case ${(L)f} in
    *.tar.gz|*.tgz) tar xzf $f ;;
    *.tar.xz) tar xJf $f ;;
    *.zip) unzip -q $f ;;
    *.7z) 7z x $f ;;
    *) print -u2 "unknown archive: ${f:e}"; return 2 ;;
  esac
}
autoload -Uz zmv zcalc

# Keys: emacs mode, with history search on the arrows.
bindkey -e
autoload -Uz up-line-or-beginning-search down-line-or-beginning-search
zle -N up-line-or-beginning-search
zle -N down-line-or-beginning-search
bindkey '^[[A' up-line-or-beginning-search '^[[B' down-line-or-beginning-search
bindkey '^[[1;3D' backward-word '^[[1;3C' forward-word

# Per-machine settings and secrets stay out of this file.
for rc in ~/.zshrc.local(N) ~/.zsh/conf.d/*.zsh(N); do source $rc; done

# Greeting in the session's language, once a day.
() {
  local stamp=${XDG_CACHE_HOME:-~/.cache}/zsh/greeted-$(date +%F)
  [[ -e $stamp ]] && return
  mkdir -p ${stamp:h} && : > $stamp
  local -A hi=(en 'Good morning' ja 'おはよう' zh '早上好' ko '좋은 아침' pl 'Dzień dobry' he 'בוקר טוב')
  print -P "%F{yellow}${hi[${LANG%%_*}]:-$hi[en]}, ${USER} ☕%f"
}

[[ -n $ZPROF ]] && zprof

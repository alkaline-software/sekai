" todo-highlight.vim: highlight and collect TODO-style notes in any buffer.
"
" Maintainer: Rosalind Achterberg (fictional) <rosalind@example.test>
" Version:    0.9.3
" License:    MIT
"
" Marks TODO, FIXME, HACK, NOTE and their translations (待办, 修正, やること,
" 할일), lists them in the location list, and keeps counts in the statusline.

if exists('g:loaded_todo_highlight') || &compatible || v:version < 802
  finish
endif
let g:loaded_todo_highlight = 1

let s:save_cpo = &cpo
set cpo&vim

" Settings with defaults; a user sets g:todo_highlight_* before this loads.
let g:todo_highlight_words = get(g:, 'todo_highlight_words', {
      \ 'TODO':  {'group': 'TodoHlTodo',  'priority': 2, 'aliases': ['待办', 'やること', '할일', 'À FAIRE']},
      \ 'FIXME': {'group': 'TodoHlFixme', 'priority': 3, 'aliases': ['修正', '要修正', 'צריך לתקן']},
      \ 'HACK':  {'group': 'TodoHlHack',  'priority': 1, 'aliases': []},
      \ 'NOTE':  {'group': 'TodoHlNote',  'priority': 0, 'aliases': ['注意', 'メモ', 'ملاحظة']},
      \ })
let g:todo_highlight_ignore = get(g:, 'todo_highlight_ignore', ['help', 'qf', 'netrw', 'fugitive'])
let g:todo_highlight_sign = get(g:, 'todo_highlight_sign', '▶')

" Highlight groups, linked by default so colorschemes take over.
function! s:define_highlights() abort
  highlight default TodoHlTodo  term=bold cterm=bold ctermfg=0 ctermbg=214 gui=bold guifg=#1d1d1d guibg=#ffaf00
  highlight default TodoHlFixme term=bold,reverse cterm=bold ctermfg=15 ctermbg=160 gui=bold guifg=#ffffff guibg=#d70000
  highlight default TodoHlHack  term=underline cterm=italic,underline ctermfg=141 gui=italic,undercurl guisp=#af87ff
  highlight default link TodoHlNote Comment
  highlight default link TodoHlSign SignColumn
endfunction

" One pattern for all words and aliases, very magic, word-bounded where the
" word is Latin. CJK words have no word boundaries, so they get none.
function! s:pattern() abort
  let l:parts = []
  for [l:word, l:spec] in items(g:todo_highlight_words)
    call add(l:parts, '<' . l:word . '>')
    for l:alias in l:spec.aliases
      call add(l:parts, l:alias =~# '^\w\+$' ? '<' . l:alias . '>' : escape(l:alias, '\/.*$^~[]'))
    endfor
  endfor
  return '\v(' . join(l:parts, '|') . ')(\(\w+\))?:?'
endfunction

function! s:group_for(text) abort
  for [l:word, l:spec] in items(g:todo_highlight_words)
    if a:text =~# '^' . l:word || index(l:spec.aliases, matchstr(a:text, '^\S\+\ze:\?')) >= 0
      return l:spec.group
    endif
  endfor
  return 'TodoHlNote'
endfunction

" Apply matches to the current window; matchadd() ids live in w:.
function! s:apply() abort
  if index(g:todo_highlight_ignore, &filetype) >= 0 || &buftype !=# ''
    return
  endif
  call s:clear()
  let w:todo_hl_ids = []
  for [l:word, l:spec] in items(g:todo_highlight_words)
    let l:alts = [l:word] + l:spec.aliases
    let l:pat = '\v(' . join(map(copy(l:alts), {_, a -> a =~# '^\w\+$' ? '<' . a . '>' : escape(a, '\/.*$^~[]')}), '|') . ')(\(\w+\))?:'
    call add(w:todo_hl_ids, matchadd(l:spec.group, l:pat, 10 + l:spec.priority))
  endfor
endfunction

function! s:clear() abort
  for l:id in get(w:, 'todo_hl_ids', [])
    silent! call matchdelete(l:id)
  endfor
  unlet! w:todo_hl_ids
endfunction

" Collect every note in the buffer into the location list, sorted by priority.
function! s:collect(bang) abort
  let l:items = []
  let l:pat = s:pattern()
  for l:lnum in range(1, line('$'))
    let l:line = getline(l:lnum)
    let l:col = match(l:line, l:pat)
    if l:col < 0
      continue
    endif
    let l:text = strpart(l:line, l:col)
    let l:group = s:group_for(l:text)
    let l:prio = 0
    for l:spec in values(g:todo_highlight_words)
      if l:spec.group ==# l:group | let l:prio = l:spec.priority | endif
    endfor
    call add(l:items, {'bufnr': bufnr('%'), 'lnum': l:lnum, 'col': l:col + 1, 'text': trim(l:text), 'type': l:prio >= 3 ? 'E' : l:prio >= 2 ? 'W' : 'I', 'nr': l:prio})
  endfor
  if !a:bang
    call sort(l:items, {a, b -> a.nr == b.nr ? a.lnum - b.lnum : b.nr - a.nr})
  endif
  call setloclist(0, [], ' ', {'title': printf('Notes in %s (%d)', expand('%:t'), len(l:items)), 'items': l:items})
  if empty(l:items)
    echohl WarningMsg | echo 'No notes here. 何もありません。' | echohl None
  else
    lopen
  endif
  let b:todo_hl_count = len(l:items)
endfunction

" For the statusline: %{TodoHighlightCount()}
function! TodoHighlightCount() abort
  let l:n = get(b:, 'todo_hl_count', -1)
  return l:n <= 0 ? '' : printf('%s %d', g:todo_highlight_sign, l:n)
endfunction

function! s:complete_words(arglead, cmdline, cursorpos) abort
  return filter(sort(keys(g:todo_highlight_words)), {_, w -> w =~? '^' . a:arglead})
endfunction

" Insert a new note of the given kind above the cursor, commented for the filetype.
function! s:insert(word) abort
  let l:word = empty(a:word) ? 'TODO' : toupper(a:word)
  let l:cms = empty(&commentstring) ? '# %s' : &commentstring
  let l:who = get(g:, 'todo_highlight_author', $USER)
  let l:text = substitute(l:cms, '%s', escape(printf('%s(%s): ', l:word, l:who), '&\'), '')
  call append(line('.') - 1, repeat(' ', indent('.')) . l:text)
  call cursor(line('.') - 1, col([line('.') - 1, '$']))
  startinsert!
endfunction

command! -bang -bar TodoList call s:collect(<bang>0)
command! -nargs=? -complete=customlist,s:complete_words TodoAdd call s:insert(<q-args>)
command! -bar TodoClear call s:clear()

nnoremap <silent> <Plug>(todo-list) :<C-U>TodoList<CR>
nnoremap <silent> <Plug>(todo-add) :<C-U>TodoAdd<CR>
if !hasmapto('<Plug>(todo-list)') && empty(maparg('<Leader>tl', 'n'))
  nmap <unique> <Leader>tl <Plug>(todo-list)
endif
if !hasmapto('<Plug>(todo-add)') && empty(maparg('<Leader>ta', 'n'))
  nmap <unique> <Leader>ta <Plug>(todo-add)
endif

augroup todo_highlight
  autocmd!
  autocmd ColorScheme * call s:define_highlights()
  autocmd BufWinEnter,WinNew,FileType * call s:apply()
  autocmd BufWritePost * if exists('b:todo_hl_count') | silent call s:collect(1) | lclose | endif
  autocmd OptionSet filetype call s:apply()
  autocmd Syntax * call s:inline_syntax()
  autocmd User TodoHighlightReload ++nested call s:define_highlights() | call s:apply()
augroup END

call s:define_highlights()

" Very long line on purpose: an execute that builds a syntax rule from every word, alias and group, so the editor must handle a line far wider than the window and a highlighter must keep its string state across many concatenations, lambdas and nested brackets.
let s:inline_rule = 'TodoHlInline /\v(' . join(map(keys(g:todo_highlight_words), {_, k -> join([k] + get(g:todo_highlight_words[k], 'aliases', []), '|')}), '|') . ')/ containedin=.*Comment.*,vimLineComment contained' . (has('conceal') ? ' conceal cchar=' . g:todo_highlight_sign : '') . (exists('g:todo_highlight_extra') ? ' ' . join(map(copy(g:todo_highlight_extra), {_, v -> printf('%s=%s', v[0], v[1])}), ' ') : '')
let s:inline_info = printf('rule built %s from [%s]', strftime('%Y-%m-%d'), join(values(map(copy(g:todo_highlight_words), {k, v -> printf('%s=%d', k, v.priority)})), ', '))

" Only a buffer with syntax groups gets the rule: .*Comment.* must match one.
function! s:inline_syntax() abort
  if exists('b:current_syntax') && !empty(getcompletion('', 'highlight')->filter({_, g -> g =~# 'Comment'}))
    silent! execute 'syntax match ' . s:inline_rule
  endif
endfunction

let &cpo = s:save_cpo
unlet s:save_cpo

" vim: set sw=2 sts=2 et fdm=marker:

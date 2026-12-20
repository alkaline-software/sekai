/**
 * KanbanBoard: a drag-and-drop task board in React and TypeScript.
 *
 * - Generic components (`<Column<T>>`), discriminated unions and reducers
 * - JSX generics vs. arrow-function generics (`<T,>`) in a .tsx file
 * - CSS-in-JS template with nested interpolation, inline SVG in JSX
 */

import { createContext, useContext, useReducer, useRef, type ReactNode, type DragEvent, type CSSProperties } from 'react';

export type Priority = 'low' | 'medium' | 'high' | 'urgent';

export interface Task {
  id: string;
  title: string;
  assignee?: { name: string; initials: string };
  priority: Priority;
  due?: string; // ISO date
  labels: readonly string[];
}

type ColumnId = 'backlog' | 'doing' | 'review' | 'done';
type Board = Record<ColumnId, Task[]>;

type Action =
  | { type: 'move'; taskId: string; from: ColumnId; to: ColumnId; index: number }
  | { type: 'add'; column: ColumnId; task: Task }
  | { type: 'rename'; taskId: string; title: string }
  | { type: 'archiveDone' };

const COLUMN_TITLES: Record<ColumnId, { en: string; ja: string; ko: string; zh: string }> = {
  backlog: { en: 'Backlog', ja: 'バックログ', ko: '백로그', zh: '待办' },
  doing: { en: 'In progress', ja: '進行中', ko: '진행 중', zh: '进行中' },
  review: { en: 'Review', ja: 'レビュー', ko: '검토', zh: '审核' },
  done: { en: 'Done ✅', ja: '完了', ko: '완료', zh: '已完成' },
};

const PRIORITY_COLOR = {
  low: 'oklch(80% 0.05 240)',
  medium: 'oklch(78% 0.12 90)',
  high: 'oklch(70% 0.16 50)',
  urgent: 'oklch(62% 0.21 25)',
} as const satisfies Record<Priority, `oklch(${string})`>;

function reducer(board: Board, action: Action): Board {
  switch (action.type) {
    case 'move': {
      const task = board[action.from].find((t) => t.id === action.taskId);
      if (!task) return board;
      const without = { ...board, [action.from]: board[action.from].filter((t) => t.id !== action.taskId) };
      const target = [...without[action.to]];
      target.splice(Math.min(action.index, target.length), 0, task);
      return { ...without, [action.to]: target };
    }
    case 'add':
      return { ...board, [action.column]: [action.task, ...board[action.column]] };
    case 'rename':
      return Object.fromEntries(
        Object.entries(board).map(([col, tasks]) => [col, tasks.map((t) => (t.id === action.taskId ? { ...t, title: action.title } : t))]),
      ) as Board;
    case 'archiveDone':
      return { ...board, done: [] };
    default: {
      const exhaustive: never = action;
      throw new Error(`Unknown action ${JSON.stringify(exhaustive)}`);
    }
  }
}

const BoardContext = createContext<{ board: Board; dispatch: React.Dispatch<Action> } | null>(null);

function useBoard() {
  const ctx = useContext(BoardContext);
  if (!ctx) throw new Error('useBoard() must be used inside <KanbanBoard>');
  return ctx;
}

/** Arrow generic in .tsx needs the trailing comma, or it reads as a JSX tag. */
const groupBy = <T, K extends PropertyKey>(items: readonly T[], key: (item: T) => K): Record<K, T[]> =>
  items.reduce((acc, item) => {
    (acc[key(item)] ??= []).push(item);
    return acc;
  }, {} as Record<K, T[]>);

interface ColumnProps<T extends { id: string }> {
  id: ColumnId;
  items: T[];
  render: (item: T, index: number) => ReactNode;
  footer?: ReactNode;
}

function Column<T extends { id: string }>({ id, items, render, footer }: ColumnProps<T>) {
  const { dispatch } = useBoard();
  const listRef = useRef<HTMLOListElement>(null);

  const onDrop = (e: DragEvent<HTMLOListElement>) => {
    e.preventDefault();
    const { taskId, from } = JSON.parse(e.dataTransfer.getData('application/x-task')) as { taskId: string; from: ColumnId };
    const rows = [...(listRef.current?.children ?? [])] as HTMLElement[];
    const index = rows.findIndex((row) => e.clientY < row.getBoundingClientRect().top + row.offsetHeight / 2);
    dispatch({ type: 'move', taskId, from, to: id, index: index < 0 ? rows.length : index });
  };

  return (
    <section className="column" aria-labelledby={`col-${id}`}>
      <h2 id={`col-${id}`}>
        {COLUMN_TITLES[id].en} <small lang="ja">{COLUMN_TITLES[id].ja}</small>
        <span className="count">{items.length}</span>
      </h2>
      <ol ref={listRef} onDragOver={(e) => e.preventDefault()} onDrop={onDrop}>
        {items.map((item, i) => <li key={item.id}>{render(item, i)}</li>)}
      </ol>
      {footer}
    </section>
  );
}

function TaskCard({ task, column }: { task: Task; column: ColumnId }) {
  const overdue = task.due !== undefined && new Date(task.due) < new Date();
  const style: CSSProperties & Record<`--${string}`, string> = { '--accent': PRIORITY_COLOR[task.priority] };
  return (
    <div
      className={['card', overdue && 'overdue', task.priority === 'urgent' && 'pulse'].filter(Boolean).join(' ')}
      style={style}
      draggable
      onDragStart={(e) => e.dataTransfer.setData('application/x-task', JSON.stringify({ taskId: task.id, from: column }))}
    >
      <p className="title">{task.title}</p>
      <div className="meta">
        {task.labels.map((l) => <span key={l} className="label">{l}</span>)}
        {task.due && (
          <time dateTime={task.due} title={overdue ? 'Overdue' : undefined}>
            <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
              <rect x="2" y="3" width="12" height="11" rx="2" fill="none" stroke="currentColor" />
              <path d="M2 6h12M5 1v3M11 1v3" stroke="currentColor" strokeLinecap="round" />
            </svg>
            {new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric' }).format(new Date(task.due))}
          </time>
        )}
        {task.assignee ? <abbr className="avatar" title={task.assignee.name}>{task.assignee.initials}</abbr> : <span className="avatar empty">?</span>}
      </div>
    </div>
  );
}

const styles = (cols: number, gap = 12) => `
  .board { display: grid; grid-template-columns: repeat(${cols}, minmax(${Math.max(200, 960 / cols - gap)}px, 1fr)); gap: ${gap}px; }
  .card { border-inline-start: 4px solid var(--accent); }
  .card.pulse { animation: pulse ${cols > 3 ? '1.2s' : '2s'} ease-in-out infinite; }
  .card.overdue .title::before { content: "${'\u26A0\uFE0F'} "; }
`;

export default function KanbanBoard({ initial, children }: { initial: Board; children?: ReactNode }) {
  const [board, dispatch] = useReducer(reducer, initial);
  const byAssignee = groupBy(Object.values(board).flat(), (t) => t.assignee?.name ?? '(unassigned)');

  return (
    <BoardContext.Provider value={{ board, dispatch }}>
      <style>{styles(Object.keys(board).length)}</style>
      <div className="board">
        {(Object.keys(board) as ColumnId[]).map((col) => (
          <Column<Task>
            key={col}
            id={col}
            items={board[col]}
            render={(task) => <TaskCard task={task} column={col} />}
            footer={col === 'done' && board.done.length > 0 ? <button onClick={() => dispatch({ type: 'archiveDone' })}>Archive {board.done.length}</button> : null}
          />
        ))}
      </div>
      <aside aria-label="Workload">
        {Object.entries(byAssignee).map(([name, tasks]) => <p key={name}>{name}: {tasks.length} task{tasks.length === 1 ? '' : 's'}</p>)}
      </aside>
      {children}
    </BoardContext.Provider>
  );
}

import * as React from 'react';
import { cn } from '@/lib/utils';

export interface Command {
  id: string;
  title: string;
  description?: string;
  group: string;
  shortcut?: string;
  onSelect: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  commands: Command[];
}

export function CommandPalette({ open, onClose, commands }: CommandPaletteProps) {
  const [query, setQuery] = React.useState('');
  const [activeIndex, setActiveIndex] = React.useState(0);
  const inputRef = React.useRef<HTMLInputElement>(null);

  const filtered = React.useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return commands;
    return commands.filter((command) =>
      [command.title, command.description ?? '', command.group].join(' ').toLowerCase().includes(needle),
    );
  }, [commands, query]);

  React.useEffect(() => {
    if (!open) return;
    setQuery('');
    setActiveIndex(0);
    inputRef.current?.focus();
  }, [open]);

  React.useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  React.useEffect(() => {
    if (!open) return;
    const active = document.querySelector<HTMLElement>('[data-command-active="true"]');
    active?.scrollIntoView({ block: 'nearest' });
  }, [activeIndex, query, open]);

  if (!open) return null;

  const safeIndex = filtered.length === 0 ? 0 : Math.min(activeIndex, filtered.length - 1);
  const activeCommand = filtered[safeIndex] ?? null;

  const handleKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      if (filtered.length === 0) return;
      setActiveIndex((current) => (current + 1) % filtered.length);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      if (filtered.length === 0) return;
      setActiveIndex((current) => (current - 1 + filtered.length) % filtered.length);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const command = filtered[safeIndex] ?? filtered[0];
      if (command) command.onSelect();
    }
  };

  const items: React.ReactNode[] = [];
  let lastGroup: string | null = null;
  let flatIndex = 0;
  for (const command of filtered) {
    if (command.group !== lastGroup) {
      items.push(
        <div
          key={`group-${command.group}`}
          className="px-3 pb-1 pt-3 text-xs font-semibold uppercase tracking-wide text-slate-400"
        >
          {command.group}
        </div>,
      );
      lastGroup = command.group;
    }
    const isActive = command.id === activeCommand?.id;
    items.push(
      <button
        key={command.id}
        type="button"
        data-command-active={isActive ? 'true' : 'false'}
        className={cn(
          'flex w-full items-center justify-between gap-3 rounded-md px-3 py-2 text-left text-sm',
          isActive ? 'bg-slate-100' : 'hover:bg-slate-50',
        )}
        onMouseEnter={() => setActiveIndex(flatIndex)}
        onClick={() => command.onSelect()}
      >
        <span className="min-w-0">
          <span className="block">{command.title}</span>
          {command.description && (
            <span className="block text-xs text-slate-500">{command.description}</span>
          )}
        </span>
        {command.shortcut && (
          <kbd className="shrink-0 rounded border border-slate-300 px-1.5 text-xs text-slate-500">
            {command.shortcut}
          </kbd>
        )}
      </button>,
    );
    flatIndex += 1;
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-slate-900/40 p-4 pt-[12vh]"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        className="w-full max-w-xl overflow-hidden rounded-xl border border-slate-200 bg-white shadow-xl"
        onClick={(event) => event.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div className="flex items-center gap-2 border-b border-slate-200 px-3 py-2">
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActiveIndex(0);
            }}
            placeholder="Type a command or search…"
            className="w-full bg-transparent px-2 py-1.5 text-sm outline-none"
            aria-label="Command palette search"
          />
          <kbd className="rounded border border-slate-300 px-1.5 text-xs text-slate-500">ESC</kbd>
        </div>
        <div className="max-h-80 overflow-y-auto p-2">
          {filtered.length === 0 ? (
            <p className="px-3 py-6 text-center text-sm text-slate-500">
              No commands match “{query}”.
            </p>
          ) : (
            items
          )}
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-200 px-3 py-2 text-xs text-slate-500">
          <span>↑↓ navigate · ↵ select · esc close</span>
          <span>{commands.length} commands</span>
        </div>
      </div>
    </div>
  );
}

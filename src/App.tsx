import * as React from 'react';
import { Button } from '@/components/ui/button';
import { listRuns, type Run } from '@/lib/ipc';
import { CommandPalette, type Command } from '@/features/command-palette/CommandPalette';
import { Ledger } from '@/features/ledger/Ledger';
import { Prompts } from '@/features/prompts/Prompts';
import { Runner } from '@/features/runner/Runner';
import { Compare } from '@/features/compare/Compare';
import { Fixtures } from '@/features/fixtures/Fixtures';

type View = 'runner' | 'ledger' | 'prompts' | 'compare' | 'fixtures';

export function App() {
  const [view, setView] = React.useState<View>('compare');
  const [runs, setRuns] = React.useState<Run[]>([]);
  const [runsLoading, setRunsLoading] = React.useState(true);
  const [runsError, setRunsError] = React.useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = React.useState(false);

  const refreshRuns = React.useCallback(async () => {
    setRunsLoading(true);
    setRunsError(null);
    try {
      setRuns(await listRuns());
    } catch (cause) {
      setRunsError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setRunsLoading(false);
    }
  }, []);

  React.useEffect(() => {
    void refreshRuns();
  }, [refreshRuns]);

  const navigate = React.useCallback((next: View) => {
    setView(next);
    setPaletteOpen(false);
  }, []);

  React.useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setPaletteOpen((current) => !current);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const commands = React.useMemo<Command[]>(
    () => [
      {
        id: 'runner',
        title: 'Go to Runner',
        description: 'Stream a model completion and inspect metrics',
        group: 'Navigation',
        onSelect: () => navigate('runner'),
      },
      {
        id: 'ledger',
        title: 'Go to Ledger',
        description: 'Browse and filter recorded runs',
        group: 'Navigation',
        onSelect: () => navigate('ledger'),
      },
      {
        id: 'prompts',
        title: 'Go to Prompts',
        description: 'Manage prompt templates',
        group: 'Navigation',
        onSelect: () => navigate('prompts'),
      },
      {
        id: 'compare',
        title: 'Go to Compare',
        description: 'Diff two runs and record a verdict',
        group: 'Navigation',
        onSelect: () => navigate('compare'),
      },
      {
        id: 'fixtures',
        title: 'Go to Fixtures',
        description: 'Import and export JSON/JSONL fixtures and suites',
        group: 'Navigation',
        onSelect: () => navigate('fixtures'),
      },
    ],
    [navigate],
  );

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900">
      <header className="border-b border-slate-200 bg-white">
        <div className="mx-auto flex max-w-7xl flex-col sm:flex-row sm:items-center sm:justify-between gap-3 sm:gap-3 px-6 py-4">
          <h1 className="text-xl font-bold">PromptLedger</h1>
          <div className="flex flex-wrap items-center gap-2 w-full sm:w-auto sm:mt-0 mt-2">
            <nav className="flex gap-1">
              <Button variant={view === 'runner' ? 'default' : 'ghost'} onClick={() => setView('runner')}>
                Runner
              </Button>
              <Button variant={view === 'ledger' ? 'default' : 'ghost'} onClick={() => setView('ledger')}>
                Ledger
              </Button>
              <Button variant={view === 'prompts' ? 'default' : 'ghost'} onClick={() => setView('prompts')}>
                Prompts
              </Button>
              <Button variant={view === 'compare' ? 'default' : 'ghost'} onClick={() => setView('compare')}>
                Compare
              </Button>
              <Button variant={view === 'fixtures' ? 'default' : 'ghost'} onClick={() => setView('fixtures')}>
                Fixtures
              </Button>
            </nav>
            <Button variant="outline" size="sm" onClick={() => setPaletteOpen(true)}>
              Command palette
              <kbd className="ml-2 rounded border border-slate-300 px-1.5 text-xs">Ctrl K</kbd>
            </Button>
          </div>
        </div>
      </header>
      <main className="mx-auto max-w-7xl px-6 py-6">
        {view === 'runner' && <Runner onCompleted={refreshRuns} />}
        {view === 'ledger' && (
          <Ledger
            runs={runs}
            loading={runsLoading}
            error={runsError}
            onRefresh={refreshRuns}
            onRetry={refreshRuns}
            onGoRunner={() => setView('runner')}
          />
        )}
        {view === 'prompts' && <Prompts />}
        {view === 'compare' && <Compare onGoRunner={() => setView('runner')} />}
        {view === 'fixtures' && <Fixtures />}
      </main>
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} commands={commands} />
    </div>
  );
}

export default App;

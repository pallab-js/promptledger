import * as React from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import type { Run } from '@/lib/ipc';

interface LedgerProps {
  runs: Run[];
  loading?: boolean;
  error?: string | null;
  onRefresh: () => void | Promise<void>;
  onRetry?: () => void | Promise<void>;
  onGoRunner?: () => void;
}

function formatDuration(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(2)}s` : `${ms} ms`;
}

function formatCost(value: number): string {
  return `$${value.toFixed(6)}`;
}

export function Ledger({
  runs,
  loading = false,
  error = null,
  onRefresh,
  onRetry,
  onGoRunner,
}: LedgerProps) {
  const [query, setQuery] = React.useState('');
  const [provider, setProvider] = React.useState('');
  const [expandedId, setExpandedId] = React.useState<string | null>(null);

  const providers = React.useMemo(
    () => Array.from(new Set(runs.map((run) => run.provider))).sort(),
    [runs],
  );

  const filtered = React.useMemo(() => {
    const needle = query.trim().toLowerCase();
    return runs.filter((run) => {
      if (provider && run.provider !== provider) return false;
      if (!needle) return true;
      return [run.output, run.model, run.provider, run.prompt_id]
        .join(' ')
        .toLowerCase()
        .includes(needle);
    });
  }, [runs, query, provider]);

  const clearFilters = () => {
    setQuery('');
    setProvider('');
  };

  const retry = () => {
    void (onRetry ?? onRefresh)();
  };

  return (
    <Card>
      <CardHeader className="flex flex-row items-center justify-between space-y-0">
        <div>
          <CardTitle>Run ledger</CardTitle>
          <p className="text-sm text-slate-500">
            {loading && runs.length === 0 ? 'Loading runs…' : `${filtered.length} of ${runs.length} runs`}
          </p>
        </div>
        <Button variant="outline" onClick={() => void onRefresh()} disabled={loading}>
          Refresh
        </Button>
      </CardHeader>
      <CardContent className="space-y-3">
        {error ? (
          <div role="alert" className="rounded-md border border-red-200 bg-red-50 p-4 text-sm text-red-700">
            <p className="font-medium">Could not load runs.</p>
            <p className="mt-1 whitespace-pre-wrap">{error}</p>
            <div className="mt-3 flex gap-2">
              <Button size="sm" onClick={retry} disabled={loading}>
                Retry
              </Button>
              <Button size="sm" variant="outline" onClick={() => void onRefresh()} disabled={loading}>
                Refresh
              </Button>
            </div>
          </div>
        ) : loading && runs.length === 0 ? (
          <div className="py-12 text-center text-sm text-slate-500">Loading runs…</div>
        ) : runs.length === 0 ? (
          <div className="py-12 text-center">
            <p className="text-base font-medium">No runs yet</p>
            <p className="mt-1 text-sm text-slate-500">
              Run a prompt to stream a completion and record it in the ledger.
            </p>
            {onGoRunner && (
              <Button className="mt-3" onClick={onGoRunner}>
                Go to Runner
              </Button>
            )}
          </div>
        ) : (
          <>
            <div className="flex flex-wrap gap-2">
              <input
                className="min-w-56 flex-1 rounded-md border border-slate-300 px-2 py-2"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Filter by output, model, provider, or prompt"
              />
              <select
                className="rounded-md border border-slate-300 px-2 py-2"
                value={provider}
                onChange={(event) => setProvider(event.target.value)}
              >
                <option value="">All providers</option>
                {providers.map((item) => (
                  <option key={item} value={item}>
                    {item}
                  </option>
                ))}
              </select>
            </div>

            {filtered.length === 0 ? (
              <div className="py-12 text-center text-sm text-slate-500">
                No runs match this filter.
                <Button variant="ghost" size="sm" className="ml-2" onClick={clearFilters}>
                  Clear filters
                </Button>
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-sm">
                  <thead>
                    <tr className="border-b text-left text-slate-500">
                      <th className="py-2 pr-4">Created</th>
                      <th className="py-2 pr-4">Provider</th>
                      <th className="py-2 pr-4">Model</th>
                      <th className="py-2 pr-4">Output</th>
                      <th className="py-2 pr-4">Latency</th>
                      <th className="py-2 pr-4">Tokens</th>
                      <th className="py-2 pr-4">Cost</th>
                      <th className="py-2 pr-4">Redacted</th>
                      <th className="py-2">Details</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {filtered.map((run) => {
                      const expanded = expandedId === run.id;
                      return (
                        <React.Fragment key={run.id}>
                          <tr
                            className="cursor-pointer hover:bg-slate-50"
                            onClick={() => setExpandedId((current) => (current === run.id ? null : run.id))}
                          >
                            <td className="py-2 pr-4 text-xs text-slate-600">
                              {new Date(run.created_at).toLocaleString()}
                            </td>
                            <td className="py-2 pr-4">{run.provider}</td>
                            <td className="py-2 pr-4 font-mono text-xs">{run.model}</td>
                            <td className="max-w-64 truncate py-2 pr-4">{run.output || '(empty)'}</td>
                            <td className="py-2 pr-4">{formatDuration(run.latency_ms)}</td>
                            <td className="py-2 pr-4">
                              {run.prompt_tokens}/{run.completion_tokens}
                            </td>
                            <td className="py-2 pr-4">{formatCost(run.cost_usd)}</td>
                            <td className="py-2 pr-4">
                              {run.redacted_count > 0 ? (
                                <span className="rounded-full bg-amber-100 px-2 py-0.5 text-xs text-amber-800">
                                  {run.redacted_count}
                                </span>
                              ) : (
                                <span className="text-slate-400">0</span>
                              )}
                            </td>
                            <td className="py-2">
                              <Button variant="ghost" size="sm">
                                {expanded ? 'Hide' : 'View'}
                              </Button>
                            </td>
                          </tr>
                          {expanded && (
                            <tr>
                              <td colSpan={9} className="bg-slate-50 p-4">
                                <pre className="max-h-80 overflow-auto whitespace-pre-wrap font-mono text-xs text-slate-800">
                                  {run.output}
                                </pre>
                              </td>
                            </tr>
                          )}
                        </React.Fragment>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
      </CardContent>
    </Card>
  );
}

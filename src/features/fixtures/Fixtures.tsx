import * as React from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { cn } from '@/lib/utils';
import {
  createSuite,
  deleteSuite,
  exportFixtures,
  fixtureSummary,
  importFixtures,
  listRuns,
  listSuites,
  type CreateSuiteInput,
  type FixtureFormat,
  type FixtureSummary,
  type Run,
  type Suite,
} from '@/lib/ipc';

const FORMAT_OPTIONS: Array<{ value: FixtureFormat; label: string }> = [
  { value: 'json', label: 'JSON' },
  { value: 'jsonl', label: 'JSONL' },
];

function downloadFile(filename: string, contents: string, mime: string): void {
  const blob = new Blob([contents], { type: mime });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1_000);
}

function formatDate(value: string): string {
  return new Date(value).toLocaleString();
}

export function Fixtures() {
  const [format, setFormat] = React.useState<FixtureFormat>('json');
  const [redact, setRedact] = React.useState(true);
  const [summary, setSummary] = React.useState<FixtureSummary | null>(null);
  const [suites, setSuites] = React.useState<Suite[]>([]);
  const [runs, setRuns] = React.useState<Run[]>([]);
  const [loading, setLoading] = React.useState(true);
  const [error, setError] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [notice, setNotice] = React.useState<string | null>(null);
  const [dragOver, setDragOver] = React.useState(false);
  const [pendingName, setPendingName] = React.useState<string | null>(null);
  const [suiteName, setSuiteName] = React.useState('');
  const [suiteDescription, setSuiteDescription] = React.useState('');
  const [suiteTags, setSuiteTags] = React.useState('');
  const [selectedRuns, setSelectedRuns] = React.useState<string[]>([]);
  const [creatingSuite, setCreatingSuite] = React.useState(false);
  const fileInputRef = React.useRef<HTMLInputElement>(null);

  const refresh = React.useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [nextSummary, nextSuites, nextRuns] = await Promise.all([
        fixtureSummary(),
        listSuites(),
        listRuns(),
      ]);
      setSummary(nextSummary);
      setSuites(nextSuites);
      setRuns(nextRuns);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleExport = async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const contents = await exportFixtures(format, redact);
      const extension = format === 'json' ? 'json' : 'jsonl';
      const stamp = new Date().toISOString().slice(0, 10);
      downloadFile(
        `promptledger-fixtures.${stamp}.${extension}`,
        contents,
        format === 'json' ? 'application/json' : 'application/x-ndjson',
      );
      const counts = summary
        ? `${summary.prompts} prompts, ${summary.runs} runs, ${summary.suites} suites`
        : 'fixtures';
      setNotice(
        `Exported ${counts} as ${format.toUpperCase()}${redact ? ' with redaction' : ''}.`,
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };

  const runImport = async (file: File) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    setPendingName(file.name);
    try {
      const content = await file.text();
      const result = await importFixtures(format, content, redact);
      const parts = [
        result.prompts_imported > 0 ? `${result.prompts_imported} prompts` : null,
        result.runs_imported > 0 ? `${result.runs_imported} runs` : null,
        result.suites_imported > 0 ? `${result.suites_imported} suites` : null,
        result.endpoints_imported > 0 ? `${result.endpoints_imported} endpoints` : null,
      ].filter((part): part is string => part !== null);
      const skipped = result.skipped > 0 ? `, ${result.skipped} skipped` : '';
      setNotice(
        `Imported ${parts.join(', ') || 'nothing'}${skipped}.${result.redacted ? ' Secrets were redacted.' : ''}`,
      );
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
      setPendingName(null);
    }
  };

  const onFileChange = (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (file) {
      void runImport(file);
    }
    event.target.value = '';
  };

  const onDrop = (event: React.DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDragOver(false);
    const file = event.dataTransfer.files?.[0];
    if (file) {
      void runImport(file);
    }
  };

  const toggleRun = (id: string) => {
    setSelectedRuns((current) =>
      current.includes(id) ? current.filter((runId) => runId !== id) : [...current, id],
    );
  };

  const handleCreateSuite = async () => {
    if (!suiteName.trim() || selectedRuns.length === 0) return;
    setCreatingSuite(true);
    setError(null);
    setNotice(null);
    try {
      const input: CreateSuiteInput = {
        name: suiteName.trim(),
        description: suiteDescription.trim(),
        tags: suiteTags.split(',').map((tag) => tag.trim()).filter((tag) => tag.length > 0),
        run_ids: selectedRuns,
      };
      await createSuite(input);
      setSuiteName('');
      setSuiteDescription('');
      setSuiteTags('');
      setSelectedRuns([]);
      setNotice('Created regression suite.');
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setCreatingSuite(false);
    }
  };

  const handleDeleteSuite = async (id: string) => {
    setError(null);
    setNotice(null);
    try {
      await deleteSuite(id);
      setNotice('Deleted regression suite.');
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const canCreateSuite = suiteName.trim().length > 0 && selectedRuns.length > 0 && !creatingSuite;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold">Fixtures</h2>
          <p className="text-sm text-slate-500">
            Import and export prompts, runs, and regression suites as JSON or JSONL.
          </p>
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={() => void refresh()} disabled={loading || busy}>
            Refresh
          </Button>
          <Button onClick={() => void handleExport()} disabled={busy || loading}>
            {busy && !pendingName ? 'Working…' : `Export ${format.toUpperCase()}`}
          </Button>
        </div>
      </div>

      {error && (
        <div
          role="alert"
          className="rounded-md border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700"
        >
          <span>{error}</span>
          <button className="ml-2 font-medium underline" onClick={() => setError(null)}>
            Dismiss
          </button>
        </div>
      )}

      {notice && (
        <div
          role="status"
          className="rounded-md bg-emerald-50 px-3 py-2 text-sm text-emerald-800"
        >
          {notice}
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <Card>
          <CardHeader>
            <CardTitle>Export / import</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <div className="flex gap-2">
              {FORMAT_OPTIONS.map((option) => (
                <Button
                  key={option.value}
                  type="button"
                  variant={format === option.value ? 'default' : 'outline'}
                  onClick={() => setFormat(option.value)}
                  disabled={busy}
                >
                  {option.label}
                </Button>
              ))}
            </div>

            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={redact}
                onChange={(event) => setRedact(event.target.checked)}
                disabled={busy}
              />
              Redact secrets in exported text and on import
            </label>

            <div
              className={cn(
                'rounded-md border border-dashed p-4 text-center text-sm',
                dragOver ? 'border-slate-900 bg-slate-50' : 'border-slate-300',
              )}
              onDragOver={(event) => {
                event.preventDefault();
                setDragOver(true);
              }}
              onDragLeave={() => setDragOver(false)}
              onDrop={onDrop}
            >
              <p>Drop a fixture file here, or</p>
              <Button
                type="button"
                variant="secondary"
                className="mt-2"
                onClick={() => fileInputRef.current?.click()}
                disabled={busy}
              >
                Choose file
              </Button>
              <input
                ref={fileInputRef}
                type="file"
                accept={
                  format === 'json'
                    ? '.json,application/json'
                    : '.jsonl,.ndjson,application/x-ndjson'
                }
                className="hidden"
                onChange={onFileChange}
              />
              {pendingName && (
                <p className="mt-2 text-xs text-slate-500">Importing {pendingName}…</p>
              )}
            </div>

            <p className="text-xs text-slate-500">
              JSON is a single bundle; JSONL is one record per line with a type field. Imports are upserts
              by id.
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Local data</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {loading ? (
              <p className="text-sm text-slate-500">Loading fixtures…</p>
            ) : summary ? (
              <div className="grid grid-cols-3 gap-2 text-center text-sm">
                <div className="rounded-md bg-slate-50 p-3">
                  <div className="text-lg font-semibold">{summary.prompts}</div>
                  <div className="text-xs text-slate-500">Prompts</div>
                </div>
                <div className="rounded-md bg-slate-50 p-3">
                  <div className="text-lg font-semibold">{summary.runs}</div>
                  <div className="text-xs text-slate-500">Runs</div>
                </div>
                <div className="rounded-md bg-slate-50 p-3">
                  <div className="text-lg font-semibold">{summary.suites}</div>
                  <div className="text-xs text-slate-500">Suites</div>
                </div>
              </div>
            ) : (
              <p className="text-sm text-slate-500">No data available.</p>
            )}
            <p className="text-xs text-slate-500">
              Files stay on this machine. API keys are never exported; only environment variable names
              are.
            </p>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Regression suites</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          {loading ? (
            <p className="text-sm text-slate-500">Loading suites…</p>
          ) : suites.length === 0 ? (
            <div className="rounded-md border border-slate-200 bg-slate-50 p-4 text-center text-sm text-slate-600">
              No regression suites yet. Create one below or import a fixture that includes suites.
            </div>
          ) : (
            <ul className="divide-y divide-slate-100">
              {suites.map((suite) => (
                <li key={suite.id} className="flex flex-wrap items-start justify-between gap-2 py-3">
                  <div className="space-y-1">
                    <div className="font-medium">{suite.name}</div>
                    {suite.description && (
                      <p className="whitespace-pre-wrap text-sm text-slate-600">{suite.description}</p>
                    )}
                    <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500">
                      <span>{suite.run_count} runs</span>
                      <span>·</span>
                      <span>{formatDate(suite.created_at)}</span>
                      {suite.tags.map((tag) => (
                        <span key={tag} className="rounded-md bg-slate-100 px-2 py-0.5 text-slate-700">
                          #{tag}
                        </span>
                      ))}
                    </div>
                  </div>
                  <Button
                    variant="destructive"
                    size="sm"
                    onClick={() => void handleDeleteSuite(suite.id)}
                  >
                    Delete
                  </Button>
                </li>
              ))}
            </ul>
          )}

          <div className="grid gap-3 border-t border-slate-100 pt-3 lg:grid-cols-2">
            <div className="space-y-2">
              <div className="text-sm font-medium">Create suite</div>
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={suiteName}
                onChange={(event) => setSuiteName(event.target.value)}
                placeholder="Suite name"
              />
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={suiteDescription}
                onChange={(event) => setSuiteDescription(event.target.value)}
                placeholder="Description (optional)"
              />
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={suiteTags}
                onChange={(event) => setSuiteTags(event.target.value)}
                placeholder="Tags (comma-separated)"
              />
            </div>
            <div className="space-y-2">
              <div className="text-sm font-medium">Runs ({runs.length})</div>
              <div className="max-h-48 overflow-y-auto rounded-md border border-slate-200">
                {runs.length === 0 ? (
                  <p className="p-3 text-sm text-slate-500">No runs available.</p>
                ) : (
                  runs.map((run) => (
                    <label
                      key={run.id}
                      className="flex items-start gap-2 border-b border-slate-100 px-3 py-2 text-sm last:border-b-0"
                    >
                      <input
                        type="checkbox"
                        checked={selectedRuns.includes(run.id)}
                        onChange={() => toggleRun(run.id)}
                      />
                      <span>
                        <span className="font-medium">{run.model}</span>
                        <span className="text-slate-500">
                          {' '}
                          · {run.provider} · {formatDate(run.created_at)}
                        </span>
                      </span>
                    </label>
                  ))
                )}
              </div>
              <Button onClick={() => void handleCreateSuite()} disabled={!canCreateSuite}>
                {creatingSuite ? 'Creating…' : 'Create suite'}
              </Button>
            </div>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

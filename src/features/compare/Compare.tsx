import * as React from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { cn } from '@/lib/utils';
import { createEvaluation, deleteEvaluation, listEvaluations, listPrompts, listRuns, type Evaluation, type Run, type Verdict } from '@/lib/ipc';

const VERDICT_LABELS: Record<Verdict, string> = {
  a: 'Run A wins',
  b: 'Run B wins',
  tie: 'Tie',
  none: 'No verdict',
};

function formatDate(value: string): string {
  return new Date(value).toLocaleString();
}

function formatParams(value: string): string {
  try {
    return JSON.stringify(JSON.parse(value), null, 2);
  } catch {
    return value;
  }
}

function diffLines(left: string[], right: string[]) {
  const m = left.length;
  const n = right.length;
  const dp: number[][] = Array.from({ length: m + 1 }, () => Array(n + 1).fill(0));
  for (let i = m - 1; i >= 0; i--) {
    for (let j = n - 1; j >= 0; j--) {
      dp[i][j] = left[i] === right[j] ? 1 + dp[i + 1][j + 1] : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const ops: Array<{ kind: 'equal' | 'add' | 'remove'; lines: string[]; side: 'left' | 'right' | 'both' }> = [];
  let i = 0;
  let j = 0;
  while (i < m || j < n) {
    if (i < m && j < n && left[i] === right[j] && dp[i][j] === 1 + dp[i + 1][j + 1]) {
      const group: string[] = [];
      while (i < m && j < n && left[i] === right[j]) {
        group.push(left[i]);
        i++;
        j++;
      }
      ops.push({ kind: 'equal', lines: group, side: 'both' });
    } else if (j < n && (i === m || dp[i][j + 1] >= dp[i + 1][j])) {
      ops.push({ kind: 'add', lines: [right[j]], side: 'right' });
      j++;
    } else {
      ops.push({ kind: 'remove', lines: [left[i]], side: 'left' });
      i++;
    }
  }
  return ops;
}

export function Compare({ onGoRunner }: { onGoRunner?: () => void }) {
  const [runs, setRuns] = React.useState<Run[]>([]);
  const [prompts, setPrompts] = React.useState<{ id: string; content: string }[]>([]);
  const [runA, setRunA] = React.useState<Run | null>(null);
  const [runB, setRunB] = React.useState<Run | null>(null);
  const [evaluations, setEvaluations] = React.useState<Evaluation[]>([]);
  const [rubric, setRubric] = React.useState('');
  const [verdict, setVerdict] = React.useState<Verdict>('none');
  const [notes, setNotes] = React.useState('');
  const [tags, setTags] = React.useState('');
  const [saving, setSaving] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const [loading, setLoading] = React.useState(true);
  const [loadError, setLoadError] = React.useState<string | null>(null);

  const promptById = React.useMemo(() => {
    const map = new Map<string, string>();
    prompts.forEach((prompt) => map.set(prompt.id, prompt.content));
    return map;
  }, [prompts]);

  const refresh = React.useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const [runList, promptList] = await Promise.all([listRuns(), listPrompts()]);
      setRuns(runList);
      setPrompts(promptList.map((prompt) => ({ id: prompt.id, content: prompt.content })));
    } catch (cause) {
      setLoadError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  const loadEvaluations = React.useCallback(async () => {
    const id = runA?.id;
    if (!id) return;
    try {
      setEvaluations(await listEvaluations(id));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, [runA]);

  React.useEffect(() => {
    void loadEvaluations();
  }, [loadEvaluations]);

  const handleSave = async () => {
    if (!runA || !runB) return;
    setSaving(true);
    setError(null);
    try {
      await createEvaluation({
        runId: runA.id,
        comparisonRunId: runB.id,
        rubric,
        verdict,
        rubricNotes: notes,
        tags: tags.split(',').map((tag) => tag.trim()).filter((tag) => tag.length > 0),
      });
      setRubric('');
      setVerdict('none');
      setNotes('');
      setTags('');
      void loadEvaluations();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await deleteEvaluation(id);
      await loadEvaluations();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const selectable = runs.filter((run) => run.id !== (runB?.id ?? '') && run.id !== (runA?.id ?? ''));
  const ops = runA && runB ? diffLines((runA.output || '').split('\n'), (runB.output || '').split('\n')) : [];

  return (
    <div className="space-y-4">
      <h2 className="text-xl font-bold">Compare runs</h2>
      <Card>
        <CardHeader>
          <CardTitle>Pick two runs</CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="grid gap-4 lg:grid-cols-2">
            <div className="space-y-2">
              <label className="text-sm font-medium">Run A</label>
              <select
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={runA?.id ?? ''}
                onChange={(event) => {
                  const next = runs.find((run) => run.id === event.target.value) ?? null;
                  setRunA(next);
                }}
              >
                <option value="">Select run A</option>
                {runs.map((run) => (
                  <option key={run.id} value={run.id}>
                    {run.provider} · {run.model} · {formatDate(run.created_at)}
                  </option>
                ))}
              </select>
            </div>
            <div className="space-y-2">
              <label className="text-sm font-medium">Run B</label>
              <select
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={runB?.id ?? ''}
                onChange={(event) => {
                  const next = runs.find((run) => run.id === event.target.value) ?? null;
                  setRunB(next);
                }}
              >
                <option value="">Select run B</option>
                {selectable.map((run) => (
                  <option key={run.id} value={run.id}>
                    {run.provider} · {run.model} · {formatDate(run.created_at)}
                  </option>
                ))}
              </select>
            </div>
          </div>
          {error && <p className="rounded-md bg-red-50 px-3 py-2 text-sm text-red-700">{error}</p>}
        </CardContent>
      </Card>

      {runA && runB ? (
        <>
          <div className="grid gap-4 lg:grid-cols-[1fr_1fr_1fr]">
            <RunCard label="Run A" run={runA} prompt={promptById.get(runA.prompt_id) ?? null} />
            <RunCard label="Run B" run={runB} prompt={promptById.get(runB.prompt_id) ?? null} />
            <DiffCard ops={ops} />
          </div>
          <EvaluationForm
            rubric={rubric}
            onRubricChange={setRubric}
            verdict={verdict}
            onVerdictChange={setVerdict}
            notes={notes}
            onNotesChange={setNotes}
            tags={tags}
            onTagsChange={setTags}
            saving={saving}
            onSave={handleSave}
          />
          <EvaluationHistory evaluations={evaluations} onDelete={handleDelete} />
        </>
      ) : loadError ? (
        <div role="alert" className="rounded-md border border-red-200 bg-red-50 p-4 text-sm text-red-700">
          <p className="font-medium">Could not load runs.</p>
          <p className="mt-1 whitespace-pre-wrap">{loadError}</p>
          <Button className="mt-3" onClick={() => void refresh()}>
            Retry
          </Button>
        </div>
      ) : loading && runs.length === 0 ? (
        <p className="py-8 text-center text-sm text-slate-500">Loading runs…</p>
      ) : runs.length === 0 ? (
        <div className="rounded-md border border-slate-200 bg-slate-50 p-8 text-center">
          <p className="text-base font-medium">No runs to compare</p>
          <p className="mt-1 text-sm text-slate-500">
            Run a prompt first, then compare two runs side by side.
          </p>
          {onGoRunner && (
            <Button className="mt-3" onClick={onGoRunner}>
              Go to Runner
            </Button>
          )}
        </div>
      ) : (
        <p className="text-sm text-slate-500">
          {runs.length < 2
            ? 'Add at least one more run to compare. You currently have 1 run.'
            : 'Select two runs to compare outputs, params, and record a verdict.'}
        </p>
      )}
    </div>
  );
}

interface RunCardProps {
  label: string;
  run: Run;
  prompt: string | null;
}

function RunCard({ label, run, prompt }: RunCardProps) {
  return (
    <Card className="flex flex-col">
      <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-1">
        <CardTitle className="text-base">{label}</CardTitle>
        <span className="text-xs text-slate-500">{run.provider}</span>
      </CardHeader>
      <CardContent className="space-y-3 flex-1 min-h-0">
        <div className="space-y-1">
          <div className="text-xs font-medium text-slate-500">Model</div>
          <div className="font-mono text-xs text-slate-800 truncate">{run.model}</div>
        </div>
        <div className="space-y-1">
          <div className="text-xs font-medium text-slate-500">Params</div>
          <pre className="rounded-md bg-slate-50 p-3 font-mono text-xs overflow-auto max-h-24 text-slate-700 whitespace-pre-wrap break-all">
            {formatParams(run.params || '{}')}
          </pre>
        </div>
        <div className="space-y-1">
          <div className="text-xs font-medium text-slate-500">Prompt</div>
          {prompt ? (
            <pre className="rounded-md bg-slate-50 p-3 font-mono text-xs overflow-auto max-h-32 text-slate-700 whitespace-pre-wrap break-all">
              {prompt}
            </pre>
          ) : (
            <p className="text-xs text-slate-400">No linked prompt</p>
          )}
        </div>
        <div className="space-y-1 min-h-0 flex-1">
          <div className="text-xs font-medium text-slate-500">Output</div>
          <pre className="rounded-md bg-slate-950 p-3 font-mono text-xs text-slate-100 overflow-auto min-h-0 flex-1 whitespace-pre-wrap break-all">
            {run.output || '(empty)'}
          </pre>
        </div>
        <div className="space-y-1">
          <div className="text-xs font-medium text-slate-500">Created</div>
          <div className="text-xs text-slate-500">{formatDate(run.created_at)}</div>
        </div>
      </CardContent>
    </Card>
  );
}

interface DiffCardProps {
  ops: Array<{ kind: 'equal' | 'add' | 'remove'; lines: string[]; side: 'left' | 'right' | 'both' }>;
}

function DiffCard({ ops }: DiffCardProps) {
  return (
    <Card className="flex flex-col min-h-[300px]">
      <CardHeader className="pb-1">
        <CardTitle className="text-base">Output diff</CardTitle>
      </CardHeader>
      <CardContent className="flex-1 min-h-0 overflow-auto">
        <div className="grid grid-cols-3 text-xs font-mono">
          <div className="bg-slate-100 p-1 font-semibold text-slate-500">A</div>
          <div className="bg-slate-100 p-1 font-semibold text-slate-500">─</div>
          <div className="bg-slate-100 p-1 font-semibold text-slate-500">B</div>
          {ops.map((op, index) => (
            <React.Fragment key={index}>
              <div
                className={cn(
                  'p-1 border-b border-slate-100 whitespace-pre-wrap break-all',
                  op.kind === 'remove' ? 'bg-red-50' : op.kind === 'add' ? 'bg-green-50' : 'bg-slate-50',
                )}
              >
                {op.side === 'left' || op.side === 'both' ? op.lines.join('\n') : ''}
              </div>
              <div className="p-1 border-b border-slate-100 text-slate-400">
                {op.kind === 'remove' ? '−' : op.kind === 'add' ? '+' : '='}
              </div>
              <div
                className={cn(
                  'p-1 border-b border-slate-100 whitespace-pre-wrap break-all',
                  op.kind === 'remove' ? 'bg-red-50' : op.kind === 'add' ? 'bg-green-50' : 'bg-slate-50',
                )}
              >
                {op.side === 'right' || op.side === 'both' ? op.lines.join('\n') : ''}
              </div>
            </React.Fragment>
          ))}
          {ops.length === 0 && <div className="col-span-3 p-4 text-center text-sm text-slate-500">Identical output</div>}
        </div>
      </CardContent>
    </Card>
  );
}

interface EvaluationFormProps {
  rubric: string;
  onRubricChange: (value: string) => void;
  verdict: Verdict;
  onVerdictChange: (value: Verdict) => void;
  notes: string;
  onNotesChange: (value: string) => void;
  tags: string;
  onTagsChange: (value: string) => void;
  saving: boolean;
  onSave: () => void | Promise<void>;
}

function EvaluationForm({
  rubric,
  onRubricChange,
  verdict,
  onVerdictChange,
  notes,
  onNotesChange,
  tags,
  onTagsChange,
  saving,
  onSave,
}: EvaluationFormProps) {
  return (
    <Card>
      <CardHeader className="pb-1">
        <CardTitle className="text-base">Record verdict</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3">
        <div className="space-y-2">
          <label className="block text-sm font-medium">Rubric</label>
          <input
            className="w-full rounded-md border border-slate-300 px-2 py-2"
            value={rubric}
            onChange={(event) => onRubricChange(event.target.value)}
            placeholder="e.g. helpfulness"
          />
        </div>
        <div className="space-y-2">
          <label className="block text-sm font-medium">Winner</label>
          <div className="grid grid-cols-4 gap-2">
            {(['none', 'a', 'b', 'tie'] as const).map((value) => (
              <Button
                key={value}
                variant={verdict === value ? 'default' : 'outline'}
                onClick={() => onVerdictChange(value)}
              >
                {VERDICT_LABELS[value]}
              </Button>
            ))}
          </div>
        </div>
        <div className="space-y-2">
          <label className="block text-sm font-medium">Rubric notes</label>
          <textarea
            className="w-full rounded-md border border-slate-300 px-2 py-2"
            value={notes}
            onChange={(event) => onNotesChange(event.target.value)}
            rows={3}
            placeholder="Notes on this comparison…"
          />
        </div>
        <div className="space-y-2">
          <label className="block text-sm font-medium">Tags (comma-separated, e.g. regression, suite-1)</label>
          <input
            className="w-full rounded-md border border-slate-300 px-2 py-2"
            value={tags}
            onChange={(event) => onTagsChange(event.target.value)}
            placeholder="regression, nightly"
          />
        </div>
        <Button onClick={onSave} disabled={saving || !rubric.trim()}>
          {saving ? 'Saving…' : 'Save evaluation'}
        </Button>
      </CardContent>
    </Card>
  );
}

interface EvaluationHistoryProps {
  evaluations: Evaluation[];
  onDelete: (id: string) => void | Promise<void>;
}

function EvaluationHistory({ evaluations, onDelete }: EvaluationHistoryProps) {
  if (evaluations.length === 0) return null;
  return (
    <Card>
      <CardHeader className="pb-1">
        <CardTitle className="text-base">Comparison history</CardTitle>
      </CardHeader>
      <CardContent className="space-y-2">
        {evaluations.map((evaluation) => (
          <Card key={evaluation.id} className="p-3 border-l-4 border-slate-200">
            <div className="flex flex-wrap items-center gap-2 text-sm mb-1">
              <span className="font-medium">
                {evaluation.verdict ? VERDICT_LABELS[evaluation.verdict as Verdict] : 'No verdict'}
              </span>
              <span className="text-slate-500">{evaluation.rubric}</span>
              <span className="text-slate-500">{formatDate(evaluation.created_at)}</span>
            </div>
            {evaluation.rubric_notes.trim() && (
              <p className="text-xs text-slate-600 mb-2 whitespace-pre-wrap">{evaluation.rubric_notes}</p>
            )}
            <div className="flex gap-1">
              {evaluation.tags.map((tag) => (
                <span key={tag} className="rounded-md bg-slate-100 px-2 py-0.5 text-xs text-slate-700">
                  #{tag}
                </span>
              ))}
            </div>
            <Button variant="destructive" size="sm" onClick={() => void onDelete(evaluation.id)}>
              Delete
            </Button>
          </Card>
        ))}
      </CardContent>
    </Card>
  );
}

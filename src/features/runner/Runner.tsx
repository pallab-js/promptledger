import * as React from 'react';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import {
  cancelRun,
  executeRun,
  redactText,
  type ChatMessage,
  type ChunkEvent,
  type DoneEvent,
  type ErrorEvent,
  type RunMetrics,
} from '@/lib/ipc';
import { ModelDrawer } from './ModelDrawer';

interface RunnerProps {
  onCompleted: () => void | Promise<void>;
}

interface Submission {
  content: string;
  systemPrompt: string;
  history: ChatMessage[];
}

const PROVIDER_DEFAULTS: Record<string, { endpoint: string; model: string; apiKeyEnv: string }> = {
  openai: { endpoint: 'https://api.openai.com/v1', model: 'gpt-4o', apiKeyEnv: 'OPENAI_API_KEY' },
  anthropic: {
    endpoint: 'https://api.anthropic.com',
    model: 'claude-sonnet-4-5',
    apiKeyEnv: 'ANTHROPIC_API_KEY',
  },
  ollama: { endpoint: 'http://localhost:11434', model: 'llama3.2', apiKeyEnv: '' },
};

function formatDuration(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(2)}s` : `${ms} ms`;
}

function formatCost(value: number): string {
  return `$${value.toFixed(6)}`;
}

export function Runner({ onCompleted }: RunnerProps) {
  const [provider, setProvider] = React.useState('openai');
  const [endpoint, setEndpoint] = React.useState(PROVIDER_DEFAULTS.openai.endpoint);
  const [model, setModel] = React.useState(PROVIDER_DEFAULTS.openai.model);
  const [temperature, setTemperature] = React.useState('0.7');
  const [maxTokens, setMaxTokens] = React.useState('1024');
  const [topP, setTopP] = React.useState('1.0');
  const [apiKey, setApiKey] = React.useState('');
  const [apiKeyEnv, setApiKeyEnv] = React.useState(PROVIDER_DEFAULTS.openai.apiKeyEnv);
  const [extraParams, setExtraParams] = React.useState('');
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [systemPrompt, setSystemPrompt] = React.useState('');
  const [messages, setMessages] = React.useState<ChatMessage[]>([]);
  const [input, setInput] = React.useState('');
  const [output, setOutput] = React.useState('');
  const [metrics, setMetrics] = React.useState<RunMetrics | null>(null);
  const [redactedCount, setRedactedCount] = React.useState(0);
  const [error, setError] = React.useState<string | null>(null);
  const [previewError, setPreviewError] = React.useState<string | null>(null);
  const [cancelled, setCancelled] = React.useState(false);
  const [running, setRunning] = React.useState(false);
  const [cancelling, setCancelling] = React.useState(false);
  const [preview, setPreview] = React.useState<{ text: string; count: number } | null>(null);

  const runningRef = React.useRef(false);
  const activeRunIdRef = React.useRef<string | null>(null);
  const lastSubmissionRef = React.useRef<Submission | null>(null);

  const handleProviderChange = (value: string) => {
    setProvider(value);
    const defaults = PROVIDER_DEFAULTS[value];
    if (defaults) {
      setEndpoint(defaults.endpoint);
      setModel(defaults.model);
      setApiKeyEnv(defaults.apiKeyEnv);
    }
  };

  const submit = async (
    content: string,
    systemPromptValue: string,
    history: ChatMessage[],
    appendUser: boolean,
  ) => {
    const params: Record<string, unknown> = {};
    if (temperature !== '' && Number.isFinite(Number(temperature))) {
      params.temperature = Number(temperature);
    }
    if (maxTokens !== '' && Number.isFinite(Number(maxTokens))) {
      params.max_tokens = Number(maxTokens);
    }
    if (topP !== '' && Number.isFinite(Number(topP))) {
      params.top_p = Number(topP);
    }
    if (extraParams.trim()) {
      try {
        Object.assign(params, JSON.parse(extraParams) as Record<string, unknown>);
      } catch {
        lastSubmissionRef.current = null;
        setError('Extra params must be valid JSON.');
        return;
      }
    }

    const fullMessages: ChatMessage[] = [];
    if (systemPromptValue.trim()) {
      fullMessages.push({ role: 'system', content: systemPromptValue.trim() });
    }
    fullMessages.push(...history, { role: 'user', content });

    if (appendUser) {
      setMessages((previous) => [...previous, { role: 'user', content }]);
    }
    setInput('');
    setOutput('');
    setMetrics(null);
    setRedactedCount(0);
    setCancelled(false);
    setError(null);
    setPreviewError(null);
    setPreview(null);
    runningRef.current = true;
    activeRunIdRef.current = null;
    setRunning(true);

    try {
      const response = await executeRun({
        provider,
        endpoint,
        model,
        params: JSON.stringify(params),
        messages: fullMessages,
        api_key: apiKey.trim() || null,
        api_key_env: apiKeyEnv.trim() || null,
        prompt_id: null,
        endpoint_id: null,
      });
      activeRunIdRef.current = response.run_id;
    } catch (cause) {
      runningRef.current = false;
      setRunning(false);
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const finalize = React.useCallback(
    (done: DoneEvent) => {
      setOutput(done.output);
      setMetrics(done.metrics);
      setRedactedCount(done.redacted_count);
      setCancelled(done.cancelled);
      setRunning(false);
      setCancelling(false);
      setError(null);
      runningRef.current = false;
      activeRunIdRef.current = null;
      lastSubmissionRef.current = null;
      if (!done.cancelled) {
        setMessages((previous) => [...previous, { role: 'assistant', content: done.output }]);
      }
      void onCompleted();
    },
    [onCompleted],
  );

  React.useEffect(() => {
    const cleanups: Array<() => void> = [];
    let disposed = false;

    const subscribe = async (unlisten: UnlistenFn) => {
      if (disposed) {
        unlisten();
      } else {
        cleanups.push(unlisten);
      }
    };

    void listen<ChunkEvent>('run:chunk', (event) => {
      if (!runningRef.current) return;
      if (activeRunIdRef.current && event.payload.run_id !== activeRunIdRef.current) return;
      setOutput((previous) => previous + event.payload.text);
    }).then((unlisten) => subscribe(unlisten));

    void listen<DoneEvent>('run:done', (event) => {
      if (!runningRef.current) return;
      if (activeRunIdRef.current && event.payload.run_id !== activeRunIdRef.current) return;
      finalize(event.payload);
    }).then((unlisten) => subscribe(unlisten));

    void listen<ErrorEvent>('run:error', (event) => {
      if (!runningRef.current) return;
      if (activeRunIdRef.current && event.payload.run_id !== activeRunIdRef.current) return;
      setError(event.payload.message);
      setRunning(false);
      setCancelling(false);
      runningRef.current = false;
      activeRunIdRef.current = null;
    }).then((unlisten) => subscribe(unlisten));

    return () => {
      disposed = true;
      cleanups.forEach((unlisten) => unlisten());
    };
  }, [finalize]);

  const handleSend = () => {
    const content = input.trim();
    if (!content || running || cancelling) return;
    lastSubmissionRef.current = { content, systemPrompt, history: messages };
    void submit(content, systemPrompt, messages, true);
  };

  const handleRetry = () => {
    const submission = lastSubmissionRef.current;
    if (!submission || running || cancelling) return;
    void submit(submission.content, submission.systemPrompt, submission.history, false);
  };

  const handleCancel = async () => {
    const runId = activeRunIdRef.current;
    if (!runId) return;
    setCancelling(true);
    await cancelRun(runId);
  };

  const handlePreview = async () => {
    const source = input.trim() || messages.map((message) => message.content).join('\n');
    if (!source) return;
    setPreviewError(null);
    try {
      const result = await redactText(source);
      setPreview({ text: result.text, count: result.count });
    } catch (cause) {
      setPreviewError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const status = error
    ? 'Error'
    : running
      ? cancelling
        ? 'Cancelling'
        : 'Streaming'
      : cancelled
        ? 'Cancelled'
        : metrics
          ? 'Done'
          : 'Idle';

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold">Runner</h2>
          <p className="text-sm text-slate-500">Stream a completion, inspect metrics, and keep redacted ledger records.</p>
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={handlePreview}>
            Preview redaction
          </Button>
          <Button variant="secondary" onClick={() => setDrawerOpen(true)}>
            Model params
          </Button>
        </div>
      </div>

      {previewError && (
        <p role="alert" className="rounded-md bg-amber-50 px-3 py-2 text-sm text-amber-900">
          {previewError}
        </p>
      )}

      <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <Card>
          <CardHeader>
            <CardTitle>Prompt composer</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <input
              className="w-full rounded-md border border-slate-300 px-2 py-2"
              value={systemPrompt}
              onChange={(event) => setSystemPrompt(event.target.value)}
              placeholder="System prompt (optional)"
            />
            <div className="max-h-48 space-y-2 overflow-y-auto rounded-md bg-slate-50 p-3">
              {messages.length === 0 && (
                <p className="py-4 text-center text-sm text-slate-500">
                  No messages yet. Write a prompt below and send it.
                </p>
              )}
              {messages.map((message, index) => (
                <div key={index} className={message.role === 'user' ? 'text-sm' : 'text-sm text-slate-600'}>
                  <span className="font-semibold">{message.role}: </span>
                  <span className="whitespace-pre-wrap">{message.content}</span>
                </div>
              ))}
            </div>
            <textarea
              className="h-28 w-full rounded-md border border-slate-300 px-2 py-2 text-sm"
              value={input}
              onChange={(event) => setInput(event.target.value)}
              placeholder="Ask something…"
            />
            <div className="flex flex-wrap items-center gap-2">
              <Button onClick={handleSend} disabled={running || input.trim().length === 0}>
                {running ? 'Running…' : 'Send'}
              </Button>
              <Button variant="outline" onClick={handleCancel} disabled={!running || cancelling}>
                Cancel
              </Button>
              {error && lastSubmissionRef.current && (
                <Button
                  variant="secondary"
                  onClick={handleRetry}
                  disabled={running || cancelling}
                >
                  Retry
                </Button>
              )}
              <span className="text-sm text-slate-500">
                {model} · {provider}
              </span>
            </div>
            {error && (
              <div role="alert" className="rounded-md border border-red-200 bg-red-50 p-3 text-sm text-red-700">
                <p className="font-medium">Run failed</p>
                <p className="mt-1 whitespace-pre-wrap">{error}</p>
                <div className="mt-2 flex gap-2">
                  <Button size="sm" variant="outline" onClick={handleRetry} disabled={running || cancelling}>
                    Retry
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setError(null)}>
                    Dismiss
                  </Button>
                </div>
              </div>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex flex-row items-center justify-between space-y-0">
            <CardTitle>Output</CardTitle>
            <div className="flex items-center gap-2">
              <span
                className={`rounded-full px-2 py-1 text-xs font-medium ${
                  status === 'Error'
                    ? 'bg-red-100 text-red-700'
                    : status === 'Streaming' || status === 'Cancelling' || status === 'Cancelled'
                      ? 'bg-amber-100 text-amber-800'
                      : 'bg-slate-100 text-slate-700'
                }`}
              >
                {status}
              </span>
              <span
                className={`rounded-full px-2 py-1 text-xs font-medium ${
                  redactedCount > 0 ? 'bg-amber-100 text-amber-800' : 'bg-emerald-100 text-emerald-800'
                }`}
              >
                {redactedCount > 0 ? `Redacted ${redactedCount}` : 'No secrets detected'}
              </span>
            </div>
          </CardHeader>
          <CardContent className="space-y-3">
            <div className="max-h-80 min-h-40 overflow-auto rounded-lg bg-slate-950 p-4 font-mono text-sm text-slate-100 whitespace-pre-wrap">
              {output || (running ? 'Streaming…' : 'No output yet. Send a prompt to stream a completion.')}
            </div>

            {metrics && (
              <div className="grid grid-cols-2 gap-2 text-sm sm:grid-cols-4">
                <div className="rounded-md bg-slate-50 p-2">
                  <div className="text-xs text-slate-500">Latency</div>
                  <div>{formatDuration(metrics.latency_ms)}</div>
                </div>
                <div className="rounded-md bg-slate-50 p-2">
                  <div className="text-xs text-slate-500">TTFT</div>
                  <div>{formatDuration(metrics.ttft_ms)}</div>
                </div>
                <div className="rounded-md bg-slate-50 p-2">
                  <div className="text-xs text-slate-500">Tokens</div>
                  <div>
                    {metrics.prompt_tokens}/{metrics.output_tokens}
                    {metrics.tokens_estimated && <span className="text-xs text-amber-700"> (est)</span>}
                  </div>
                </div>
                <div className="rounded-md bg-slate-50 p-2">
                  <div className="text-xs text-slate-500">Cost</div>
                  <div>{formatCost(metrics.cost_usd)}</div>
                </div>
              </div>
            )}

            {preview && (
              <div className="space-y-1 rounded-md border border-amber-300 bg-amber-50 p-3">
                <div className="text-sm font-medium text-amber-900">
                  Redaction preview — {preview.count} item{preview.count === 1 ? '' : 's'} redacted
                </div>
                <pre className="max-h-40 overflow-auto whitespace-pre-wrap font-mono text-xs text-amber-950">
                  {preview.text}
                </pre>
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      {drawerOpen && (
        <ModelDrawer
          provider={provider}
          onProviderChange={handleProviderChange}
          endpoint={endpoint}
          onEndpointChange={setEndpoint}
          model={model}
          onModelChange={setModel}
          temperature={temperature}
          onTemperatureChange={setTemperature}
          maxTokens={maxTokens}
          onMaxTokensChange={setMaxTokens}
          topP={topP}
          onTopPChange={setTopP}
          apiKey={apiKey}
          onApiKeyChange={setApiKey}
          apiKeyEnv={apiKeyEnv}
          onApiKeyEnvChange={setApiKeyEnv}
          extraParams={extraParams}
          onExtraParamsChange={setExtraParams}
          onClose={() => setDrawerOpen(false)}
        />
      )}
    </div>
  );
}

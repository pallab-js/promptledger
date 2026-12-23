import { invoke as tauriInvoke } from '@tauri-apps/api/core';

const IS_TAURI = typeof window !== 'undefined' && !!(window as unknown as { __TAURI__?: unknown }).__TAURI__;

async function safeInvoke<T>(cmd: string, args?: any): Promise<T> {
  if (!IS_TAURI) {
    throw new Error(`Tauri API '${cmd}' is not available in the browser`);
  }
  return tauriInvoke<T>(cmd, args);
}

export async function ping(): Promise<string> {
  return safeInvoke<string>('ping');
}

export interface CreatePromptInput {
  title: string;
  content: string;
}

export interface Prompt {
  id: string;
  title: string;
  content: string;
  variables: string;
  created_at: string;
  updated_at: string;
}

export async function createPrompt(input: CreatePromptInput): Promise<Prompt> {
  return safeInvoke<Prompt>('prompt_create', { input });
}

export async function listPrompts(): Promise<Prompt[]> {
  return safeInvoke<Prompt[]>('prompt_list');
}

export async function getPrompt(id: string): Promise<Prompt | null> {
  return safeInvoke<Prompt | null>('prompt_get', { id });
}

export async function deletePrompt(id: string): Promise<void> {
  return safeInvoke<void>('prompt_delete', { id });
}

export interface CreateRunInput {
  prompt_id: string;
  endpoint_id: string;
  model: string;
  params?: string;
  output: string;
  latency_ms: number;
}

export interface RunMetrics {
  provider: string;
  model: string;
  output_chars: number;
  output_tokens: number;
  prompt_tokens: number;
  total_tokens: number;
  ttft_ms: number;
  latency_ms: number;
  cost_usd: number;
  tokens_estimated: boolean;
}

export interface Run {
  id: string;
  prompt_id: string;
  endpoint_id: string;
  model: string;
  params: string;
  output: string;
  latency_ms: number;
  provider: string;
  prompt_tokens: number;
  completion_tokens: number;
  ttft_ms: number;
  cost_usd: number;
  redacted_count: number;
  created_at: string;
}

export interface ChatMessage {
  role: string;
  content: string;
}

export interface ExecuteRunInput {
  provider: string;
  endpoint: string;
  model: string;
  params: string | null;
  messages: ChatMessage[];
  api_key: string | null;
  api_key_env: string | null;
  prompt_id: string | null;
  endpoint_id: string | null;
}

export interface ExecuteRunResponse {
  run_id: string;
}

export interface ChunkEvent {
  run_id: string;
  text: string;
}

export interface DoneEvent {
  run_id: string;
  output: string;
  metrics: RunMetrics;
  redacted_count: number;
  cancelled: boolean;
  persisted_run_id: string | null;
}

export interface ErrorEvent {
  run_id: string;
  message: string;
}

export interface RedactionPreview {
  text: string;
  count: number;
}

export async function createRun(input: CreateRunInput): Promise<Run> {
  return safeInvoke<Run>('run_create', { input });
}

export async function listRuns(promptId?: string): Promise<Run[]> {
  return safeInvoke<Run[]>('run_list', { promptId });
}

export async function executeRun(input: ExecuteRunInput): Promise<ExecuteRunResponse> {
  return safeInvoke<ExecuteRunResponse>('execute_run', { input });
}

export async function cancelRun(runId: string): Promise<boolean> {
  return safeInvoke<boolean>('cancel_run', { runId });
}

export async function redactText(text: string): Promise<RedactionPreview> {
  return safeInvoke<RedactionPreview>('redact_text', { text });
}

export interface Evaluation {
  id: string;
  run_id: string;
  comparison_run_id: string | null;
  rubric: string;
  verdict: string | null;
  rubric_notes: string;
  tags: string[];
  created_at: string;
}

export interface CreateEvaluationInput {
  runId: string;
  comparisonRunId: string | null;
  rubric: string;
  verdict: string | null;
  rubricNotes: string;
  tags: string[];
}

export type Verdict = 'a' | 'b' | 'tie' | 'none';

export async function createEvaluation(input: CreateEvaluationInput): Promise<Evaluation> {
  return safeInvoke<Evaluation>('evaluation_create', { input });
}

export async function listEvaluations(runId: string): Promise<Evaluation[]> {
  return safeInvoke<Evaluation[]>('evaluation_list', { runId });
}

export async function deleteEvaluation(id: string): Promise<void> {
  return safeInvoke<void>('evaluation_delete', { id });
}

export type FixtureFormat = 'json' | 'jsonl';

export interface ImportResult {
  endpoints_imported: number;
  prompts_imported: number;
  runs_imported: number;
  suites_imported: number;
  skipped: number;
  redacted: boolean;
}

export interface FixtureSummary {
  prompts: number;
  runs: number;
  suites: number;
}

export interface Suite {
  id: string;
  name: string;
  description: string;
  tags: string[];
  created_at: string;
  run_count: number;
}

export interface CreateSuiteInput {
  name: string;
  description: string;
  tags: string[];
  run_ids: string[];
}

export async function exportFixtures(
  format: FixtureFormat,
  redact: boolean,
): Promise<string> {
  return safeInvoke<string>('export_fixtures', { format, redact });
}

export async function importFixtures(
  format: FixtureFormat,
  content: string,
  redact: boolean,
): Promise<ImportResult> {
  return safeInvoke<ImportResult>('import_fixtures', { format, content, redact });
}

export async function fixtureSummary(): Promise<FixtureSummary> {
  return safeInvoke<FixtureSummary>('fixture_summary');
}

export async function listSuites(): Promise<Suite[]> {
  return safeInvoke<Suite[]>('list_suites');
}

export async function createSuite(input: CreateSuiteInput): Promise<Suite> {
  return safeInvoke<Suite>('create_suite', { input });
}

export async function deleteSuite(id: string): Promise<void> {
  return safeInvoke<void>('delete_suite', { id });
}

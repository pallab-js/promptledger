import { Button } from '@/components/ui/button';

export interface ModelDrawerProps {
  provider: string;
  onProviderChange: (value: string) => void;
  endpoint: string;
  onEndpointChange: (value: string) => void;
  model: string;
  onModelChange: (value: string) => void;
  temperature: string;
  onTemperatureChange: (value: string) => void;
  maxTokens: string;
  onMaxTokensChange: (value: string) => void;
  topP: string;
  onTopPChange: (value: string) => void;
  apiKey: string;
  onApiKeyChange: (value: string) => void;
  apiKeyEnv: string;
  onApiKeyEnvChange: (value: string) => void;
  extraParams: string;
  onExtraParamsChange: (value: string) => void;
  onClose: () => void;
}

export function ModelDrawer({
  provider,
  onProviderChange,
  endpoint,
  onEndpointChange,
  model,
  onModelChange,
  temperature,
  onTemperatureChange,
  maxTokens,
  onMaxTokensChange,
  topP,
  onTopPChange,
  apiKey,
  onApiKeyChange,
  apiKeyEnv,
  onApiKeyEnvChange,
  extraParams,
  onExtraParamsChange,
  onClose,
}: ModelDrawerProps) {
  return (
    <div className="fixed inset-0 z-40 flex justify-end">
      <div className="absolute inset-0 bg-slate-900/30" onClick={onClose} />
      <aside className="relative h-full w-full max-w-sm overflow-y-auto bg-white p-6 shadow-xl">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-semibold">Model &amp; params</h2>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close drawer">
            ×
          </Button>
        </div>

        <div className="mt-6 space-y-4">
          <label className="block space-y-1 text-sm font-medium">
            Provider
            <select
              className="w-full rounded-md border border-slate-300 px-2 py-2"
              value={provider}
              onChange={(event) => onProviderChange(event.target.value)}
            >
              <option value="openai">OpenAI compatible</option>
              <option value="anthropic">Anthropic compatible</option>
              <option value="ollama">Ollama</option>
            </select>
          </label>

          <label className="block space-y-1 text-sm font-medium">
            Endpoint
            <input
              className="w-full rounded-md border border-slate-300 px-2 py-2 font-mono text-sm"
              value={endpoint}
              onChange={(event) => onEndpointChange(event.target.value)}
              placeholder="https://api.openai.com/v1"
            />
          </label>

          <label className="block space-y-1 text-sm font-medium">
            Model
            <input
              className="w-full rounded-md border border-slate-300 px-2 py-2 font-mono text-sm"
              value={model}
              onChange={(event) => onModelChange(event.target.value)}
              placeholder="gpt-4o"
            />
          </label>

          <div className="grid grid-cols-2 gap-3">
            <label className="block space-y-1 text-sm font-medium">
              Temperature
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={temperature}
                onChange={(event) => onTemperatureChange(event.target.value)}
                placeholder="0.7"
              />
            </label>
            <label className="block space-y-1 text-sm font-medium">
              Max tokens
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={maxTokens}
                onChange={(event) => onMaxTokensChange(event.target.value)}
                placeholder="1024"
              />
            </label>
            <label className="block space-y-1 text-sm font-medium">
              Top-p
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2"
                value={topP}
                onChange={(event) => onTopPChange(event.target.value)}
                placeholder="1.0"
              />
            </label>
            <label className="block space-y-1 text-sm font-medium">
              API key env
              <input
                className="w-full rounded-md border border-slate-300 px-2 py-2 font-mono text-sm"
                value={apiKeyEnv}
                onChange={(event) => onApiKeyEnvChange(event.target.value)}
                placeholder="OPENAI_API_KEY"
              />
            </label>
          </div>

          <label className="block space-y-1 text-sm font-medium">
            API key (optional)
            <input
              type="password"
              className="w-full rounded-md border border-slate-300 px-2 py-2"
              value={apiKey}
              onChange={(event) => onApiKeyChange(event.target.value)}
              placeholder="Leave blank to use the env var"
            />
          </label>

          <label className="block space-y-1 text-sm font-medium">
            Extra params (JSON)
            <textarea
              className="h-24 w-full rounded-md border border-slate-300 px-2 py-2 font-mono text-xs"
              value={extraParams}
              onChange={(event) => onExtraParamsChange(event.target.value)}
              placeholder='{"seed": 42}'
            />
          </label>
        </div>

        <Button className="mt-6 w-full" onClick={onClose}>
          Done
        </Button>
      </aside>
    </div>
  );
}

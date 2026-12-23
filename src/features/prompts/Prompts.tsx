import * as React from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { createPrompt, deletePrompt, listPrompts, type Prompt } from '@/lib/ipc';

export function Prompts() {
  const [prompts, setPrompts] = React.useState<Prompt[]>([]);
  const [title, setTitle] = React.useState('');
  const [content, setContent] = React.useState('');
  const [error, setError] = React.useState<string | null>(null);

  const refresh = React.useCallback(async () => {
    try {
      setPrompts(await listPrompts());
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, []);

  React.useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = async () => {
    if (!title.trim()) return;
    try {
      await createPrompt({ title, content });
      setTitle('');
      setContent('');
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const handleDelete = async (id: string) => {
    await deletePrompt(id);
    await refresh();
  };

  return (
    <div className="space-y-4">
      <h2 className="text-xl font-bold">Prompts</h2>
      <Card>
        <CardHeader>
          <CardTitle>Create Prompt</CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          <input
            className="w-full rounded-md border border-slate-300 px-2 py-1"
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            placeholder="Title"
          />
          <textarea
            className="w-full rounded-md border border-slate-300 px-2 py-1"
            value={content}
            onChange={(event) => setContent(event.target.value)}
            placeholder="Content"
          />
          <Button onClick={handleCreate}>Create</Button>
        </CardContent>
      </Card>
      {error && (
        <div role="alert" className="rounded-md border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700">
          <p className="font-medium">Could not load prompts.</p>
          <p className="mt-1 whitespace-pre-wrap">{error}</p>
          <Button size="sm" onClick={refresh}>Retry</Button>
        </div>
      )}
      <div className="space-y-2">
        {prompts.map((prompt) => (
          <Card key={prompt.id}>
            <CardHeader>
              <CardTitle>{prompt.title}</CardTitle>
            </CardHeader>
            <CardContent className="flex justify-between items-start gap-4">
              <p className="text-sm whitespace-pre-wrap">{prompt.content}</p>
              <Button variant="destructive" onClick={() => handleDelete(prompt.id)}>
                Delete
              </Button>
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}

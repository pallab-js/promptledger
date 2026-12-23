import { test, expect } from '@playwright/test';

test.use({ ignoreHTTPSErrors: true });

const TABS = [
  { name: 'Runner', heading: 'Runner' },
  { name: 'Ledger', heading: 'Run ledger' },
  { name: 'Prompts', heading: 'Prompts' },
  { name: 'Compare', heading: 'Compare runs' },
  { name: 'Fixtures', heading: 'Fixtures' },
];

test.describe('PromptLedger app', () => {
  test('should load without crashing and render shell', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'PromptLedger', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Runner' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Ledger' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Prompts' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Compare' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Fixtures' })).toBeVisible();
  });

  test('should navigate between all tabs', async ({ page }) => {
    await page.goto('/');
    for (const tab of TABS) {
      await page.getByRole('button', { name: tab.name }).click({ force: true });
      await page.waitForTimeout(300);
      await expect(
        page.getByRole('heading', { name: tab.heading, exact: true }),
      ).toBeVisible({ timeout: 5000 });
    }
  });

  test('runner tab should render basic controls', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Runner' }).click();
    await expect(page.getByRole('heading', { name: 'Runner', exact: true })).toBeVisible();
    await expect(page.getByPlaceholder('Ask something…')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Send' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Model params' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Preview redaction' })).toBeVisible();
  });

  test('ledger tab should render empty or error state when tauri unavailable', async ({
    page,
  }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Ledger' }).click();
    await expect(page.getByRole('heading', { name: 'Run ledger', exact: true })).toBeVisible();
    await expect(
      page.locator('text=/No runs yet|No runs match this filter|Could not load runs/'),
    ).toBeVisible({ timeout: 5000 });
  });

  test('prompts tab should render create form', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Prompts' }).click();
    await expect(page.getByRole('heading', { name: 'Prompts', exact: true })).toBeVisible();
    await expect(page.getByPlaceholder('Title')).toBeVisible();
    await expect(page.getByPlaceholder('Content')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Create' })).toBeVisible();
  });

  test('compare tab should render empty or error state', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Compare' }).click();
    await expect(page.getByRole('heading', { name: 'Compare runs', exact: true })).toBeVisible();
    await expect(
      page.locator('text=/No runs to compare|No runs match|Could not load runs/'),
    ).toBeVisible({ timeout: 5000 });
  });

  test('fixtures tab should render export/import controls', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Fixtures' }).click({ force: true });
    await expect(page.getByRole('heading', { name: 'Fixtures', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Export JSON' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Choose file' })).toBeVisible();
  });

  test('should open and close command palette', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Command palette' }).click();
    await expect(page.getByRole('dialog', { name: 'Command palette' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog', { name: 'Command palette' })).not.toBeVisible();
  });

  test('should not have uncaught page errors unrelated to tauri', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (err) => errors.push(err.message));
    await page.goto('/');
    await page.waitForTimeout(2000);
    const unexpected = errors.filter(
      (e) => !e.includes('invoke') && !e.includes('Tauri') && !e.includes('__TAURI__'),
    );
    expect(unexpected).toEqual([]);
  });

  test('responsive layout on mobile viewport', async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 812 });
    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'PromptLedger', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Runner' }).click();
    await expect(page.getByRole('heading', { name: 'Runner', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Ledger' }).click();
    await expect(page.getByRole('heading', { name: 'Run ledger', exact: true })).toBeVisible();
  });
});

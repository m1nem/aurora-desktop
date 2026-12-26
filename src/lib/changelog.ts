import { APP_VERSION, GITHUB_REPO, GITHUB_URL, RELEASES_URL } from '@/lib/appInfo';

export type ChangelogSource = 'release' | 'compare' | 'tags';
export type ChangelogFailure = 'offline' | 'unpublished' | 'unavailable';

export interface ChangelogResult {
  ok: boolean;
  bullets: string[];
  source: ChangelogSource | null;
  fromTag: string | null;
  toTag: string;
  rangeLabel: string;
  url: string;
  compareUrl: string;
  failure: ChangelogFailure | null;
  fetchedAt: number;
}

interface CacheEntry extends ChangelogResult {
  key: string;
}

const CACHE_KEY = 'aurora-changelog-cache-v1';
const SUCCESS_TTL_MS = 24 * 60 * 60 * 1000;
const FAILURE_TTL_MS = 5 * 60 * 1000;
const MAX_BULLETS = 15;
const REQUEST_TIMEOUT_MS = 9000;

export function normalizeVersion(value: string): string {
  return value.trim().replace(/^v/i, '');
}

export function compareVersions(a: string, b: string): number {
  const left = normalizeVersion(a).split(/[.-]/);
  const right = normalizeVersion(b).split(/[.-]/);
  const length = Math.max(left.length, right.length);
  for (let i = 0; i < length; i += 1) {
    const l = left[i] ?? '0';
    const r = right[i] ?? '0';
    const ln = Number.parseInt(l, 10);
    const rn = Number.parseInt(r, 10);
    if (Number.isFinite(ln) && Number.isFinite(rn)) {
      if (ln !== rn) return ln < rn ? -1 : 1;
      continue;
    }
    if (l !== r) return l < r ? -1 : 1;
  }
  return 0;
}

function cleanLine(line: string): string {
  return line
    .replace(/<[^>]*>/g, '')
    .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/[*_`~]/g, '')
    .replace(/\s+/g, ' ')
    .trim();
}

function isNoiseCommit(message: string): boolean {
  const first = message.split('\n')[0].trim();
  if (!first) return true;
  if (/^merge\b/i.test(first)) return true;
  if (/^changed the project versions$/i.test(first)) return true;
  if (/^release:\s*auroramp/i.test(first)) return true;
  if (/^bump(ed)?\s+(the\s+)?version/i.test(first)) return true;
  return false;
}

function uniqueBullets(items: string[]): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of items) {
    const text = cleanLine(raw);
    if (!text) continue;
    const key = text.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(text);
    if (out.length >= MAX_BULLETS) break;
  }
  return out;
}

/** Extract concise commit summaries from a GitHub compare API payload. */
export function parseComparePayload(payload: unknown): string[] {
  if (!payload || typeof payload !== 'object') return [];
  const commits = (payload as { commits?: unknown }).commits;
  if (!Array.isArray(commits)) return [];
  const messages: string[] = [];
  for (const entry of commits) {
    if (!entry || typeof entry !== 'object') continue;
    const commit = (entry as { commit?: { message?: unknown } }).commit;
    const message = commit && typeof commit.message === 'string' ? commit.message : '';
    if (!message || isNoiseCommit(message)) continue;
    messages.push(message.split('\n')[0]);
  }
  return uniqueBullets(messages);
}

/** Convert a release markdown body into safe plain-text bullet strings. */
export function parseReleaseBody(body: unknown): string[] {
  if (typeof body !== 'string') return [];
  const lines = body.replace(/\r\n?/g, '\n').split('\n');
  const bullets: string[] = [];
  const plain: string[] = [];
  let inCode = false;
  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (line.startsWith('```')) {
      inCode = !inCode;
      continue;
    }
    if (inCode || !line) continue;
    if (/^<!--.*-->$/.test(line)) continue;
    if (/^#{1,6}\s+/.test(line)) continue;
    if (/^(full changelog|contributors|new contributors)\b/i.test(cleanLine(line))) continue;
    const bulletMatch = line.match(/^(?:[-*+]|\d+[.)])\s+(.+)$/);
    if (bulletMatch) {
      const text = cleanLine(bulletMatch[1]);
      if (text) bullets.push(text);
      continue;
    }
    if (!line.startsWith('>') && !/^!\[/.test(line) && !/^\[!\[/.test(line)) {
      const text = cleanLine(line);
      if (text && text.length > 2) plain.push(text);
    }
  }
  const list = bullets.length > 0 ? bullets : plain;
  return uniqueBullets(list.map((item) => (item.length > 240 ? `${item.slice(0, 237)}…` : item)));
}

function readCache(): Record<string, CacheEntry> {
  if (typeof window === 'undefined') return {};
  try {
    const raw = window.localStorage.getItem(CACHE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as { entries?: Record<string, CacheEntry> };
    return parsed && typeof parsed === 'object' && parsed.entries ? parsed.entries : {};
  } catch {
    return {};
  }
}

function writeCache(entries: Record<string, CacheEntry>): void {
  if (typeof window === 'undefined') return;
  try {
    const keys = Object.keys(entries);
    if (keys.length > 12) {
      keys
        .sort((a, b) => entries[b].fetchedAt - entries[a].fetchedAt)
        .slice(12)
        .forEach((key) => delete entries[key]);
    }
    window.localStorage.setItem(CACHE_KEY, JSON.stringify({ entries }));
  } catch {
    // Cache is best-effort only.
  }
}

function cacheFresh(entry: CacheEntry | undefined): entry is CacheEntry {
  if (!entry) return false;
  const ttl = entry.ok ? SUCCESS_TTL_MS : FAILURE_TTL_MS;
  return Date.now() - entry.fetchedAt < ttl;
}

async function fetchJson(url: string): Promise<{ status: number; data: unknown }> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
  try {
    const response = await fetch(url, {
      headers: { Accept: 'application/vnd.github+json' },
      signal: controller.signal,
    });
    if (!response.ok) return { status: response.status, data: null };
    return { status: response.status, data: await response.json().catch(() => null) };
  } catch (error) {
    const status = error instanceof Error && error.name === 'AbortError' ? 408 : 0;
    return { status, data: null };
  } finally {
    clearTimeout(timer);
  }
}

function releaseTagCandidates(version: string): string[] {
  const normalized = normalizeVersion(version);
  return [`v${normalized}`, normalized];
}

async function fetchReleaseNotes(version: string): Promise<{ bullets: string[]; url: string } | null> {
  for (const tag of releaseTagCandidates(version)) {
    const { status, data } = await fetchJson(
      `https://api.github.com/repos/${GITHUB_REPO}/releases/tags/${encodeURIComponent(tag)}`
    );
    if (status === 404) continue;
    if (status !== 200 || !data || typeof data !== 'object') return null;
    const release = data as { body?: unknown; html_url?: unknown };
    const bullets = parseReleaseBody(release.body);
    if (bullets.length === 0) return null;
    return {
      bullets,
      url:
        typeof release.html_url === 'string' && /^https:\/\//i.test(release.html_url)
          ? release.html_url
          : `${RELEASES_URL}/tag/${tag}`,
    };
  }
  return null;
}

async function fetchCompare(
  fromVersion: string,
  toVersion: string
): Promise<
  | { ok: true; bullets: string[]; fromTag: string; toTag: string; url: string; compareUrl: string }
  | { ok: false; status: number; compareUrl: string }
> {
  const fromTags = releaseTagCandidates(fromVersion);
  const toTags = releaseTagCandidates(toVersion);
  const attempts: Array<[string, string]> = [];
  for (const fromTag of fromTags) {
    for (const toTag of toTags) attempts.push([fromTag, toTag]);
  }
  let lastStatus = 0;
  let lastCompareUrl = `${GITHUB_URL}/compare/${encodeURIComponent(fromTags[0])}...${encodeURIComponent(toTags[0])}`;
  for (const [fromTag, toTag] of attempts) {
    const compareUrl = `${GITHUB_URL}/compare/${encodeURIComponent(fromTag)}...${encodeURIComponent(toTag)}`;
    const { status, data } = await fetchJson(
      `https://api.github.com/repos/${GITHUB_REPO}/compare/${encodeURIComponent(fromTag)}...${encodeURIComponent(toTag)}`
    );
    if (status === 200 && data) {
      const payload = data as { html_url?: unknown };
      return {
        ok: true,
        bullets: parseComparePayload(data),
        fromTag,
        toTag,
        url:
          typeof payload.html_url === 'string' && /^https:\/\//i.test(payload.html_url)
            ? payload.html_url
            : compareUrl,
        compareUrl,
      };
    }
    lastStatus = status;
    lastCompareUrl = compareUrl;
    if (status !== 404) {
      return { ok: false, status, compareUrl };
    }
  }
  return { ok: false, status: lastStatus, compareUrl: lastCompareUrl };
}

async function fetchLatestNotes(toVersion: string): Promise<ChangelogResult | null> {
  const tagged = await fetchReleaseNotes(toVersion);
  if (tagged) {
    return {
      ok: true,
      bullets: tagged.bullets,
      source: 'release',
      fromTag: null,
      toTag: `v${normalizeVersion(toVersion)}`,
      rangeLabel: 'Latest release notes',
      url: tagged.url,
      compareUrl: tagged.url,
      failure: null,
      fetchedAt: Date.now(),
    };
  }

  const latest = await fetchJson(
    `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`
  );
  if (latest.status === 200 && latest.data && typeof latest.data === 'object') {
    const release = latest.data as { body?: unknown; tag_name?: unknown; html_url?: unknown };
    const bullets = parseReleaseBody(release.body);
    if (bullets.length > 0) {
      const tag = typeof release.tag_name === 'string' ? release.tag_name : `v${toVersion}`;
      const url =
        typeof release.html_url === 'string' && /^https:\/\//i.test(release.html_url)
          ? release.html_url
          : `${RELEASES_URL}/tag/${tag}`;
      return {
        ok: true,
        bullets,
        source: 'release',
        fromTag: null,
        toTag: tag,
        rangeLabel: 'Latest release notes',
        url,
        compareUrl: url,
        failure: null,
        fetchedAt: Date.now(),
      };
    }
  }

  const tags = await fetchJson(
    `https://api.github.com/repos/${GITHUB_REPO}/tags?per_page=5`
  );
  if (tags.status === 200 && Array.isArray(tags.data) && tags.data.length >= 2) {
    const list = tags.data as Array<{ name?: unknown }>;
    const names = list
      .map((entry) => (typeof entry.name === 'string' ? entry.name : ''))
      .filter(Boolean);
    if (names.length >= 2) {
      const from = normalizeVersion(names[1]);
      const to = normalizeVersion(names[0]);
      const compare = await fetchCompare(from, to);
      if (compare.ok && compare.bullets.length > 0) {
        return {
          ok: true,
          bullets: compare.bullets,
          source: 'tags',
          fromTag: compare.fromTag,
          toTag: compare.toTag,
          rangeLabel: `${compare.fromTag} → ${compare.toTag}`,
          url: compare.url,
          compareUrl: compare.compareUrl,
          failure: null,
          fetchedAt: Date.now(),
        };
      }
    }
  }
  return null;
}

function failureResult(
  key: string,
  toTag: string,
  fromTag: string | null,
  compareUrl: string,
  failure: ChangelogFailure,
  rangeLabel: string
): ChangelogResult {
  return {
    ok: false,
    bullets: [],
    source: null,
    fromTag,
    toTag,
    rangeLabel,
    url: compareUrl,
    compareUrl,
    failure,
    fetchedAt: Date.now(),
  };
}

export async function fetchChangelog(
  prevVersion: string | null,
  currVersion: string = APP_VERSION,
  force = false
): Promise<ChangelogResult> {
  const hasRange =
    Boolean(prevVersion) && compareVersions(prevVersion as string, currVersion) < 0;
  const key = hasRange
    ? `${normalizeVersion(prevVersion as string)}->${normalizeVersion(currVersion)}`
    : `latest->${normalizeVersion(currVersion)}`;
  const cache = readCache();
  if (!force && cacheFresh(cache[key])) {
    return cache[key];
  }

  let result: ChangelogResult;
  if (hasRange) {
    const from = normalizeVersion(prevVersion as string);
    const to = normalizeVersion(currVersion);
    const fallbackCompareUrl = `${GITHUB_URL}/compare/${encodeURIComponent(`v${from}`)}...${encodeURIComponent(`v${to}`)}`;
    const release = await fetchReleaseNotes(currVersion);
    if (release && release.bullets.length > 0) {
      result = {
        ok: true,
        bullets: release.bullets,
        source: 'release',
        fromTag: `v${from}`,
        toTag: `v${to}`,
        rangeLabel: `v${from} → v${to}`,
        url: release.url,
        compareUrl: fallbackCompareUrl,
        failure: null,
        fetchedAt: Date.now(),
      };
    } else {
      const compare = await fetchCompare(from, to);
      if (compare.ok) {
        result =
          compare.bullets.length > 0
            ? {
                ok: true,
                bullets: compare.bullets,
                source: 'compare',
                fromTag: compare.fromTag,
                toTag: compare.toTag,
                rangeLabel: `${compare.fromTag} → ${compare.toTag}`,
                url: compare.url,
                compareUrl: compare.compareUrl,
                failure: null,
                fetchedAt: Date.now(),
              }
            : failureResult(
                key,
                `v${to}`,
                `v${from}`,
                compare.compareUrl,
                'unavailable',
                `v${from} → v${to}`
              );
      } else {
        const failure: ChangelogFailure =
          compare.status === 404
            ? 'unpublished'
            : compare.status === 0 || compare.status === 408
              ? 'offline'
              : 'unavailable';
        result = failureResult(
          key,
          `v${to}`,
          `v${from}`,
          compare.compareUrl,
          failure,
          `v${from} → v${to}`
        );
      }
    }
  } else {
    const latest = await fetchLatestNotes(currVersion);
    if (latest) {
      result = latest;
    } else {
      const probe = await fetchJson(`https://api.github.com/repos/${GITHUB_REPO}`);
      const failure: ChangelogFailure =
        probe.status === 0 || probe.status === 408 ? 'offline' : 'unavailable';
      result = failureResult(
        key,
        `v${normalizeVersion(currVersion)}`,
        null,
        `${RELEASES_URL}/tag/v${normalizeVersion(currVersion)}`,
        failure,
        'Latest release notes'
      );
    }
  }

  const entries = readCache();
  entries[key] = { ...result, key };
  writeCache(entries);
  return result;
}

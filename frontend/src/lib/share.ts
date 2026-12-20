// Web Share Target helpers: `/share?title=…&text=…&url=…` → prefilled idea.

const URL_RE = /https?:\/\/[^\s<>"']+/i;

/** First http(s) URL in a string, with trailing punctuation removed. */
export function extractUrl(text: string | null | undefined): string | null {
  if (!text) return null;
  const m = URL_RE.exec(text);
  if (!m) return null;
  const url = m[0].replace(/[.,;:!?)\]}]+$/, '');
  try {
    const u = new URL(url);
    return u.protocol === 'http:' || u.protocol === 'https:' ? u.toString() : null;
  } catch {
    return null;
  }
}

export interface SharedIdea {
  title: string;
  url: string | null;
  description: string | null;
}

/** Hostname without `www.` – used as a title when the shared data has none. */
export function hostLabel(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}

/** Combine the share-target params into an idea: URL from `url`, else from `text`, else from `title`. */
export function parseSharedIdea(params: { title?: string | null; text?: string | null; url?: string | null }): SharedIdea {
  const url = extractUrl(params.url) ?? extractUrl(params.text) ?? extractUrl(params.title);
  const strip = (s: string | null | undefined): string => {
    let out = (s ?? '').trim();
    if (url) out = out.split(url).join('').replace(URL_RE, '').trim();
    return out;
  };
  const title = strip(params.title);
  const text = strip(params.text);
  const finalTitle = title || text.split('\n')[0]?.trim() || (url ? hostLabel(url) : '');
  const rest = text && text !== finalTitle ? text : '';
  return { title: finalTitle.slice(0, 200), url, description: rest || null };
}

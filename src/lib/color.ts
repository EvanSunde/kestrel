/** Sample an image's dominant vivid colour for ambient backgrounds. Cached per URL. */
const cache = new Map<string, string>();

export async function ambient(url: string, fallback = "#F2B544"): Promise<string> {
  if (!url) return fallback;
  const hit = cache.get(url);
  if (hit) return hit;
  try {
    const im = new Image();
    im.crossOrigin = "anonymous";
    im.src = url;
    await im.decode();
    const c = document.createElement("canvas");
    c.width = 24; c.height = 36;
    const ctx = c.getContext("2d", { willReadFrequently: true })!;
    ctx.drawImage(im, 0, 0, c.width, c.height);
    const d = ctx.getImageData(0, 0, c.width, c.height).data;
    let best = { score: -1, r: 0, g: 0, b: 0 };
    // Bucket colours, favour saturated mid-bright buckets.
    const buckets = new Map<number, { n: number; r: number; g: number; b: number }>();
    for (let i = 0; i < d.length; i += 4) {
      const r = d[i], g = d[i + 1], b = d[i + 2];
      const key = ((r >> 5) << 6) | ((g >> 5) << 3) | (b >> 5);
      const e = buckets.get(key) ?? { n: 0, r: 0, g: 0, b: 0 };
      e.n++; e.r += r; e.g += g; e.b += b;
      buckets.set(key, e);
    }
    for (const e of buckets.values()) {
      const r = e.r / e.n, g = e.g / e.n, b = e.b / e.n;
      const max = Math.max(r, g, b), min = Math.min(r, g, b);
      const sat = max === 0 ? 0 : (max - min) / max;
      const light = max / 255;
      const score = e.n * (0.25 + sat * 1.6) * (light > 0.18 && light < 0.97 ? 1 : 0.15);
      if (score > best.score) best = { score, r, g, b };
    }
    // Lift very dark picks so the glow is visible on the dark UI.
    let { r, g, b } = best;
    const max = Math.max(r, g, b, 1);
    if (max < 150) { const k = 150 / max; r *= k; g *= k; b *= k; }
    const hex = "#" + [r, g, b].map((v) => Math.round(Math.min(255, v)).toString(16).padStart(2, "0")).join("");
    cache.set(url, hex);
    return hex;
  } catch {
    return fallback;
  }
}

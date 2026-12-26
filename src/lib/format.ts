export function duration(sec: number, short = false): string {
  if (!sec || sec < 60) return sec > 0 ? "< 1 min" : short ? "0h" : "Never played";
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  if (h === 0) return `${m} min`;
  if (short || h >= 100) return `${h.toLocaleString()} h`;
  return m ? `${h} h ${m} min` : `${h} h`;
}

export function hours(sec: number): string {
  const h = sec / 3600;
  if (h < 10) return h.toFixed(1);
  return Math.round(h).toLocaleString();
}

export function ago(ts: number | null | undefined): string {
  if (!ts) return "Never";
  const d = Date.now() / 1000 - ts;
  if (d < 90) return "Just now";
  if (d < 3600) return `${Math.round(d / 60)} min ago`;
  if (d < 86400) return `${Math.round(d / 3600)} h ago`;
  const days = Math.round(d / 86400);
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  if (Math.round(days / 7) === 1) return "1 week ago";
  if (days < 60) return `${Math.round(days / 7)} weeks ago`;
  return new Date(ts * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
}

export function date(ts: number): string {
  return new Date(ts * 1000).toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const u = ["KB", "MB", "GB", "TB"];
  let i = -1;
  do { n /= 1024; i++; } while (n >= 1024 && i < u.length - 1);
  return `${n.toFixed(n < 10 ? 1 : 0)} ${u[i]}`;
}

export function clock(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = Math.floor(sec % 60);
  return h ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}` : `${m}:${String(s).padStart(2, "0")}`;
}

export const tierColor: Record<string, string> = {
  platinum: "#B8C7E0",
  gold: "#E8C15A",
  silver: "#A7AFBD",
  bronze: "#C88A5A",
  borked: "#E46A62",
  native: "#6FD3A0",
  pending: "#7C869C",
};

export function localDay(d: Date): string {
  return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10);
}

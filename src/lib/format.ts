const RESERVED_PREFIXES = new Set([
  "CON",
  "PRN",
  "AUX",
  "NUL",
  "COM1",
  "COM2",
  "COM3",
  "COM4",
  "COM5",
  "COM6",
  "COM7",
  "COM8",
  "COM9",
  "LPT1",
  "LPT2",
  "LPT3",
  "LPT4",
  "LPT5",
  "LPT6",
  "LPT7",
  "LPT8",
  "LPT9",
]);

export function formatDuration(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  const mm = String(minutes).padStart(2, "0");
  const ss = String(seconds).padStart(2, "0");
  if (hours > 0) {
    return `${String(hours).padStart(2, "0")}:${mm}:${ss}`;
  }
  return `${mm}:${ss}`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) {
    value /= 1024;
    index += 1;
  }
  const decimals = index === 0 ? 0 : value >= 100 ? 0 : 1;
  return `${value.toFixed(decimals)} ${units[index]}`;
}

export function dbToMeterPercent(db: number): number {
  if (!Number.isFinite(db)) {
    return 0;
  }
  const clamped = Math.max(-60, Math.min(0, db));
  return Math.round(((clamped + 60) / 60) * 100);
}

export function formatDb(db: number): string {
  if (!Number.isFinite(db) || db <= -59.5) {
    return "-60 dB";
  }
  return `${db.toFixed(1)} dB`;
}

export function formatTimestamp(ms: number): string {
  if (!ms) {
    return "Just now";
  }
  return new Date(ms).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function validateFilenamePrefix(prefix: string): string | null {
  if (!prefix || prefix.trim().length === 0) {
    return "Filename prefix cannot be empty.";
  }
  if (prefix.length > 128) {
    return "Filename prefix must be 128 characters or fewer.";
  }
  if (prefix !== prefix.trim() || prefix.endsWith(".")) {
    return "Prefix cannot start or end with spaces or end with a period.";
  }
  if (prefix.startsWith("-")) {
    return "Prefix cannot start with a hyphen.";
  }
  if (prefix.includes("..") || /[\\/:*?"<>|]/.test(prefix)) {
    return "Prefix cannot contain path separators, '..', or reserved characters.";
  }
  const stem = prefix.split(".")[0]?.toUpperCase() ?? "";
  if (RESERVED_PREFIXES.has(stem)) {
    return "Prefix cannot use a reserved system filename.";
  }
  return null;
}

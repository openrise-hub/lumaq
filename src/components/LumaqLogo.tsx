import { useId } from "react";

interface LumaqLogoProps {
  size?: number;
  status?: "idle" | "recording" | "paused";
  compact?: boolean;
}

export function LumaqLogo({
  size = 26,
  status = "idle",
  compact = false,
}: LumaqLogoProps) {
  const uid = useId();
  const tileGrad = `${uid}-tile`;
  const coreGrad = `${uid}-core`;
  const isPaused = status === "paused";
  const isRecording = status === "recording";

  const coreLight = isPaused ? "#FBBF24" : "#FF5C61";
  const coreMid = isPaused ? "#F59E0B" : "#E5484D";
  const coreDeep = isPaused ? "#B45309" : "#BF2630";
  const ringColor = isPaused ? "#F59E0B" : "#E5484D";

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
      className="shrink-0"
    >
      <defs>
        <linearGradient
          id={tileGrad}
          x1="12"
          y1="2"
          x2="52"
          y2="62"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stopColor="#1E212B" />
          <stop offset="100%" stopColor="#0B0D11" />
        </linearGradient>
        <linearGradient
          id={coreGrad}
          x1="22"
          y1="20"
          x2="42"
          y2="44"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stopColor={coreLight} />
          <stop offset="55%" stopColor={coreMid} />
          <stop offset="100%" stopColor={coreDeep} />
        </linearGradient>
      </defs>

      {!compact && (
        <rect
          x="2"
          y="2"
          width="60"
          height="60"
          rx="15"
          fill={`url(#${tileGrad})`}
          stroke="rgba(255,255,255,0.14)"
          strokeWidth="1.4"
        />
      )}

      <path
        d="M14.5 22.5V17.8C14.5 15.98 15.98 14.5 17.8 14.5H22.5"
        stroke={compact ? "currentColor" : "#F4F6FA"}
        strokeOpacity={compact ? 0.78 : 0.88}
        strokeWidth={compact ? 3.6 : 2.6}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M41.5 14.5H46.2C48.02 14.5 49.5 15.98 49.5 17.8V22.5"
        stroke={compact ? "currentColor" : "#F4F6FA"}
        strokeOpacity={compact ? 0.78 : 0.88}
        strokeWidth={compact ? 3.6 : 2.6}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M49.5 41.5V46.2C49.5 48.02 48.02 49.5 46.2 49.5H41.5"
        stroke={compact ? "currentColor" : "#F4F6FA"}
        strokeOpacity={compact ? 0.78 : 0.88}
        strokeWidth={compact ? 3.6 : 2.6}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M22.5 49.5H17.8C15.98 49.5 14.5 48.02 14.5 46.2V41.5"
        stroke={compact ? "currentColor" : "#F4F6FA"}
        strokeOpacity={compact ? 0.78 : 0.88}
        strokeWidth={compact ? 3.6 : 2.6}
        strokeLinecap="round"
        strokeLinejoin="round"
      />

      <circle
        cx="32"
        cy="32"
        r="14.2"
        stroke={ringColor}
        strokeOpacity={isRecording ? 0.62 : 0.34}
        strokeWidth="1.6"
      />
      <circle
        cx="32"
        cy="32"
        r="9.8"
        fill={`url(#${coreGrad})`}
        className={isRecording ? "lumaq-core-pulse" : undefined}
      />
      <circle
        cx="32"
        cy="32"
        r="9.2"
        stroke="#FFFFFF"
        strokeOpacity="0.16"
        strokeWidth="1"
      />
    </svg>
  );
}

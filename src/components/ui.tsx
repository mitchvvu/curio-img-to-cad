import {
  useEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type CSSProperties,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";

export type ToastLevel = "info" | "success" | "error";

export function Logo({ size = 24 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 1024 1024"
      aria-hidden="true"
      className="logo-mark"
    >
      <defs>
        <linearGradient id="curio-logo-bg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#ff8a5c" />
          <stop offset="0.55" stopColor="#ff6a4a" />
          <stop offset="1" stopColor="#ff542d" />
        </linearGradient>
      </defs>
      <g transform="translate(20 63.2) scale(2.5089)">
        <path
          d="M137.37,34.41L9.69,255.56c-26.1,45.21,6.53,101.73,58.73,101.73h255.36c52.21,0,84.83-56.51,58.73-101.73L254.83,34.41c-26.1-45.21-91.36-45.21-117.46,0Z"
          fill="url(#curio-logo-bg)"
        />
      </g>
      <g transform="translate(37.2 141.2) scale(0.9)">
        <path
          d="M238 660 C 330 400, 430 748, 540 470 S 706 356, 792 548"
          fill="none"
          stroke="#fff"
          strokeWidth="74"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <circle cx="792" cy="548" r="46" fill="#fff" opacity="0.9" />
      </g>
    </svg>
  );
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "primary" | "secondary" | "ghost";
  icon?: ReactNode;
  block?: boolean;
};

export function Button({
  variant = "secondary",
  icon,
  block,
  className = "",
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      className={`btn btn-${variant} ${block ? "btn-block" : ""} ${className}`}
      {...rest}
    >
      {icon ? <span className="btn-icon">{icon}</span> : null}
      <span>{children}</span>
    </button>
  );
}

export function IconButton({
  title,
  children,
  className = "",
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { title: string }) {
  return (
    <button
      className={`icon-btn ${className}`}
      title={title}
      aria-label={title}
      {...rest}
    >
      {children}
    </button>
  );
}

export function Card({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return <div className={`card ${className}`}>{children}</div>;
}

export function Slider({
  label,
  value,
  min,
  max,
  step = 1,
  decimals = 0,
  unit = "",
  hint,
  disabled,
  readOnly,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  decimals?: number;
  unit?: string;
  hint?: string;
  disabled?: boolean;
  readOnly?: boolean;
  onChange: (value: number) => void;
}) {
  const percent = max > min ? ((value - min) / (max - min)) * 100 : 0;
  const style = { "--pct": `${Math.min(100, Math.max(0, percent))}%` } as CSSProperties;
  return (
    <div
      className={`field ${disabled ? "is-disabled" : ""} ${
        readOnly ? "is-readonly" : ""
      }`}
    >
      <div className="field-head">
        <span className="field-label">{label}</span>
        <span className="field-value">
          {value.toFixed(decimals)}
          {unit}
        </span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        style={style}
        onChange={(event) => {
          if (readOnly) return;
          onChange(Number(event.target.value));
        }}
      />
      {hint ? <p className="field-hint">{hint}</p> : null}
    </div>
  );
}

export function LevelsSlider({
  label,
  black,
  white,
  min = 0,
  max = 255,
  hint,
  histogram,
  disabled,
  readOnly,
  onChange,
}: {
  label: string;
  black: number;
  white: number;
  min?: number;
  max?: number;
  hint?: string;
  histogram?: number[];
  disabled?: boolean;
  readOnly?: boolean;
  onChange: (black: number, white: number) => void;
}) {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const dragging = useRef<"black" | "white" | null>(null);
  const interactive = !disabled && !readOnly;
  const latest = useRef({ black, white, min, max, onChange });
  latest.current = { black, white, min, max, onChange };

  useEffect(() => {
    if (!interactive) return;
    const valueAt = (clientX: number) => {
      const el = trackRef.current;
      const { min: low, max: high } = latest.current;
      if (!el) return low;
      const rect = el.getBoundingClientRect();
      const ratio = rect.width > 0 ? (clientX - rect.left) / rect.width : 0;
      const clamped = Math.min(1, Math.max(0, ratio));
      return Math.round(low + clamped * (high - low));
    };
    const handleMove = (event: PointerEvent) => {
      const kind = dragging.current;
      if (!kind) return;
      const current = latest.current;
      const value = valueAt(event.clientX);
      if (kind === "black") {
        current.onChange(Math.min(value, current.white - 1), current.white);
      } else {
        current.onChange(current.black, Math.max(value, current.black + 1));
      }
    };
    const handleUp = () => {
      dragging.current = null;
    };
    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
    return () => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
    };
  }, [interactive]);

  const percent = (value: number) =>
    max > min ? ((value - min) / (max - min)) * 100 : 0;

  const hasHistogram = Array.isArray(histogram) && histogram.length > 0;
  let histogramArea = "";
  let rangeLeft = 0;
  let rangeWidth = 0;
  if (hasHistogram) {
    const bins = histogram as number[];
    const peak = Math.max(...bins, 1);
    const span = 256;
    const last = Math.max(1, bins.length - 1);
    const points = bins.map((count, index) => {
      const x = (index / last) * span;
      const ratio = Math.sqrt(Math.max(0, count) / peak);
      const y = 100 - ratio * 100;
      return `${x.toFixed(2)},${y.toFixed(2)}`;
    });
    histogramArea = `0,100 ${points.join(" ")} ${span},100`;
    const toX = (value: number) => (value / 255) * span;
    rangeLeft = toX(black);
    rangeWidth = Math.max(0, toX(white) - rangeLeft);
  }

  const startDrag =
    (kind: "black" | "white") => (event: ReactPointerEvent<HTMLButtonElement>) => {
      if (!interactive) return;
      event.preventDefault();
      dragging.current = kind;
    };

  return (
    <div
      className={`field levels ${disabled ? "is-disabled" : ""} ${
        readOnly ? "is-readonly" : ""
      }`}
    >
      <div className="field-head">
        <span className="field-label">{label}</span>
        <span className="field-value">
          {Math.round(black)} – {Math.round(white)}
        </span>
      </div>
      <div className="levels-track" ref={trackRef}>
        <span className="levels-frame" />
        <span
          className="levels-selected"
          style={{
            left: `${percent(black)}%`,
            right: `${100 - percent(white)}%`,
          }}
        />
        <button
          type="button"
          className="levels-handle is-black"
          style={{ left: `${percent(black)}%` }}
          disabled={disabled}
          aria-label={`${label} black`}
          onPointerDown={startDrag("black")}
        />
        <button
          type="button"
          className="levels-handle is-white"
          style={{ left: `${percent(white)}%` }}
          disabled={disabled}
          aria-label={`${label} white`}
          onPointerDown={startDrag("white")}
        />
      </div>
      {hasHistogram ? (
        <div className="levels-histogram" aria-hidden="true">
          <svg viewBox="0 0 256 100" preserveAspectRatio="none">
            <rect
              className="levels-histogram-range"
              x={rangeLeft}
              y={0}
              width={rangeWidth}
              height={100}
            />
            <polygon className="levels-histogram-area" points={histogramArea} />
          </svg>
        </div>
      ) : null}
      {hint ? <p className="field-hint">{hint}</p> : null}
    </div>
  );
}

export function Toggle({
  checked,
  disabled,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      className={`switch ${checked ? "is-on" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="switch-knob" />
    </button>
  );
}

export function ToggleRow({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className={`toggle-row ${disabled ? "is-disabled" : ""}`}>
      <div className="toggle-copy">
        <span className="toggle-label">{label}</span>
        {hint ? <span className="toggle-hint">{hint}</span> : null}
      </div>
      <Toggle checked={checked} disabled={disabled} onChange={onChange} />
    </div>
  );
}

export function Segmented({
  options,
  value,
  onChange,
  className = "",
}: {
  options: { value: string; label: ReactNode }[];
  value: string;
  onChange: (value: string) => void;
  className?: string;
}) {
  const index = Math.max(
    0,
    options.findIndex((option) => option.value === value),
  );
  const style = {
    "--seg-count": options.length,
    "--seg-index": index,
  } as CSSProperties;
  return (
    <div className={`segmented ${className}`} style={style}>
      <span className="segment-thumb" aria-hidden="true" />
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          className={`segment ${value === option.value ? "is-active" : ""}`}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function NumberField({
  value,
  min,
  max,
  decimals = 1,
  suffix,
  disabled,
  onCommit,
}: {
  value: number;
  min: number;
  max: number;
  decimals?: number;
  suffix?: string;
  disabled?: boolean;
  onCommit: (value: number) => void;
}) {
  const [draft, setDraft] = useState(value.toFixed(decimals));

  useEffect(() => {
    setDraft(value.toFixed(decimals));
  }, [value, decimals]);

  const commit = () => {
    const parsed = Number(draft.replace(",", "."));
    if (!Number.isFinite(parsed)) {
      setDraft(value.toFixed(decimals));
      return;
    }
    const clamped = Math.min(max, Math.max(min, parsed));
    setDraft(clamped.toFixed(decimals));
    onCommit(clamped);
  };

  return (
    <div className={`number-field ${disabled ? "is-disabled" : ""}`}>
      <input
        value={draft}
        disabled={disabled}
        inputMode="decimal"
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.currentTarget.blur();
          }
        }}
      />
      {suffix ? <span className="number-suffix">{suffix}</span> : null}
    </div>
  );
}

export function Spinner({ size = 20 }: { size?: number }) {
  return (
    <span
      className="spinner"
      style={{ width: size, height: size }}
      aria-hidden="true"
    />
  );
}

export function ToastView({
  message,
  level,
  onClose,
}: {
  message: string;
  level: ToastLevel;
  onClose: () => void;
}) {
  const Icon =
    level === "success" ? CheckCircle2 : level === "error" ? AlertTriangle : Info;
  return (
    <div className={`toast toast-${level}`} role="status">
      <Icon size={16} className="toast-icon" />
      <span className="toast-text">{message}</span>
      <IconButton title="close" className="toast-close" onClick={onClose}>
        <X size={13} />
      </IconButton>
    </div>
  );
}

export function Modal({
  title,
  children,
  footer,
  onClose,
}: {
  title: string;
  children: ReactNode;
  footer?: ReactNode;
  onClose?: () => void;
}) {
  return (
    <div
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose?.();
      }}
    >
      <div className="modal" role="dialog" aria-modal="true">
        <div className="modal-head">
          <h3>{title}</h3>
          {onClose ? (
            <IconButton title="close" onClick={onClose}>
              <X size={15} />
            </IconButton>
          ) : null}
        </div>
        <div className="modal-body">{children}</div>
        {footer ? <div className="modal-foot">{footer}</div> : null}
      </div>
    </div>
  );
}

import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type ReactNode,
} from "react";
import { Check as CheckIcon, CircleAlert, CircleCheck, Search as SearchIcon, TriangleAlert, X } from "lucide-react";
import type { Tone } from "../lib/format";
import { useStore } from "../lib/store";

/* ── Motion ────────────────────────────────────────────────────────────────── */

const EXIT_MS = 150;

/** Plays an exit animation before running `done` (usually an unmount). */
export function useExit(): [boolean, (done: () => void) => void] {
  const [leaving, setLeaving] = useState(false);
  const timer = useRef<number>(0);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const exit = (done: () => void) => {
    if (leaving) return;
    setLeaving(true);
    timer.current = window.setTimeout(() => {
      setLeaving(false);
      done();
    }, EXIT_MS);
  };
  return [leaving, exit];
}

/** Tweens to each new value instead of jumping; formatting stays with the caller. */
export function AnimatedNumber({ value, format = (n) => String(Math.round(n)) }: { value: number; format?: (n: number) => string }) {
  const [shown, setShown] = useState(value);
  const from = useRef(value);
  useEffect(() => {
    const start = performance.now();
    const a = from.current;
    let raf = 0;
    const step = (t: number) => {
      const k = Math.min(1, (t - start) / 650);
      const eased = 1 - Math.pow(1 - k, 4);
      const v = a + (value - a) * eased;
      from.current = v;
      setShown(v);
      if (k < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [value]);
  return <>{format(shown)}</>;
}

/* ── Brand ─────────────────────────────────────────────────────────────────── */

export function Logo({ size = 18 }: { size?: number }) {
  return (
    <svg className="mark" width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden>
      {/* same mark as the app icon: one running client, three more beside it */}
      <path fillRule="evenodd" fill="currentColor" d="M3.4 1h3.2A2.4 2.4 0 0 1 9 3.4v3.2A2.4 2.4 0 0 1 6.6 9H3.4A2.4 2.4 0 0 1 1 6.6V3.4A2.4 2.4 0 0 1 3.4 1ZM4.1 3.1v3.8L7.1 5Z" />
      <rect x="11.7" y="1.7" width="6.6" height="6.6" rx="1.8" stroke="currentColor" strokeWidth="1.4" />
      <rect x="1.7" y="11.7" width="6.6" height="6.6" rx="1.8" stroke="currentColor" strokeWidth="1.4" />
      <rect x="11.7" y="11.7" width="6.6" height="6.6" rx="1.8" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  );
}

/* ── Buttons ───────────────────────────────────────────────────────────────── */

type Variant = "primary" | "secondary" | "ghost" | "danger";

export function Button({
  variant = "secondary",
  size,
  icon,
  block,
  children,
  className = "",
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant; size?: "sm" | "lg"; icon?: ReactNode; block?: boolean }) {
  const cls = ["btn", variant !== "secondary" && `btn-${variant}`, size && `btn-${size}`, block && "btn-block", className]
    .filter(Boolean)
    .join(" ");
  return (
    <button className={cls} {...rest}>
      {icon}
      {children}
    </button>
  );
}

export function IconButton({
  tip,
  tipPos,
  size,
  danger,
  on,
  children,
  className = "",
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { tip: string; tipPos?: "bottom"; size?: "sm"; danger?: boolean; on?: boolean }) {
  return (
    <button
      className={["icon-btn", size, danger && "danger", on && "on", className].filter(Boolean).join(" ")}
      aria-label={tip}
      data-tip={tip}
      data-tip-pos={tipPos}
      {...rest}
    >
      {children}
    </button>
  );
}

/* ── Inputs ────────────────────────────────────────────────────────────────── */

export function Field({ label, hint, children }: { label?: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <label className="field">
      {label && <span className="field-label">{label}</span>}
      {children}
      {hint && <span className="field-hint">{hint}</span>}
    </label>
  );
}

export function NumberInput({
  value,
  onChange,
  min,
  max,
  step,
  placeholder,
  className = "",
}: {
  value: number | null;
  onChange: (v: number | null) => void;
  min?: number;
  max?: number;
  step?: number;
  placeholder?: string;
  className?: string;
}) {
  return (
    <input
      type="number"
      className={`input ${className}`}
      value={value ?? ""}
      min={min}
      max={max}
      step={step}
      placeholder={placeholder}
      onChange={(e) => onChange(e.target.value === "" ? null : Number(e.target.value))}
    />
  );
}

export function Search({
  value,
  onChange,
  placeholder,
  shortcut = true,
}: {
  value: string;
  onChange: (v: string) => void;
  placeholder: string;
  shortcut?: boolean;
}) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!shortcut) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        ref.current?.focus();
        ref.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [shortcut]);
  return (
    <div className="search">
      <SearchIcon size={14} />
      <input
        ref={ref}
        className="input"
        placeholder={placeholder}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && onChange("")}
      />
      {shortcut && <kbd>Ctrl F</kbd>}
    </div>
  );
}

export function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label?: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={`switch ${checked ? "on" : ""}`}
      onClick={() => onChange(!checked)}
    />
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  block,
}: {
  value: T;
  options: { value: T; label: ReactNode }[];
  onChange: (v: T) => void;
  block?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [thumb, setThumb] = useState<{ x: number; w: number } | null>(null);
  useLayoutEffect(() => {
    const el = ref.current?.querySelector<HTMLButtonElement>("button.active");
    if (el) setThumb({ x: el.offsetLeft, w: el.offsetWidth });
  }, [value, options.length]);
  return (
    <div className={`segmented ${block ? "block" : ""}`} ref={ref} role="tablist">
      {thumb && <span className="segmented-thumb" style={{ left: 0, width: thumb.w, transform: `translateX(${thumb.x}px)` }} />}
      {options.map((o) => (
        <button key={o.value} type="button" role="tab" aria-selected={o.value === value} className={o.value === value ? "active" : ""} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Check({ on }: { on: boolean }) {
  return (
    <span className={`check ${on ? "on" : ""}`} aria-hidden>
      <CheckIcon size={11} strokeWidth={3} />
    </span>
  );
}

/* ── Display ───────────────────────────────────────────────────────────────── */

export function Status({ tone, children }: { tone: Tone; children: ReactNode }) {
  return (
    <span className={`status tone-${tone} ${tone === "busy" ? "busy" : ""}`}>
      <span className="dot" />
      {children}
    </span>
  );
}

export function Meter({ value, hot }: { value: number; hot?: boolean }) {
  return (
    <div className={`meter ${hot ? "hot" : ""}`}>
      <span style={{ width: `${Math.max(2, Math.min(100, value))}%` }} />
    </div>
  );
}

/** Smoothed live line chart; new samples enter from the right. */
export function Sparkline({ values: raw, max, height = 40, capacity = 40 }: { values: number[]; max?: number; height?: number; capacity?: number }) {
  const id = useId();
  if (raw.length === 0) return <div className="spark" style={{ height }} />;
  // Pad the left with the oldest sample so the line spans the full width from the start.
  const values = raw.length < capacity ? [...Array(capacity - raw.length).fill(raw[0]), ...raw] : raw;
  const top = Math.max(max ?? 0, ...values) || 1;
  const step = 100 / (capacity - 1);
  const offset = 100 - (values.length - 1) * step;
  const pts = values.map((v, i) => [offset + i * step, height - 2 - (Math.min(v, top) / top) * (height - 6)] as const);
  let line = `M${pts[0][0]},${pts[0][1]}`;
  for (let i = 1; i < pts.length; i++) {
    const [px, py] = pts[i - 1];
    const [x, y] = pts[i];
    line += ` Q${px},${py} ${(px + x) / 2},${(py + y) / 2}`;
  }
  const [lx, ly] = pts[pts.length - 1];
  line += ` L${lx},${ly}`;
  const area = `${line} L${lx},${height} L${pts[0][0]},${height} Z`;
  return (
    <svg className="spark" viewBox={`0 0 100 ${height}`} preserveAspectRatio="none" style={{ height }} aria-hidden>
      <defs>
        <linearGradient id={id} x1="0" x2="0" y1="0" y2="1">
          <stop offset="0" stopColor="currentColor" stopOpacity="0.22" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={area} fill={`url(#${id})`} />
      <path d={line} fill="none" stroke="currentColor" strokeWidth="1.5" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  );
}

export function Spinner() {
  return <span className="spinner" aria-label="Loading" />;
}

export function Avatar({ userId, name, size = 32 }: { userId: number; name: string; size?: number }) {
  const { avatars } = useStore();
  const url = avatars[String(userId)];
  const [failed, setFailed] = useState(false);
  return url && !failed ? (
    <img className="avatar" src={url} alt="" width={size} height={size} onError={() => setFailed(true)} draggable={false} />
  ) : (
    <span className="avatar avatar-fallback" style={{ width: size, height: size, fontSize: size * 0.38 }}>
      {name.slice(0, 1).toUpperCase()}
    </span>
  );
}

export function Empty({ icon, title, children, action }: { icon: ReactNode; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="empty enter">
      <div className="empty-icon">{icon}</div>
      <strong>{title}</strong>
      {children && <p>{children}</p>}
      {action}
    </div>
  );
}

export function PageHead({ title, sub, actions }: { title: string; sub?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="page-head">
      <div className="col">
        <h1 className="t-title">{title}</h1>
        {sub && <div className="sub">{sub}</div>}
      </div>
      {actions && <div className="row">{actions}</div>}
    </header>
  );
}

/* ── Overlays ──────────────────────────────────────────────────────────────── */

export interface MenuItem {
  label: string;
  icon?: ReactNode;
  hint?: string;
  danger?: boolean;
  onSelect: () => void;
}

export function Menu({
  trigger,
  items,
  up,
}: {
  trigger: (open: () => void, isOpen: boolean) => ReactNode;
  items: (MenuItem | "sep")[];
  up?: boolean;
}) {
  const [open, setOpenRaw] = useState(false);
  const [leaving, exit] = useExit();
  const ref = useRef<HTMLDivElement>(null);
  const setOpen = (v: boolean) => (v ? setOpenRaw(true) : exit(() => setOpenRaw(false)));
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  return (
    <div className="menu-anchor" ref={ref} onClick={(e) => e.stopPropagation()}>
      {trigger(() => setOpen(!open), open && !leaving)}
      {open && (
        <div className={`menu ${up ? "up" : ""} ${leaving ? "leaving" : ""}`} role="menu">
          {items.map((it, i) =>
            it === "sep" ? (
              <div key={`sep${i}`} className="menu-sep" />
            ) : (
              <button
                key={it.label}
                role="menuitem"
                className={`menu-item ${it.danger ? "danger" : ""}`}
                onClick={() => {
                  setOpen(false);
                  it.onSelect();
                }}
              >
                {it.icon}
                {it.label}
                {it.hint && <span className="hint">{it.hint}</span>}
              </button>
            ),
          )}
        </div>
      )}
    </div>
  );
}

export function Modal({
  title,
  description,
  onClose,
  children,
  footer,
  wide,
}: {
  title: string;
  wide?: boolean;
  description?: ReactNode;
  onClose: () => void;
  children?: ReactNode;
  footer?: ReactNode;
}) {
  const [leaving, exit] = useExit();
  const close = () => exit(onClose);
  const closeRef = useRef(close);
  closeRef.current = close;
  useEffect(() => {
    const esc = (e: KeyboardEvent) => e.key === "Escape" && closeRef.current();
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, []);
  return (
    <div className={`modal-backdrop ${leaving ? "leaving" : ""}`} onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className={`modal ${wide ? "wide" : ""}`} role="dialog" aria-label={title}>
        <div className="modal-head">
          <div>
            <h3>{title}</h3>
            {description && <p>{description}</p>}
          </div>
          <IconButton tip="Close" size="sm" onClick={close}>
            <X size={15} />
          </IconButton>
        </div>
        {children && <div className="modal-body">{children}</div>}
        {footer && <div className="modal-foot">{footer}</div>}
      </div>
    </div>
  );
}

export function Toasts() {
  const { toasts, dismissToast } = useStore();
  const tone = { info: "ok", warning: "warn", error: "bad" } as const;
  const Icon = { info: CircleCheck, warning: TriangleAlert, error: CircleAlert } as const;
  return (
    <div className="toasts">
      {toasts.map((t) => {
        const I = Icon[t.level];
        return (
          <div key={t.id} className={`toast tone-${tone[t.level]} ${t.leaving ? "leaving" : ""}`} onClick={() => dismissToast(t.id)}>
            <I size={15} className="toast-icon" />
            <span>{t.message}</span>
          </div>
        );
      })}
    </div>
  );
}

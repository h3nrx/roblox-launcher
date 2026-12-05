import { useEffect, useMemo, useState } from "react";
import { CircleAlert, CircleCheck, Globe, Play, Users } from "lucide-react";
import { api } from "../lib/api";
import { isLive } from "../lib/format";
import { useNav } from "../lib/nav";
import { useStore } from "../lib/store";
import { groupColor } from "../lib/theme";
import type { ParsedTarget } from "../lib/types";
import { Avatar, Button, Check, Empty, Field, NumberInput, PageHead, Segmented, Spinner, Switch } from "../components/ui";

type Mode = "sequential" | "parallel";

export function Launch() {
  const { accounts, groups, profiles, sessions, run, toast } = useStore();
  const { preset, clearPreset, go } = useNav();
  const [target, setTarget] = useState(preset?.target ?? "");
  const [parsed, setParsed] = useState<ParsedTarget | null>(null);
  const [parseError, setParseError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set(preset?.accounts ?? []));
  const [groupFilter, setGroupFilter] = useState("all");
  const [mode, setMode] = useState<Mode>("sequential");
  const [delaySec, setDelaySec] = useState<number | null>(8);
  const [waitForJoin, setWaitForJoin] = useState(true);
  const [maxConcurrent, setMaxConcurrent] = useState<number | null>(3);
  const [staggerSec, setStaggerSec] = useState<number | null>(3);
  const [profileId, setProfileId] = useState("");
  const [autoRejoin, setAutoRejoin] = useState(true);
  const [restartOnCrash, setRestartOnCrash] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => clearPreset, [clearPreset]);

  useEffect(() => {
    if (!target.trim()) {
      setParsed(null);
      setParseError(null);
      return;
    }
    const t = setTimeout(() => {
      api
        .parseTarget(target)
        .then((p) => {
          setParsed(p);
          setParseError(null);
        })
        .catch((e) => {
          setParsed(null);
          setParseError(e.message);
        });
    }, 220);
    return () => clearTimeout(t);
  }, [target]);

  const running = useMemo(() => new Set(sessions.filter((s) => isLive(s.state)).map((s) => s.accountId)), [sessions]);
  const pool = accounts.filter((a) => groupFilter === "all" || a.groupId === groupFilter);
  const launchable = pool.filter((a) => a.cookieValid && !running.has(a.id));
  const chosen = accounts.filter((a) => selected.has(a.id) && a.cookieValid && !running.has(a.id));

  const toggle = (id: string) =>
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  async function launch() {
    setBusy(true);
    const result = await run(() =>
      api.launch({
        accountIds: chosen.map((a) => a.id),
        target,
        profileId: profileId || null,
        strategy:
          mode === "sequential"
            ? { mode, delayMs: Math.round((delaySec ?? 0) * 1000), waitForJoin }
            : { mode, maxConcurrent: Math.max(1, maxConcurrent ?? 1), staggerMs: Math.round((staggerSec ?? 0) * 1000) },
        policy: { autoRejoin, restartOnCrash },
      }),
    );
    setBusy(false);
    if (result) {
      setSelected(new Set());
      result.skipped.forEach((s) => toast("warning", s));
      toast("info", `Launching ${result.sessionIds.length} ${result.sessionIds.length === 1 ? "client" : "clients"}`);
      if (result.sessionIds.length) go("monitor");
    }
  }

  const summary = !parsed
    ? "Add a place to launch into"
    : chosen.length === 0
      ? "Pick at least one account"
      : `${chosen.length} ${chosen.length === 1 ? "account" : "accounts"} → ${parsed.label}${
          chosen.length > 1 ? (mode === "sequential" ? ` · one by one, ${delaySec ?? 0}s apart` : ` · ${maxConcurrent} at a time`) : ""
        }`;

  return (
    <>
      <div className="page" style={{ flex: 1 }}>
        <PageHead title="Launch" sub="Each client signs in to its own account and runs on its own." />

        <div className="col gap-12">
          <label className="target-bar">
            <Globe size={18} />
            <input
              autoFocus
              placeholder="Paste a game link, place ID, private-server link, or user:ID"
              value={target}
              onChange={(e) => setTarget(e.target.value)}
              spellCheck={false}
            />
            {parsed && (
              <span className="tag enter" style={{ height: 28, padding: "0 10px", color: "var(--ok)", background: "rgb(74 222 128 / 0.08)" }}>
                <CircleCheck size={13} /> {parsed.label}
              </span>
            )}
          </label>
          {parseError && (
            <div className="form-error" style={{ paddingLeft: 4 }}>
              <CircleAlert size={14} /> {parseError}
            </div>
          )}
        </div>

        <div className="launch-layout">
          <section className="col gap-12">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div className="chips">
                <button className={`chip ${groupFilter === "all" ? "active" : ""}`} onClick={() => setGroupFilter("all")}>
                  All
                </button>
                {groups.map((g, i) => (
                  <button key={g.id} className={`chip ${groupFilter === g.id ? "active" : ""}`} onClick={() => setGroupFilter(g.id)}>
                    <span className="dot" style={{ background: groupColor(g.color, i) }} />
                    {g.name}
                  </button>
                ))}
              </div>
              <div className="row gap-4">
                <Button variant="ghost" size="sm" onClick={() => setSelected(new Set(launchable.map((a) => a.id)))} disabled={!launchable.length}>
                  Select all
                </Button>
                <Button variant="ghost" size="sm" onClick={() => setSelected(new Set())} disabled={!chosen.length}>
                  Clear
                </Button>
              </div>
            </div>

            {pool.length === 0 ? (
              <div className="card">
                <Empty
                  icon={<Users size={20} />}
                  title="No accounts here"
                  action={
                    <Button size="sm" onClick={() => go("accounts")}>
                      Go to Accounts
                    </Button>
                  }
                >
                  Add accounts first, then come back to launch them.
                </Empty>
              </div>
            ) : (
              <div className="tiles stagger">
                {pool.map((a) => {
                  const isRunning = running.has(a.id);
                  const disabled = !a.cookieValid || isRunning;
                  const on = !disabled && selected.has(a.id);
                  return (
                    <button
                      key={a.id}
                      className={`tile spot ${on ? "selected" : ""} ${disabled ? "disabled" : ""}`}
                      disabled={disabled}
                      onClick={() => toggle(a.id)}
                    >
                      {!disabled && <Check on={on} />}
                      {isRunning && <span className="tag flag">Running</span>}
                      {!a.cookieValid && <span className="tag tag-bad flag">Sign in</span>}
                      <Avatar userId={a.userId} name={a.username} size={56} />
                      <span className="name truncate">{a.alias || a.displayName}</span>
                      <span className="handle t-3 t-mono truncate" style={{ maxWidth: "100%" }}>
                        @{a.username}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </section>

          <aside className="card" style={{ position: "sticky", top: 0 }}>
            <div className="card-body">
              <Field label="Order">
                <Segmented<Mode>
                  block
                  value={mode}
                  onChange={setMode}
                  options={[
                    { value: "sequential", label: "One by one" },
                    { value: "parallel", label: "Parallel" },
                  ]}
                />
              </Field>
              {mode === "sequential" ? (
                <>
                  <Field label="Delay between clients" hint="Seconds to wait before starting the next account.">
                    <NumberInput value={delaySec} onChange={setDelaySec} min={0} step={1} />
                  </Field>
                  <Option label="Wait until each one joins" value={waitForJoin} onChange={setWaitForJoin} />
                </>
              ) : (
                <div className="grid-2">
                  <Field label="Loading at once">
                    <NumberInput value={maxConcurrent} onChange={setMaxConcurrent} min={1} max={20} />
                  </Field>
                  <Field label="Gap (seconds)">
                    <NumberInput value={staggerSec} onChange={setStaggerSec} min={0} step={0.5} />
                  </Field>
                </div>
              )}
              <div className="divider" />
              <Field label="Performance profile">
                <select className="input" value={profileId} onChange={(e) => setProfileId(e.target.value)}>
                  <option value="">Each account's own</option>
                  {profiles.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </Field>
              <Option label="Rejoin after a disconnect" value={autoRejoin} onChange={setAutoRejoin} />
              <Option label="Restart if it crashes" value={restartOnCrash} onChange={setRestartOnCrash} />
            </div>
          </aside>
        </div>
      </div>

      <footer className="launch-footer">
        <span className={`grow truncate ${parsed && chosen.length ? "t-2" : "t-3"}`}>{summary}</span>
        <Button
          variant="primary"
          size="lg"
          icon={busy ? <Spinner /> : <Play size={14} fill="currentColor" />}
          disabled={busy || !parsed || chosen.length === 0}
          onClick={launch}
        >
          Launch{chosen.length > 1 ? ` ${chosen.length}` : ""}
        </Button>
      </footer>
    </>
  );
}

function Option({ label, value, onChange }: { label: string; value: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="option-row" style={{ cursor: "pointer" }}>
      <span className="t-2">{label}</span>
      <Switch checked={value} onChange={onChange} label={label} />
    </label>
  );
}

import { useEffect, useState } from "react";
import { Activity, Eraser, Focus, MemoryStick, Minimize2, MoreHorizontal, Power, RotateCw, X } from "lucide-react";
import { api } from "../lib/api";
import { bytes, duration, isLive, STATE_LABEL, STATE_TONE } from "../lib/format";
import { useNav } from "../lib/nav";
import { useStore } from "../lib/store";
import type { SessionAction, SessionInfo } from "../lib/types";
import { LiveStats } from "../components/LiveStats";
import { Avatar, Button, Empty, IconButton, Menu, Meter, PageHead, Sparkline, Status } from "../components/ui";

const PENDING = ["queued", "authenticating", "launching", "rejoining", "restarting"];

export function Monitor() {
  const { sessions, run } = useStore();
  const { go } = useNav();
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);

  const live = sessions.filter((s) => isLive(s.state));
  const ended = sessions.filter((s) => !isLive(s.state));

  const act = (s: SessionInfo, action: SessionAction) => run(() => api.sessionAction(s.id, action));

  return (
    <div className="page">
      <PageHead
        title="Monitor"
        sub="Live view of every client started from here."
        actions={
          <>
            {ended.length > 0 && (
              <Button variant="ghost" icon={<Eraser size={14} />} onClick={() => ended.forEach((s) => act(s, "dismiss"))}>
                Clear ended
              </Button>
            )}
            {live.length > 0 && (
              <Button variant="danger" icon={<Power size={14} />} onClick={() => live.forEach((s) => act(s, s.pid ? "close" : "cancel"))}>
                Close all
              </Button>
            )}
          </>
        }
      />

      <LiveStats />

      {live.length === 0 ? (
        <div className="card">
          <Empty
            icon={<Activity size={20} />}
            title="Nothing running"
            action={
              <Button size="sm" onClick={() => go("launch")}>
                Launch clients
              </Button>
            }
          >
            Clients you start show up here with live CPU and memory.
          </Empty>
        </div>
      ) : (
        <div className="clients stagger">
          {live.map((s) => (
            <ClientCard key={s.id} s={s} now={now} act={act} />
          ))}
        </div>
      )}

      {ended.length > 0 && (
        <section className="col gap-12">
          <h3 className="t-section">Ended</h3>
          <div className="card list">
            {ended.map((s) => (
              <div key={s.id} className="list-row ended-row reveal">
                <span className="col">
                  <span className="t-strong truncate">{s.accountLabel}</span>
                  <span className="t-3 t-xs truncate">{s.targetLabel}</span>
                </span>
                <Status tone={STATE_TONE[s.state]}>{STATE_LABEL[s.state]}</Status>
                <span className={`t-sm truncate ${s.lastError ? "t-bad" : "t-3"}`} title={s.lastError ?? undefined}>
                  {s.lastError ?? (s.rejoins || s.restarts ? `${s.rejoins} rejoins · ${s.restarts} restarts` : "")}
                </span>
                <span className="row gap-4" style={{ justifyContent: "flex-end" }}>
                  <IconButton tip="Launch again" size="sm" onClick={() => act(s, "rejoin")}>
                    <RotateCw size={14} />
                  </IconButton>
                  <IconButton tip="Remove" size="sm" onClick={() => act(s, "dismiss")}>
                    <X size={14} />
                  </IconButton>
                </span>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

function ClientCard({ s, now, act }: { s: SessionInfo; now: number; act: (s: SessionInfo, a: SessionAction) => void }) {
  const { accounts, history } = useStore();
  const acc = accounts.find((a) => a.id === s.accountId);
  const pending = PENDING.includes(s.state);
  const cpu = s.stats?.cpuPercent ?? 0;
  const note = s.lastError ?? s.warnings[0];

  return (
    <article className={`client spot tone-${STATE_TONE[s.state]} ${pending ? "pending" : ""}`}>
      <header className="row gap-12">
        <span className={`presence tone-${STATE_TONE[s.state]}`}>
          {acc ? <Avatar userId={acc.userId} name={acc.username} size={38} /> : <span className="avatar avatar-fallback" style={{ width: 38, height: 38 }} />}
        </span>
        <div className="col grow" style={{ minWidth: 0 }}>
          <span className="t-strong truncate">{s.accountLabel}</span>
          <span className="t-3 t-xs truncate">
            {s.targetLabel}
            {s.profileName ? ` · ${s.profileName}` : ""}
          </span>
        </div>
        <Status tone={STATE_TONE[s.state]}>{STATE_LABEL[s.state]}</Status>
      </header>

      <div className="metrics">
        <div className="metric">
          <div className="top">
            CPU <strong>{s.stats ? `${cpu.toFixed(1)}%` : "—"}</strong>
          </div>
          <Meter value={s.stats ? cpu : 0} hot={cpu > 40} />
        </div>
        <div className="metric">
          <div className="top">
            Memory <strong>{s.stats ? bytes(s.stats.workingSetBytes) : "—"}</strong>
          </div>
          <Meter value={s.stats ? Math.min(100, (s.stats.workingSetBytes / (2 * 1024 ** 3)) * 100) : 0} />
        </div>
      </div>

      {s.pid && (
        <div className="graph">
          <Sparkline values={history.sessions[s.id] ?? []} max={Math.max(10, ...(history.sessions[s.id] ?? []))} height={44} />
        </div>
      )}

      {note && (
        <span className={`t-sm truncate ${s.lastError ? "t-bad" : "t-warn"}`} title={[s.lastError, ...s.warnings].filter(Boolean).join("\n")}>
          {note}
        </span>
      )}

      <footer className="foot">
        <span className="t-3 t-xs t-mono grow truncate">
          {s.pid ? `PID ${s.pid} · ${duration(s.startedAt, now)}` : "Waiting for process"}
          {s.rejoins > 0 && ` · ${s.rejoins} rejoin${s.rejoins === 1 ? "" : "s"}`}
          {s.restarts > 0 && ` · ${s.restarts} restart${s.restarts === 1 ? "" : "s"}`}
        </span>
        {s.pid ? (
          <>
            <IconButton tip="Focus" size="sm" onClick={() => act(s, "focus")}>
              <Focus size={14} />
            </IconButton>
            <IconButton tip="Minimize" size="sm" onClick={() => act(s, "minimize")}>
              <Minimize2 size={14} />
            </IconButton>
            <Menu
              up
              trigger={(open, isOpen) => (
                <IconButton tip="More" size="sm" on={isOpen} onClick={open}>
                  <MoreHorizontal size={14} />
                </IconButton>
              )}
              items={[
                { label: "Trim memory", icon: <MemoryStick size={14} />, onSelect: () => act(s, "trimMemory") },
                { label: "Rejoin", icon: <RotateCw size={14} />, onSelect: () => act(s, "rejoin") },
              ]}
            />
            <IconButton tip="Close client" size="sm" danger onClick={() => act(s, "close")}>
              <X size={14} />
            </IconButton>
          </>
        ) : (
          <Button variant="ghost" size="sm" onClick={() => act(s, "cancel")}>
            Cancel
          </Button>
        )}
      </footer>
    </article>
  );
}

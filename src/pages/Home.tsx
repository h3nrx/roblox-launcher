import { useEffect, useState, type FormEvent } from "react";
import { Activity, ArrowRight, Check, CircleAlert, Globe, Play, Users } from "lucide-react";
import { api } from "../lib/api";
import { bytes, isLive, STATE_LABEL, STATE_TONE } from "../lib/format";
import { useNav } from "../lib/nav";
import { useStore } from "../lib/store";
import type { InstallReport, MultiInstanceStatus } from "../lib/types";
import { LiveStats } from "../components/LiveStats";
import { Avatar, Button, Status } from "../components/ui";

function greeting() {
  const h = new Date().getHours();
  return h < 5 ? "Good night" : h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
}

export function Home() {
  const { accounts, sessions, run, toast } = useStore();
  const { go } = useNav();
  const [target, setTarget] = useState("");
  const [report, setReport] = useState<InstallReport | null>(null);
  const [mi, setMi] = useState<MultiInstanceStatus | null>(null);

  useEffect(() => {
    api.detectClients().then(setReport).catch(() => undefined);
    api.multiInstanceStatus().then(setMi).catch(() => undefined);
  }, []);

  const live = sessions.filter((s) => isLive(s.state));
  const running = live.filter((s) => s.pid);
  const inGame = live.filter((s) => s.state === "inGame").length;
  const busy = new Set(live.map((s) => s.accountId));
  const favourites = accounts.filter((a) => a.favourite && a.cookieValid && !busy.has(a.id));
  const needSignIn = accounts.filter((a) => !a.cookieValid).length;

  async function quickLaunch(e: FormEvent) {
    e.preventDefault();
    if (!target.trim()) return;
    if (!favourites.length) {
      go("launch", { target });
      return;
    }
    const batch = await run(() =>
      api.launch({
        accountIds: favourites.map((a) => a.id),
        target,
        profileId: null,
        strategy: { mode: "sequential", delayMs: 8000, waitForJoin: true },
        policy: { autoRejoin: true, restartOnCrash: true },
      }),
    );
    if (batch) {
      toast("info", `Launching ${batch.sessionIds.length} favourite${batch.sessionIds.length === 1 ? "" : "s"}`);
      setTarget("");
    }
  }

  return (
    <div className="page home stagger">
      <section className="hero spot">
        <div className="aurora" />
        <div className="stars" />
        {favourites.length > 0 && (
          <div className="hero-favs">
            <div className="stack">
              {favourites.slice(0, 5).map((a) => (
                <Avatar key={a.id} userId={a.userId} name={a.username} size={34} />
              ))}
              {favourites.length > 5 && <span className="more">+{favourites.length - 5}</span>}
            </div>
            <span className="t-3 t-sm">
              {favourites.length} favourite{favourites.length === 1 ? "" : "s"} ready
            </span>
          </div>
        )}
        <p className="t-section">{greeting()}</p>
        <h2 style={{ marginTop: 12 }}>
          {running.length > 0 ? (
            <>
              {running.length} {running.length === 1 ? "client" : "clients"} running.
              <br />
              <span className="soft">{inGame} in game right now.</span>
            </>
          ) : (
            <>
              Every account.
              <br />
              <span className="soft">One launch.</span>
            </>
          )}
        </h2>
        <form className="hero-form" onSubmit={quickLaunch}>
          <Globe size={17} />
          <input placeholder="Paste a game link or place ID" value={target} onChange={(e) => setTarget(e.target.value)} spellCheck={false} />
          <Button variant="primary" type="submit" icon={<Play size={13} fill="currentColor" />} disabled={!target.trim()}>
            {favourites.length ? `Launch ${favourites.length} favourite${favourites.length === 1 ? "" : "s"}` : "Choose accounts"}
          </Button>
        </form>
      </section>

      <LiveStats />

      <div className="home-grid">
        <section className="card">
          <div className="card-head">
            <h3>Clients</h3>
            <Button variant="ghost" size="sm" onClick={() => go("monitor")}>
              Open Monitor <ArrowRight size={13} />
            </Button>
          </div>
          {live.length === 0 ? (
            <div className="empty">
              <div className="empty-icon">
                <Activity size={18} />
              </div>
              <strong>No clients running</strong>
              <p>Paste a link above, or pick accounts on the Launch page.</p>
            </div>
          ) : (
            <div className="list card-scroll" style={{ marginTop: 6 }}>
              {live.map((s) => {
                const acc = accounts.find((a) => a.id === s.accountId);
                return (
                  <div key={s.id} className="list-row" style={{ gridTemplateColumns: "1fr auto 130px" }}>
                    <div className="who">
                      {acc && (
                        <span className={`presence tone-${STATE_TONE[s.state]}`}>
                          <Avatar userId={acc.userId} name={acc.username} size={32} />
                        </span>
                      )}
                      <div className="col">
                        <span className="t-strong truncate">{s.accountLabel}</span>
                        <span className="t-3 t-xs truncate">{s.targetLabel}</span>
                      </div>
                    </div>
                    <Status tone={STATE_TONE[s.state]}>{STATE_LABEL[s.state]}</Status>
                    <span className="t-mono t-3" style={{ textAlign: "right" }}>
                      {s.stats ? `${s.stats.cpuPercent.toFixed(1)}% · ${bytes(s.stats.workingSetBytes)}` : "—"}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        <section className="card">
          <div className="card-head">
            <h3>System</h3>
          </div>
          <div className="card-scroll" style={{ marginTop: 6 }}>
            <SystemCheck
              ok={!!report?.directChoice || !!report?.protocolHandler}
              label="Roblox client"
              detail={report?.directChoice ? `${cap(report.directChoice.kind)} · ${report.directChoice.version}` : report ? "Not found" : "Checking…"}
            />
            <SystemCheck ok={!!mi?.active} label="Multiple clients" detail={!mi ? "Checking…" : !mi.enabled ? "Turned off" : mi.active ? "Ready" : "Close open Roblox windows"} />
            <SystemCheck
              ok={needSignIn === 0}
              label="Accounts"
              detail={needSignIn ? `${needSignIn} need to sign in again` : `${accounts.length} ready`}
              onClick={() => go("accounts")}
            />
          </div>
          {accounts.length === 0 && (
            <div style={{ padding: "4px 20px 20px" }}>
              <Button variant="primary" block icon={<Users size={14} />} onClick={() => go("accounts")}>
                Add your first account
              </Button>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}

function cap(s: string) {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

function SystemCheck({ ok, label, detail, onClick }: { ok: boolean; label: string; detail: string; onClick?: () => void }) {
  return (
    <div className="check-row" onClick={onClick} style={onClick ? { cursor: "pointer" } : undefined}>
      <span className={`check-badge ${ok ? "ok" : "warn"}`}>{ok ? <Check size={13} strokeWidth={2.5} /> : <CircleAlert size={13} />}</span>
      <span className="grow col">
        <span className="t-strong">{label}</span>
        <span className="t-3 t-sm truncate">{detail}</span>
      </span>
    </div>
  );
}
